//! Semantic analysis of a parsed design: port roles, name resolution and
//! evaluation of every output function into bit-parallel truth tables.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::ast::{Edge, Expr, Op, Program, Statement};
use crate::error::{Error, Result};
use crate::truth::{TruthTable, MAX_VARS};

/// Names that are reserved for the power rails in the generated netlist.
pub const RESERVED_NAMES: [&str; 2] = ["VDD", "GND"];

/// Role of a declared port in the design.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputClass {
    /// Value computed combinationally from the inputs and state.
    Combinational,
    /// Registered state, updated according to the associated state index.
    State(usize),
}

/// An output port of the design, in declaration order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputPort {
    /// Port name.
    pub name: String,
    /// Whether the output is combinational or sequential.
    pub class: OutputClass,
}

/// A registered output (a latch or flip-flop).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    /// Port name of the state output.
    pub name: String,
    /// Edge or level that updates the state.
    pub edge: Edge,
    /// Next-state expression, evaluated with the current state values.
    pub expr: Expr,
}

/// A resolved design: external interface plus the equations behind it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Design {
    /// Data inputs, in declaration order (the clock is not included).
    pub inputs: Vec<String>,
    /// All outputs, in declaration order.
    pub outputs: Vec<OutputPort>,
    /// Registered outputs, in declaration order.
    pub states: Vec<State>,
    /// Clock port name; `None` for combinational designs.
    pub clock: Option<String>,
    /// Combinational output equations, keyed by output port name.
    pub combinational: BTreeMap<String, Expr>,
    /// Local helper definitions (the left-hand sides that are not ports).
    pub locals: BTreeMap<String, Expr>,
    /// Environment assumptions (`assume:` statements), combined with AND.
    pub assumes: Vec<Expr>,
    /// Properties the circuit must satisfy (`assert:` statements).
    pub asserts: Vec<Expr>,
    /// Non-fatal issues found while resolving the design.
    pub warnings: Vec<String>,
}

impl Design {
    /// Number of data inputs.
    #[must_use]
    pub fn num_inputs(&self) -> usize {
        self.inputs.len()
    }

    /// Number of registered outputs.
    #[must_use]
    pub fn num_states(&self) -> usize {
        self.states.len()
    }

    /// Names of the data inputs and states, in evaluation-variable order.
    #[must_use]
    pub fn variable_names(&self) -> Vec<String> {
        let mut names = self.inputs.clone();
        for state in &self.states {
            names.push(state.name.clone());
        }
        names
    }
}

/// What a synthesis target implements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetKind {
    /// A port output that must be driven combinationally.
    CombinationalOutput(usize),
    /// The next-state value of a registered output.
    NextState(usize),
}

/// One Boolean function that the synthesiser must realise.
#[derive(Debug, Clone)]
pub struct Target {
    /// Human-readable name (port name, or a generated label for next-state
    /// functions).
    pub name: String,
    /// The function itself over `n_vars` variables (inputs then states).
    pub table: TruthTable,
    /// Rows of the function that the environment can actually present. Rows
    /// where this table is zero are don't-cares: any value is acceptable.
    pub care: TruthTable,
    /// What this target is used for.
    pub kind: TargetKind,
    /// Name of the port whose net this target drives (the state output name
    /// for next-state functions).
    pub net_name: String,
}

/// A design after evaluation: interface, truth tables and variable map.
#[derive(Debug, Clone)]
pub struct Evaluated {
    /// The resolved design.
    pub design: Design,
    /// Number of variables in the truth tables (inputs then states).
    pub n_vars: u8,
    /// Synthesis targets: combinational outputs in declaration order, then
    /// next-state functions in state declaration order.
    pub targets: Vec<Target>,
    /// Bit mask of variables that any target depends on.
    pub used_vars: u32,
    /// Port names of the evaluation variables (inputs then states).
    pub var_names: Vec<String>,
}

impl Evaluated {
    /// Number of combinational output targets.
    #[must_use]
    pub fn num_comb_targets(&self) -> usize {
        self.targets
            .iter()
            .filter(|target| matches!(target.kind, TargetKind::CombinationalOutput(_)))
            .count()
    }
}

/// Parse and evaluate a design source in one step.
pub fn compile(source: &str) -> Result<Evaluated> {
    let program = crate::parser::parse(source)?;
    let design = resolve(&program)?;
    evaluate(&design)
}

/// Turn a parsed program into a resolved design.
pub fn resolve(program: &Program) -> Result<Design> {
    if program.ports.is_empty() {
        return Err(Error::parse("missing 'port:' declaration", 1, 1, None));
    }

    // Ports must be unique, non-reserved names.
    let mut port_set = BTreeSet::new();
    for name in &program.ports {
        if !port_set.insert(name.clone()) {
            return Err(Error::new(
                crate::error::ErrorKind::Parse,
                format!("port '{name}' declared more than once"),
            ));
        }
        if RESERVED_NAMES.contains(&name.as_str()) {
            return Err(Error::new(
                crate::error::ErrorKind::Parse,
                format!("'{name}' is reserved for the power rails and cannot be a port"),
            ));
        }
    }

    // Collect assignments; every name may be assigned only once.
    let mut combinational = BTreeMap::<String, Expr>::new();
    let mut next = BTreeMap::<String, (Edge, Expr)>::new();
    let mut assigned = BTreeSet::<String>::new();
    for statement in &program.statements {
        match statement {
            Statement::Ports(_) | Statement::Clock(_) => {}
            Statement::Assign { name, expr } => {
                if !assigned.insert(name.clone()) {
                    return Err(Error::new(
                        crate::error::ErrorKind::Parse,
                        format!("'{name}' is assigned more than once"),
                    ));
                }
                combinational.insert(name.clone(), expr.clone());
            }
            Statement::StateUpdate {
                trigger,
                name,
                expr,
            } => {
                if !assigned.insert(name.clone()) {
                    return Err(Error::new(
                        crate::error::ErrorKind::Parse,
                        format!("'{name}' is assigned more than once"),
                    ));
                }
                next.insert(name.clone(), (*trigger, expr.clone()));
            }
        }
    }

    // Clock.
    let sequential = !next.is_empty();
    let clock = match &program.clock {
        Some(name) => {
            if RESERVED_NAMES.contains(&name.as_str()) {
                return Err(Error::new(
                    crate::error::ErrorKind::Parse,
                    format!("'{name}' cannot be used as the clock name"),
                ));
            }
            if !sequential {
                return Err(Error::new(
                    crate::error::ErrorKind::Parse,
                    "a clock is declared but the design has no sequential outputs",
                ));
            }
            Some(name.clone())
        }
        None if sequential => Some(String::from("CLK")),
        None => None,
    };
    if let Some(clock_name) = &clock {
        if next.contains_key(clock_name) {
            return Err(Error::new(
                crate::error::ErrorKind::Parse,
                format!("clock '{clock_name}' cannot also be a sequential output"),
            ));
        }
        if combinational.contains_key(clock_name) {
            return Err(Error::new(
                crate::error::ErrorKind::Parse,
                format!("clock '{clock_name}' cannot also be a combinational output"),
            ));
        }
    }

    // Next-state targets must be declared ports.
    for name in next.keys() {
        if !port_set.contains(name) {
            return Err(Error::new(
                crate::error::ErrorKind::Parse,
                format!(
                    "next-state target '{name}' must be a declared port; add it to the port list"
                ),
            ));
        }
    }

    // Classify ports.
    let mut inputs = Vec::new();
    let mut outputs = Vec::new();
    let mut states = Vec::new();
    for port in &program.ports {
        if clock.as_deref() == Some(port.as_str()) {
            continue;
        }
        if combinational.contains_key(port) {
            outputs.push(OutputPort {
                name: port.clone(),
                class: OutputClass::Combinational,
            });
        } else if let Some((edge, expr)) = next.get(port) {
            outputs.push(OutputPort {
                name: port.clone(),
                class: OutputClass::State(states.len()),
            });
            states.push(State {
                name: port.clone(),
                edge: *edge,
                expr: expr.clone(),
            });
        } else {
            inputs.push(port.clone());
        }
    }
    if outputs.is_empty() {
        return Err(Error::new(
            crate::error::ErrorKind::Parse,
            "the design has no outputs; assign at least one port with '=' or next<...>",
        ));
    }
    for name in combinational.keys() {
        if !port_set.contains(name) && RESERVED_NAMES.contains(&name.as_str()) {
            return Err(Error::new(
                crate::error::ErrorKind::Parse,
                format!("'{name}' is reserved for the power rails"),
            ));
        }
    }
    // Local helper definitions are assignments whose name is not a port.
    let mut locals = BTreeMap::new();
    for (name, expr) in &combinational {
        if !port_set.contains(name) {
            locals.insert(name.clone(), expr.clone());
        }
    }

    // Constraint expressions may only refer to ports, never to locals or the
    // clock: assumptions describe the environment, assertions describe the
    // observable circuit values.
    let input_set: BTreeSet<&String> = inputs.iter().collect();
    let state_set: BTreeSet<&String> = states.iter().map(|state| &state.name).collect();
    let combinational_set: BTreeSet<&String> = outputs
        .iter()
        .filter(|output| output.class == OutputClass::Combinational)
        .map(|output| &output.name)
        .collect();
    let mut read_names = BTreeSet::<String>::new();
    let mut assumptions = Vec::new();
    for expr in &program.assumes {
        let mut names = BTreeSet::new();
        collect_names(expr, &mut names);
        for name in &names {
            if let Some(clock_name) = &clock {
                if name == clock_name {
                    return Err(Error::new(
                        crate::error::ErrorKind::Parse,
                        format!("clock '{clock_name}' cannot be used in an assume constraint"),
                    ));
                }
            }
            if !input_set.contains(name) && !state_set.contains(name) {
                return Err(Error::new(
                    crate::error::ErrorKind::Parse,
                    format!(
                        "assume constraint may only reference inputs and state outputs; '{name}' is neither"
                    ),
                ));
            }
        }
        read_names.extend(names);
        assumptions.push(expr.clone());
    }
    let mut assertions = Vec::new();
    for expr in &program.asserts {
        let mut names = BTreeSet::new();
        collect_names(expr, &mut names);
        for name in &names {
            if let Some(clock_name) = &clock {
                if name == clock_name {
                    return Err(Error::new(
                        crate::error::ErrorKind::Parse,
                        format!("clock '{clock_name}' cannot be used in an assert constraint"),
                    ));
                }
            }
            if !input_set.contains(name)
                && !state_set.contains(name)
                && !combinational_set.contains(name)
            {
                return Err(Error::new(
                    crate::error::ErrorKind::Parse,
                    format!("assert constraint may only reference ports; '{name}' is not a port"),
                ));
            }
        }
        read_names.extend(names);
        assertions.push(expr.clone());
    }

    // Every referenced name must resolve to an input, a state, a local or a
    // combinational output.
    let mut defs = locals.clone();
    for output in &outputs {
        if output.class == OutputClass::Combinational {
            if let Some(expr) = combinational.get(&output.name) {
                defs.insert(output.name.clone(), expr.clone());
            }
        }
    }
    let all_exprs: Vec<&Expr> = defs
        .values()
        .chain(states.iter().map(|state| &state.expr))
        .collect();
    for expr in &all_exprs {
        collect_names(expr, &mut read_names);
    }
    for name in &read_names {
        if let Some(clock_name) = &clock {
            if name == clock_name {
                return Err(Error::new(
                    crate::error::ErrorKind::Parse,
                    format!("clock '{clock_name}' cannot be used in a logic expression"),
                ));
            }
        }
        let known = input_set.contains(name) || state_set.contains(name) || defs.contains_key(name);
        if !known {
            return Err(Error::new(
                crate::error::ErrorKind::Parse,
                format!("unknown name '{name}'"),
            ));
        }
    }
    // Every combinational output must have an equation (a port assigned with
    // `=`); this is guaranteed by classification, but keep the check explicit.
    for output in &outputs {
        if output.class == OutputClass::Combinational && !combinational.contains_key(&output.name) {
            return Err(Error::new(
                crate::error::ErrorKind::Parse,
                format!("output '{}' has no equation", output.name),
            ));
        }
    }

    let variables = inputs.len() + states.len();
    if variables > usize::from(MAX_VARS) {
        return Err(Error::limit(format!(
            "design has {variables} input/state variables; the engine supports at most {MAX_VARS}"
        )));
    }
    if outputs.len() > 64 {
        return Err(Error::limit(format!(
            "design has {} outputs; the engine supports at most 64",
            outputs.len()
        )));
    }

    // Warnings for unused inputs and locals.
    let mut warnings = Vec::new();

    // Input-only assertions can be decided immediately; output-dependent ones
    // are checked by the switch-level verifier after synthesis.
    let n_inputs = inputs.len();
    let n_inputs_u8 = u8::try_from(n_inputs).unwrap_or(MAX_VARS);
    let input_index: BTreeMap<String, u8> = inputs
        .iter()
        .enumerate()
        .map(|(index, name)| (name.clone(), u8::try_from(index).unwrap_or(MAX_VARS)))
        .collect();
    for expression in &assertions {
        let mut names = BTreeSet::new();
        collect_names(expression, &mut names);
        if names.iter().all(|name| input_set.contains(name)) {
            let table = eval_over_names(expression, &input_index, n_inputs_u8)?;
            match table.constant_value() {
                Some(false) => {
                    return Err(Error::new(
                        crate::error::ErrorKind::Parse,
                        format!("assertion '{expression}' is false for every input assignment"),
                    ));
                }
                Some(true) => warnings.push(format!(
                    "assertion '{expression}' is always true and has no effect"
                )),
                None => {}
            }
        }
    }
    if !assumptions.is_empty() {
        let mut all_variables = input_index.clone();
        for (index, state) in states.iter().enumerate() {
            all_variables.insert(
                state.name.clone(),
                u8::try_from(inputs.len() + index).unwrap_or(MAX_VARS),
            );
        }
        let n_all = u8::try_from(inputs.len() + states.len()).unwrap_or(MAX_VARS);
        let mut care = TruthTable::constant(n_all, true);
        for expression in &assumptions {
            care = care.and(&eval_over_names(expression, &all_variables, n_all)?);
        }
        if u64::from(care.count_ones()) == 1u64 << n_all {
            warnings.push(String::from(
                "assume constraints do not exclude any input/state assignment",
            ));
        }
    }
    for input in &inputs {
        if !read_names.contains(input) {
            warnings.push(format!("input '{input}' is never used"));
        }
    }
    for name in locals.keys() {
        let used = defs
            .iter()
            .any(|(other, expr)| other != name && expr_mentions(expr, name))
            || states.iter().any(|state| expr_mentions(&state.expr, name));
        if !used {
            warnings.push(format!("local name '{name}' is never used"));
        }
    }

    Ok(Design {
        inputs,
        outputs,
        states,
        clock,
        combinational,
        locals,
        assumes: assumptions,
        asserts: assertions,
        warnings,
    })
}

fn collect_names(expr: &Expr, names: &mut BTreeSet<String>) {
    match expr {
        Expr::Const(_) => {}
        Expr::Var(name) => {
            names.insert(name.clone());
        }
        Expr::Call(_, args) => {
            for arg in args {
                collect_names(arg, names);
            }
        }
    }
}

fn expr_mentions(expr: &Expr, needle: &str) -> bool {
    match expr {
        Expr::Const(_) => false,
        Expr::Var(name) => name == needle,
        Expr::Call(_, args) => args.iter().any(|arg| expr_mentions(arg, needle)),
    }
}

/// Evaluate all output functions of a resolved design.
pub fn evaluate(design: &Design) -> Result<Evaluated> {
    let n_total = design.inputs.len() + design.states.len();
    if n_total > usize::from(MAX_VARS) {
        return Err(Error::limit(format!(
            "design has {n_total} input/state variables; the engine supports at most {MAX_VARS}"
        )));
    }
    let n = u8::try_from(n_total).unwrap_or(MAX_VARS);

    let input_set: BTreeSet<String> = design.inputs.iter().cloned().collect();
    let state_set: BTreeSet<String> = design
        .states
        .iter()
        .map(|state| state.name.clone())
        .collect();
    let mut defs = design.locals.clone();
    for output in &design.outputs {
        if output.class == OutputClass::Combinational {
            if let Some(expr) = design.combinational.get(&output.name) {
                defs.insert(output.name.clone(), expr.clone());
            }
        }
    }

    let mut evaluator = Evaluator {
        n,
        input_index: design
            .inputs
            .iter()
            .enumerate()
            .map(|(index, name)| (name.clone(), u8::try_from(index).unwrap_or(MAX_VARS)))
            .collect(),
        state_index: design
            .states
            .iter()
            .enumerate()
            .map(|(index, state)| {
                (
                    state.name.clone(),
                    u8::try_from(design.inputs.len() + index).unwrap_or(MAX_VARS),
                )
            })
            .collect(),
        defs: &defs,
        cache: BTreeMap::new(),
        visiting: Vec::new(),
        clock: design.clock.clone(),
        input_set,
        state_set,
    };

    // Care set: every (input, current state) assignment allowed by the
    // assume constraints. Rows outside this set are don't-cares for the
    // functions that synthesis builds, and verification never visits them.
    let mut variable_index = BTreeMap::<String, u8>::new();
    for (index, name) in design.inputs.iter().enumerate() {
        variable_index.insert(name.clone(), u8::try_from(index).unwrap_or(MAX_VARS));
    }
    for (index, state) in design.states.iter().enumerate() {
        variable_index.insert(
            state.name.clone(),
            u8::try_from(design.inputs.len() + index).unwrap_or(MAX_VARS),
        );
    }
    let mut care = TruthTable::constant(n, true);
    for expr in &design.assumes {
        let table = eval_over_names(expr, &variable_index, n)?;
        care = care.and(&table);
    }
    let care_total = care.count_ones();
    if !design.assumes.is_empty() && care_total == 0 {
        return Err(Error::new(
            crate::error::ErrorKind::Parse,
            "the assume constraints exclude every input/state assignment; at least one must be legal",
        ));
    }
    let total_assignments = 1u64 << n_total;
    let excluded = total_assignments - u64::from(care_total);

    let mut targets = Vec::new();
    for output in &design.outputs {
        match output.class {
            OutputClass::Combinational => {
                let expr = design
                    .combinational
                    .get(&output.name)
                    .ok_or_else(|| Error::internal("missing combinational equation"))?;
                let table = evaluator.eval(expr)?;
                targets.push(Target {
                    name: output.name.clone(),
                    net_name: output.name.clone(),
                    table,
                    care: care.clone(),
                    kind: TargetKind::CombinationalOutput(targets.len()),
                });
            }
            OutputClass::State(index) => {
                let state = design
                    .states
                    .get(index)
                    .ok_or_else(|| Error::internal("state index out of range"))?;
                let table = evaluator.eval(&state.expr)?;
                targets.push(Target {
                    name: format!("{}+", state.name),
                    net_name: state.name.clone(),
                    table,
                    care: care.clone(),
                    kind: TargetKind::NextState(index),
                });
            }
        }
    }

    let mut used_vars = 0u32;
    for target in &targets {
        used_vars |= target.table.support();
    }

    let mut warnings = design.warnings.clone();
    if !design.assumes.is_empty() && excluded > 0 {
        warnings.push(format!(
            "assume constraints exclude {excluded} of {total_assignments} input/state assignments (they become don't-cares)"
        ));
    }
    for target in &targets {
        if let Some(value) = target.table.constant_on_care(&target.care) {
            if let TargetKind::CombinationalOutput(_) = target.kind {
                warnings.push(format!(
                    "combinational output '{}' is constant {} for every legal input/state assignment; its net is tied to {}",
                    target.net_name,
                    u8::from(value),
                    if value { "VDD" } else { "GND" }
                ));
            }
        }
    }

    Ok(Evaluated {
        design: design.clone(),
        n_vars: n,
        targets,
        used_vars,
        var_names: design.variable_names(),
    })
}

/// Apply a Boolean operation to already-evaluated truth tables.
fn apply(op: Op, tables: &[TruthTable]) -> TruthTable {
    match op {
        Op::Not => tables[0].not(),
        Op::Buf => tables[0].clone(),
        Op::And => TruthTable::and_all(tables),
        Op::Or => TruthTable::or_all(tables),
        Op::Nand => TruthTable::and_all(tables).not(),
        Op::Nor => TruthTable::or_all(tables).not(),
        Op::Xor => TruthTable::xor_all(tables),
        Op::Xnor => TruthTable::xor_all(tables).not(),
        Op::Mux => {
            let (sel, high, low) = (&tables[0], &tables[1], &tables[2]);
            sel.and(high).or(&sel.not().and(low))
        }
        Op::OneHot => {
            let mut result = TruthTable::constant(tables[0].vars(), false);
            for (index, table) in tables.iter().enumerate() {
                let mut term = table.clone();
                for (other_index, other) in tables.iter().enumerate() {
                    if other_index != index {
                        term = term.and(&other.not());
                    }
                }
                result = result.or(&term);
            }
            result
        }
        Op::OneHot0 => {
            let mut at_most_one = TruthTable::constant(tables[0].vars(), true);
            for (left_index, left) in tables.iter().enumerate() {
                for right in &tables[left_index + 1..] {
                    at_most_one = at_most_one.and(&left.and(right).not());
                }
            }
            at_most_one
        }
    }
}

/// Evaluate a constraint expression over a fixed set of variable names.
fn eval_over_names(expr: &Expr, variables: &BTreeMap<String, u8>, n: u8) -> Result<TruthTable> {
    match expr {
        Expr::Const(value) => Ok(TruthTable::constant(n, *value)),
        Expr::Var(name) => variables.get(name).map_or_else(
            || {
                Err(Error::new(
                    crate::error::ErrorKind::Parse,
                    format!("unknown input '{name}' in constraint"),
                ))
            },
            |index| Ok(TruthTable::var(n, *index)),
        ),
        Expr::Call(op, args) => {
            let mut tables = Vec::with_capacity(args.len());
            for arg in args {
                tables.push(eval_over_names(arg, variables, n)?);
            }
            Ok(apply(*op, &tables))
        }
    }
}

struct Evaluator<'a> {
    n: u8,
    input_index: BTreeMap<String, u8>,
    state_index: BTreeMap<String, u8>,
    defs: &'a BTreeMap<String, Expr>,
    cache: BTreeMap<String, TruthTable>,
    visiting: Vec<String>,
    clock: Option<String>,
    input_set: BTreeSet<String>,
    state_set: BTreeSet<String>,
}

impl Evaluator<'_> {
    fn eval(&mut self, expr: &Expr) -> Result<TruthTable> {
        match expr {
            Expr::Const(value) => Ok(TruthTable::constant(self.n, *value)),
            Expr::Var(name) => self.eval_name(name),
            Expr::Call(op, args) => {
                let mut tables = Vec::with_capacity(args.len());
                for arg in args {
                    tables.push(self.eval(arg)?);
                }
                Ok(apply(*op, &tables))
            }
        }
    }

    fn eval_name(&mut self, name: &str) -> Result<TruthTable> {
        if let Some(index) = self.input_index.get(name) {
            return Ok(TruthTable::var(self.n, *index));
        }
        if let Some(index) = self.state_index.get(name) {
            return Ok(TruthTable::var(self.n, *index));
        }
        if let Some(clock_name) = &self.clock {
            if name == clock_name {
                return Err(Error::new(
                    crate::error::ErrorKind::Parse,
                    format!("clock '{clock_name}' cannot be used in a logic expression"),
                ));
            }
        }
        if let Some(cached) = self.cache.get(name) {
            return Ok(cached.clone());
        }
        if self.visiting.iter().any(|item| item == name) {
            let mut cycle = self.visiting.clone();
            cycle.push(String::from(name));
            return Err(Error::new(
                crate::error::ErrorKind::Parse,
                format!("combinational cycle: {}", cycle.join(" -> ")),
            ));
        }
        let definition = self.defs.get(name).cloned().ok_or_else(|| {
            Error::new(
                crate::error::ErrorKind::Parse,
                format!("unknown name '{name}'"),
            )
        })?;
        if self.input_set.contains(name) || self.state_set.contains(name) {
            return Err(Error::internal(format!(
                "name '{name}' resolved twice with different roles"
            )));
        }
        self.visiting.push(String::from(name));
        let table = self.eval(&definition);
        self.visiting.pop();
        let table = table?;
        self.cache.insert(String::from(name), table.clone());
        Ok(table)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(source: &str) -> Evaluated {
        compile(source).unwrap()
    }

    #[test]
    fn inverter_design() {
        let evaluated = eval("port: X, Y;\nY = not(X);\n");
        assert_eq!(evaluated.design.inputs, alloc::vec!["X"]);
        assert_eq!(evaluated.design.outputs.len(), 1);
        assert_eq!(evaluated.n_vars, 1);
        let table = &evaluated.targets[0].table;
        assert_eq!(table.count_ones(), 1);
        assert!(table.get(0));
        assert!(!table.get(1));
    }

    #[test]
    fn half_adder_targets() {
        let evaluated = eval("port: X1, X2, S, C;\nS = xor(X1, X2);\nC = and(X1, X2);\n");
        assert_eq!(evaluated.design.inputs.len(), 2);
        assert_eq!(evaluated.targets.len(), 2);
        assert_eq!(evaluated.targets[0].table.count_ones(), 2);
        assert_eq!(evaluated.targets[1].table.count_ones(), 1);
        assert_eq!(evaluated.used_vars, 0b11);
    }

    #[test]
    fn switch_level_mux_expression() {
        let evaluated = eval("port: S, A, B, Y;\nY = mux(S, A, B);\n");
        let table = &evaluated.targets[0].table;
        // Variables are ordered S, A, B. Row index = S + 2*A + 4*B.
        assert!(!table.get(0b000)); // S=0, A=0, B=0 -> B = 0
        assert!(!table.get(0b010)); // S=0, A=1, B=0 -> B = 0
        assert!(table.get(0b011)); // S=1, A=1, B=0 -> A = 1
        assert!(table.get(0b100)); // S=0, A=0, B=1 -> B = 1
        assert!(!table.get(0b101)); // S=1, A=0, B=1 -> A = 0
        assert_eq!(table.count_ones(), 4);
    }

    #[test]
    fn locals_are_expanded() {
        let evaluated = eval("port: A, B, Y;\nt = and(A, B);\nY = not(t);\n");
        assert_eq!(evaluated.design.inputs.len(), 2);
        assert_eq!(evaluated.targets.len(), 1);
        assert_eq!(evaluated.targets[0].table.count_ones(), 3);
    }

    #[test]
    fn sequential_design_gets_implicit_clock() {
        let evaluated = eval("port: T, Q;\nnext<rising>(Q) = xor(T, Q);\n");
        assert_eq!(evaluated.design.clock.as_deref(), Some("CLK"));
        assert_eq!(evaluated.design.states.len(), 1);
        assert_eq!(evaluated.n_vars, 2);
        assert_eq!(evaluated.targets.len(), 1);
        assert!(matches!(
            evaluated.targets[0].kind,
            TargetKind::NextState(0)
        ));
    }

    #[test]
    fn clock_may_be_declared() {
        let evaluated = eval("port: T, Q;\nclock: CK;\nnext<falling>(Q) = xor(T, Q);\n");
        assert_eq!(evaluated.design.clock.as_deref(), Some("CK"));
    }

    #[test]
    fn rejects_unknown_name() {
        let error = compile("port: X, Y;\nY = not(Z);\n").unwrap_err();
        assert!(error.message.contains("unknown name 'Z'"));
    }

    #[test]
    fn rejects_cycles() {
        let error = compile("port: A, Y;\na = not(b);\nb = not(a);\nY = a;\n").unwrap_err();
        assert!(error.message.contains("cycle"), "{}", error.message);
    }

    #[test]
    fn rejects_duplicate_assignment() {
        let error = compile("port: A, Y;\nY = A;\nY = not(A);\n").unwrap_err();
        assert!(error.message.contains("more than once"));
    }

    #[test]
    fn rejects_clock_in_logic() {
        let error = compile("port: CLK, Q;\nnext<rising>(Q) = CLK;\n").unwrap_err();
        assert!(error.message.contains("clock"));
    }

    #[test]
    fn output_can_feed_another_output() {
        let evaluated = eval("port: A, B, Y, Z;\nY = and(A, B);\nZ = not(Y);\n");
        assert_eq!(evaluated.targets.len(), 2);
        // Z = NAND(A, B).
        assert_eq!(evaluated.targets[1].table.count_ones(), 3);
    }

    #[test]
    fn unused_input_warning() {
        let evaluated = eval("port: A, B, Y;\nY = not(A);\n");
        assert!(evaluated
            .design
            .warnings
            .iter()
            .any(|warning| warning.contains("'B'")));
    }
}
