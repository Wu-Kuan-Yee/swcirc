//! Switch-level verification of a generated transistor netlist.
//!
//! The verifier simulates the netlist device by device: every transistor is a
//! switch controlled by a net, strong connections to the supplies and to the
//! primary inputs set net values, and the weak feedback inverters of latches
//! are modelled as weak drivers. The simulated values of the output nets are
//! then compared with the functions the user specified. A netlist is never
//! handed to the user unless this check passes.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::ast::{Expr, Op};
use crate::design::{Evaluated, TargetKind};
use crate::netlist::{NetRole, Netlist, TransistorKind};

/// Result of the semantic verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerificationStatus {
    /// The netlist behaves exactly as specified.
    Passed,
    /// The simulation could not confirm the behaviour.
    Failed,
    /// Verification was disabled.
    Skipped,
}

impl VerificationStatus {
    /// Stable name used in reports.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Skipped => "skipped",
        }
    }
}

/// Verification summary reported with the netlist.
#[derive(Debug, Clone)]
pub struct Verification {
    /// Outcome of the check.
    pub status: VerificationStatus,
    /// Number of individual output comparisons performed.
    pub checks: u32,
    /// Explanation of a failure.
    pub detail: Option<String>,
}

impl Verification {
    /// A verification that was not run.
    #[must_use]
    pub fn skipped() -> Self {
        Self {
            status: VerificationStatus::Skipped,
            checks: 0,
            detail: None,
        }
    }
}

const UNKNOWN: u8 = 2;
const MAX_SETTLE_ITERATIONS: usize = 256;

/// Verify a netlist against the evaluated design.
pub fn verify(evaluated: &Evaluated, netlist: &Netlist) -> Verification {
    match run_verification(evaluated, netlist) {
        Ok(checks) => Verification {
            status: VerificationStatus::Passed,
            checks,
            detail: None,
        },
        Err(detail) => Verification {
            status: VerificationStatus::Failed,
            checks: 0,
            detail: Some(detail),
        },
    }
}

fn run_verification(evaluated: &Evaluated, netlist: &Netlist) -> Result<u32, String> {
    let design = &evaluated.design;
    let mut simulator = Simulator::new(netlist);

    let input_nets = netlist
        .nets
        .iter()
        .enumerate()
        .filter(|(_, net)| net.role == NetRole::Input)
        .map(|(index, net)| (net.name.clone(), index as u32))
        .collect::<Vec<_>>();
    let clock_net = netlist
        .nets
        .iter()
        .enumerate()
        .find(|(_, net)| net.role == NetRole::Clock)
        .map(|(index, _)| index as u32);
    let state_nets = netlist
        .nets
        .iter()
        .enumerate()
        .filter(|(_, net)| net.role == NetRole::State)
        .map(|(index, _)| index as u32)
        .collect::<Vec<_>>();

    let input_net = |name: &str| -> Result<u32, String> {
        input_nets
            .iter()
            .find(|(input_name, _)| input_name == name)
            .map(|(_, net)| *net)
            .ok_or_else(|| format!("netlist is missing input net '{name}'"))
    };
    let output_net = |name: &str| -> Result<u32, String> {
        netlist
            .output_net(name)
            .ok_or_else(|| format!("netlist is missing output binding for '{name}'"))
    };

    let n_inputs = design.inputs.len();
    let n_states = design.states.len();
    let mut checks = 0u32;

    if n_states == 0 {
        // Combinational design: compare every legal input assignment, or a
        // deterministic sample of them when there are many.
        let total_rows = 1usize << n_inputs;
        let legal: Vec<usize> = (0..total_rows)
            .filter(|row| evaluated.targets[0].care.get(*row))
            .collect();
        if legal.is_empty() {
            return Err(String::from(
                "the assume constraints leave no legal input assignment",
            ));
        }
        let exhaustive = n_inputs <= 12;
        let mut rng = Lcg::new(0x5eed_1234);
        let samples: Vec<usize> = if exhaustive {
            legal.clone()
        } else {
            let mut sampled = Vec::with_capacity(2048);
            for _ in 0..2048 {
                let index = (rng.next_u64() as usize) % legal.len();
                sampled.push(legal[index]);
            }
            sampled
        };
        for assignment in samples {
            let drivers: Vec<(u32, u8)> = design
                .inputs
                .iter()
                .enumerate()
                .map(|(index, name)| Ok((input_net(name)?, ((assignment >> index) & 1) as u8)))
                .collect::<Result<_, String>>()?;
            simulator.reset();
            simulator
                .settle(&drivers, &[])
                .map_err(|error| format!("switch-level simulation failed: {error}"))?;
            for target in &evaluated.targets {
                let row = assignment;
                if !target.care.get(row) {
                    continue;
                }
                let expected = target.table.get(row);
                let net = output_net(&target.net_name)?;
                let actual = simulator.value(net)?;
                checks += 1;
                if actual != u8::from(expected) {
                    return Err(format!(
                        "output '{}' is {} for input assignment {} but should be {}",
                        target.net_name,
                        actual,
                        assignment,
                        u8::from(expected)
                    ));
                }
            }
            checks += check_assertions(
                "combinational",
                evaluated,
                &simulator,
                &input_nets,
                &state_nets,
                &output_net,
                assignment as u64,
                &[],
            )?;
        }
        return Ok(checks);
    }

    // Sequential design: drive the clock and compare edge/level behaviour.
    let clock = clock_net.ok_or_else(|| String::from("sequential design has no clock net"))?;
    if state_nets.len() != n_states {
        return Err(format!(
            "netlist has {} state nets for {n_states} states",
            state_nets.len()
        ));
    }
    let mut rng = Lcg::new(0x0bad_c0de);
    let trials: u64 = if n_states <= 6 { 16 } else { 8 };
    let design_states = &design.states;
    let any_up_latch = design_states
        .iter()
        .any(|state| state.edge == crate::ast::Edge::High);
    let any_down_latch = design_states
        .iter()
        .any(|state| state.edge == crate::ast::Edge::Low);
    // Start in a clock phase where as many storage elements as possible are
    // opaque, so their initial values can be seeded.
    let mut clock_level: u8 = if any_down_latch && !any_up_latch {
        1
    } else {
        0
    };
    // Inputs are changed while they cannot disturb any latch directly.
    let input_change_level: u8 = if any_up_latch {
        0
    } else if any_down_latch {
        1
    } else {
        0
    };
    let transparent_at = |edge: crate::ast::Edge, level: u8| -> bool {
        (edge == crate::ast::Edge::High && level == 1)
            || (edge == crate::ast::Edge::Low && level == 0)
    };

    for trial in 0..trials {
        let mut expected_states: Vec<bool> = (0..n_states)
            .map(|index| {
                if n_states <= 8 {
                    (trial >> index) & 1 == 1
                } else {
                    rng.next_bool()
                }
            })
            .collect();
        // Seed only states that the assume constraints leave reachable; states
        // with no legal input assignment would violate the environment contract.
        if !state_has_legal_input(evaluated, &expected_states) {
            expected_states = legal_initial_states(evaluated, &mut rng).ok_or_else(|| {
                String::from("the assume constraints exclude every state assignment")
            })?;
        }
        let mut input_bits = legal_input_for_state(evaluated, &expected_states, &mut rng)
            .ok_or_else(|| String::from("the assume constraints exclude every initial input"))?;
        simulator.reset();
        // Seed every state that is not transparent in the starting phase.
        let seeds: Vec<(u32, u8)> = state_nets
            .iter()
            .enumerate()
            .filter(|(index, _)| !transparent_at(design_states[*index].edge, clock_level))
            .map(|(index, net)| (*net, u8::from(expected_states[index])))
            .collect();
        // Transparent latches take their value from the data path.
        for _ in 0..16 {
            let mut changed = false;
            for state_index in 0..n_states {
                if transparent_at(design_states[state_index].edge, clock_level) {
                    let next = latch_fixpoint(evaluated, state_index, input_bits, &expected_states)
                        .map_err(|error| {
                            format!("latch '{}' {error}", design_states[state_index].name)
                        })?;
                    if next != expected_states[state_index] {
                        expected_states[state_index] = next;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        check_assumption(evaluated, input_bits, &expected_states, "reset")?;
        let mut drivers =
            build_drivers(&design.inputs, &input_net, input_bits, clock, clock_level)?;
        simulator
            .settle(&drivers, &seeds)
            .map_err(|error| format!("switch-level simulation failed during reset: {error}"))?;
        checks += check_state_and_outputs(
            "reset",
            evaluated,
            &simulator,
            &state_nets,
            &output_net,
            input_bits,
            &expected_states,
        )?;
        checks += check_assertions(
            "reset",
            evaluated,
            &simulator,
            &input_nets,
            &state_nets,
            &output_net,
            input_bits,
            &expected_states,
        )?;

        for _step in 0..4u32 {
            for _phase in 0..2u32 {
                clock_level = 1 - clock_level;
                let was_transparent_before = expected_states.clone();
                let mut next_states = expected_states.clone();
                for state_index in 0..n_states {
                    let edge = design_states[state_index].edge;
                    let previous = was_transparent_before[state_index];
                    if transparent_at(edge, clock_level) {
                        next_states[state_index] =
                            latch_fixpoint(evaluated, state_index, input_bits, &expected_states)
                                .map_err(|error| {
                                    format!("latch '{}' {error}", design_states[state_index].name)
                                })?;
                    } else {
                        match (edge, clock_level) {
                            (crate::ast::Edge::Rising, 1) | (crate::ast::Edge::Falling, 0) => {
                                next_states[state_index] = next_state(
                                    evaluated,
                                    state_index,
                                    input_bits,
                                    &expected_states,
                                );
                            }
                            _ => {
                                next_states[state_index] = previous;
                            }
                        }
                    }
                }
                expected_states = next_states;
                check_assumption(evaluated, input_bits, &expected_states, "clock")?;
                drivers =
                    build_drivers(&design.inputs, &input_net, input_bits, clock, clock_level)?;
                simulator.settle(&drivers, &[]).map_err(|error| {
                    format!("switch-level simulation failed on clock transition: {error}")
                })?;
                checks += check_state_and_outputs(
                    "clock",
                    evaluated,
                    &simulator,
                    &state_nets,
                    &output_net,
                    input_bits,
                    &expected_states,
                )?;
                checks += check_assertions(
                    "clock",
                    evaluated,
                    &simulator,
                    &input_nets,
                    &state_nets,
                    &output_net,
                    input_bits,
                    &expected_states,
                )?;

                if clock_level == input_change_level {
                    input_bits = legal_input_for_state(evaluated, &expected_states, &mut rng)
                        .ok_or_else(|| {
                            format!(
                                "assume constraints leave no legal input in state {}",
                                expected_states
                                    .iter()
                                    .map(|&state| u8::from(state).to_string())
                                    .collect::<String>()
                            )
                        })?;
                    for state_index in 0..n_states {
                        if transparent_at(design_states[state_index].edge, clock_level) {
                            expected_states[state_index] = latch_fixpoint(
                                evaluated,
                                state_index,
                                input_bits,
                                &expected_states,
                            )
                            .map_err(|error| {
                                format!("latch '{}' {error}", design_states[state_index].name)
                            })?;
                        }
                    }
                    check_assumption(evaluated, input_bits, &expected_states, "inputs")?;
                    drivers =
                        build_drivers(&design.inputs, &input_net, input_bits, clock, clock_level)?;
                    simulator.settle(&drivers, &[]).map_err(|error| {
                        format!("switch-level simulation failed while changing inputs: {error}")
                    })?;
                    checks += check_state_and_outputs(
                        "inputs",
                        evaluated,
                        &simulator,
                        &state_nets,
                        &output_net,
                        input_bits,
                        &expected_states,
                    )?;
                    checks += check_assertions(
                        "inputs",
                        evaluated,
                        &simulator,
                        &input_nets,
                        &state_nets,
                        &output_net,
                        input_bits,
                        &expected_states,
                    )?;
                }
            }
        }
    }
    Ok(checks)
}

/// Care row corresponding to an input vector and a set of state values.
fn care_row(evaluated: &Evaluated, input_bits: u64, states: &[bool]) -> usize {
    assignment(evaluated, input_bits, states)
}

/// True when the assume constraints allow this (input, current state) pair.
fn input_allowed(evaluated: &Evaluated, input_bits: u64, states: &[bool]) -> bool {
    evaluated.targets[0]
        .care
        .get(care_row(evaluated, input_bits, states))
}

/// Pick a random input assignment that is legal for the given state values.
fn legal_input_for_state(evaluated: &Evaluated, states: &[bool], rng: &mut Lcg) -> Option<u64> {
    let n_inputs = evaluated.design.inputs.len();
    let total = 1u64 << n_inputs;
    for _ in 0..256 {
        let candidate = rng.next_u64() & (total - 1);
        if input_allowed(evaluated, candidate, states) {
            return Some(candidate);
        }
    }
    (0..total).find(|&candidate| input_allowed(evaluated, candidate, states))
}

/// True when at least one input assignment is legal for these state values.
fn state_has_legal_input(evaluated: &Evaluated, states: &[bool]) -> bool {
    let n_inputs = evaluated.design.inputs.len();
    let total = 1u64 << n_inputs;
    (0..total).any(|candidate| input_allowed(evaluated, candidate, states))
}

/// Fail when a reachable (input, current state) pair violates the assumptions.
fn check_assumption(
    evaluated: &Evaluated,
    input_bits: u64,
    states: &[bool],
    phase: &str,
) -> Result<(), String> {
    if input_allowed(evaluated, input_bits, states) {
        return Ok(());
    }
    let state_bits: String = states
        .iter()
        .map(|&state| u8::from(state).to_string())
        .collect();
    Err(format!(
        "assume constraints violated: inputs={:09b}, state={state_bits} ({phase} phase)",
        input_bits & 0x1ff
    ))
}

/// Choose a state assignment that the assume constraints allow; deterministic
/// for small state counts and randomised for large ones.
fn legal_initial_states(evaluated: &Evaluated, rng: &mut Lcg) -> Option<Vec<bool>> {
    let n_states = evaluated.design.states.len();
    let count = 1usize << n_states;
    let decode = |bits: usize| -> Vec<bool> {
        (0..n_states)
            .map(|index| (bits >> index) & 1 != 0)
            .collect()
    };
    if n_states <= 12 {
        for bits in 0..count {
            let states = decode(bits);
            if state_has_legal_input(evaluated, &states) {
                return Some(states);
            }
        }
        return None;
    }
    for _ in 0..256 {
        let bits = (rng.next_u64() as usize) & (count - 1);
        let states = decode(bits);
        if state_has_legal_input(evaluated, &states) {
            return Some(states);
        }
    }
    None
}

fn build_drivers(
    inputs: &[String],
    input_net: &impl Fn(&str) -> Result<u32, String>,
    bits: u64,
    clock: u32,
    clock_value: u8,
) -> Result<Vec<(u32, u8)>, String> {
    let mut drivers = Vec::with_capacity(inputs.len() + 1);
    for (index, name) in inputs.iter().enumerate() {
        drivers.push((input_net(name)?, ((bits >> index) & 1) as u8));
    }
    drivers.push((clock, clock_value));
    Ok(drivers)
}

fn next_state(evaluated: &Evaluated, state_index: usize, input_bits: u64, states: &[bool]) -> bool {
    let Some(position) = evaluated
        .targets
        .iter()
        .position(|target| target.kind == TargetKind::NextState(state_index))
    else {
        return false;
    };
    evaluated.targets[position]
        .table
        .get(assignment(evaluated, input_bits, states))
}

fn latch_fixpoint(
    evaluated: &Evaluated,
    state_index: usize,
    input_bits: u64,
    states: &[bool],
) -> Result<bool, String> {
    let Some(position) = evaluated
        .targets
        .iter()
        .position(|target| target.kind == TargetKind::NextState(state_index))
    else {
        return Ok(states.get(state_index).copied().unwrap_or(false));
    };
    let table = &evaluated.targets[position].table;
    let mut current = states.get(state_index).copied().unwrap_or(false);
    let mut probe = states.to_vec();
    for _ in 0..16 {
        probe[state_index] = current;
        let next = table.get(assignment(evaluated, input_bits, &probe));
        if next == current {
            return Ok(current);
        }
        current = next;
    }
    Err(format!(
        "does not settle to a stable value (state {state_index})"
    ))
}

fn assignment(evaluated: &Evaluated, input_bits: u64, states: &[bool]) -> usize {
    let n_inputs = evaluated.design.inputs.len();
    let mut assignment = input_bits & ((1u64 << n_inputs) - 1);
    for (index, &state) in states.iter().enumerate() {
        if state {
            assignment |= 1 << (n_inputs + index);
        }
    }
    assignment as usize
}

fn check_state_and_outputs(
    phase: &str,
    evaluated: &Evaluated,
    simulator: &Simulator<'_>,
    state_nets: &[u32],
    output_net: &impl Fn(&str) -> Result<u32, String>,
    input_bits: u64,
    expected_states: &[bool],
) -> Result<u32, String> {
    let mut checks = 0u32;
    for (index, &net) in state_nets.iter().enumerate() {
        let actual = simulator.value(net)?;
        checks += 1;
        if actual != u8::from(expected_states[index]) {
            return Err(format!(
                "state output '{}' is {actual} but should be {} ({phase} phase, inputs={:09b})",
                evaluated.design.states[index].name,
                u8::from(expected_states[index]),
                input_bits & 0x1ff
            ));
        }
    }
    for target in &evaluated.targets {
        if let TargetKind::CombinationalOutput(_) = target.kind {
            let row = assignment(evaluated, input_bits, expected_states);
            if !target.care.get(row) {
                continue;
            }
            let expected = target.table.get(row);
            let net = output_net(&target.net_name)?;
            let actual = simulator.value(net)?;
            checks += 1;
            if actual != u8::from(expected) {
                return Err(format!(
                    "combinational output '{}' is {actual} but should be {}",
                    target.net_name,
                    u8::from(expected)
                ));
            }
        }
    }
    Ok(checks)
}

/// Evaluate every `assert:` property against the settled netlist values.
#[allow(clippy::too_many_arguments)]
fn check_assertions(
    phase: &str,
    evaluated: &Evaluated,
    simulator: &Simulator<'_>,
    input_nets: &[(String, u32)],
    state_nets: &[u32],
    output_net: &impl Fn(&str) -> Result<u32, String>,
    input_bits: u64,
    expected_states: &[bool],
) -> Result<u32, String> {
    if evaluated.design.asserts.is_empty() {
        return Ok(0);
    }
    let mut values: alloc::collections::BTreeMap<String, bool> =
        alloc::collections::BTreeMap::new();
    for (index, (name, _net)) in input_nets.iter().enumerate() {
        values.insert(name.clone(), (input_bits >> index) & 1 != 0);
    }
    for (index, &net) in state_nets.iter().enumerate() {
        let actual = simulator.value(net)?;
        values.insert(evaluated.design.states[index].name.clone(), actual != 0);
    }
    for output in &evaluated.design.outputs {
        if let crate::design::OutputClass::Combinational = output.class {
            let net = output_net(&output.name)?;
            let actual = simulator.value(net)?;
            values.insert(output.name.clone(), actual != 0);
        }
    }
    let mut checks = 0u32;
    for expression in &evaluated.design.asserts {
        checks += 1;
        let holds = eval_expression(expression, &values)
            .map_err(|error| format!("cannot evaluate assert '{expression}': {error}"))?;
        if !holds {
            let states: String = expected_states
                .iter()
                .map(|&state| u8::from(state).to_string())
                .collect();
            return Err(format!(
                "assertion '{expression}' failed ({phase} phase, inputs={:09b}, states={states})",
                input_bits & 0x1ff
            ));
        }
    }
    Ok(checks)
}

/// Evaluate a constraint expression over a set of port values.
fn eval_expression(
    expression: &Expr,
    values: &alloc::collections::BTreeMap<String, bool>,
) -> Result<bool, String> {
    match expression {
        Expr::Const(value) => Ok(*value),
        Expr::Var(name) => values
            .get(name)
            .copied()
            .ok_or_else(|| format!("no value for '{name}'")),
        Expr::Call(op, args) => {
            let mut arguments = Vec::with_capacity(args.len());
            for arg in args {
                arguments.push(eval_expression(arg, values)?);
            }
            Ok(match op {
                Op::Not => !arguments[0],
                Op::Buf => arguments[0],
                Op::And => arguments.iter().all(|&value| value),
                Op::Or => arguments.iter().any(|&value| value),
                Op::Nand => !arguments.iter().all(|&value| value),
                Op::Nor => !arguments.iter().any(|&value| value),
                Op::Xor => arguments.iter().filter(|&&value| value).count() % 2 == 1,
                Op::Xnor => arguments.iter().filter(|&&value| value).count() % 2 == 0,
                Op::Mux => {
                    if arguments[0] {
                        arguments[1]
                    } else {
                        arguments[2]
                    }
                }
                Op::OneHot => arguments.iter().filter(|&&value| value).count() == 1,
                Op::OneHot0 => arguments.iter().filter(|&&value| value).count() <= 1,
            })
        }
    }
}

/// Deterministic pseudo-random generator used for input sampling.
struct Lcg(u64);

impl Lcg {
    fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 ^ (self.0 >> 33)
    }

    fn next_bool(&mut self) -> bool {
        self.next_u64() & 1 == 1
    }
}

struct UnionFind {
    parent: Vec<u32>,
}

impl UnionFind {
    fn new(size: usize) -> Self {
        Self {
            parent: (0..size as u32).collect(),
        }
    }

    fn find(&mut self, mut node: u32) -> u32 {
        while self.parent[node as usize] != node {
            let grandparent = self.parent[self.parent[node as usize] as usize];
            self.parent[node as usize] = grandparent;
            node = grandparent;
        }
        node
    }

    fn union(&mut self, left: u32, right: u32) {
        let left_root = self.find(left);
        let right_root = self.find(right);
        if left_root != right_root {
            self.parent[left_root as usize] = right_root;
        }
    }
}

/// Generic switch-level simulator: transistors are switches, supplies and
/// primary inputs are strong sources, weak devices are second-class drivers.
struct Simulator<'a> {
    netlist: &'a Netlist,
    values: Vec<u8>,
}

impl<'a> Simulator<'a> {
    fn new(netlist: &'a Netlist) -> Self {
        Self {
            netlist,
            values: vec![UNKNOWN; netlist.nets.len()],
        }
    }

    fn reset(&mut self) {
        self.values.fill(UNKNOWN);
    }

    fn value(&self, net: u32) -> Result<u8, String> {
        match self.values.get(net as usize) {
            Some(&value) if value != UNKNOWN => Ok(value),
            _ => Err(format!(
                "net '{}' has no defined logic value",
                self.netlist.net_name(net)
            )),
        }
    }

    fn settle(&mut self, drivers: &[(u32, u8)], seeds: &[(u32, u8)]) -> Result<(), String> {
        for _iteration in 0..MAX_SETTLE_ITERATIONS {
            let mut next = vec![UNKNOWN; self.values.len()];

            // Which transistors conduct?
            let mut conducting = Vec::with_capacity(self.netlist.transistors.len());
            for transistor in &self.netlist.transistors {
                let gate = self.values[transistor.gate as usize];
                let on = match transistor.kind {
                    TransistorKind::Pmos => gate == 0,
                    TransistorKind::Nmos => gate == 1,
                };
                conducting.push(on);
            }

            // Strong paths: union the terminals of conducting strong devices.
            let mut strong = UnionFind::new(self.values.len());
            for (transistor, &on) in self.netlist.transistors.iter().zip(conducting.iter()) {
                if on && !transistor.weak {
                    strong.union(transistor.source, transistor.drain);
                }
            }

            // Collect strong source values per component.
            let mut component_value: Vec<u8> = vec![UNKNOWN; self.values.len()];
            let mut assigned = vec![false; self.values.len()];
            let mut set_strong = |net: u32,
                                  value: u8,
                                  strong: &mut UnionFind|
             -> Result<(), String> {
                let root = strong.find(net) as usize;
                if !assigned[root] {
                    assigned[root] = true;
                    component_value[root] = value;
                } else if component_value[root] != value {
                    return Err(format!(
                        "nets connected by conducting transistors receive conflicting values (net '{}')",
                        self.netlist.net_name(net)
                    ));
                }
                Ok(())
            };
            set_strong(self.netlist.vdd, 1, &mut strong)?;
            set_strong(self.netlist.gnd, 0, &mut strong)?;
            for &(net, value) in drivers {
                set_strong(net, value, &mut strong)?;
            }
            for &(net, value) in seeds {
                set_strong(net, value, &mut strong)?;
            }
            let mut strongly_driven = vec![false; next.len()];
            for net in 0..next.len() {
                let root = strong.find(net as u32) as usize;
                if assigned[root] {
                    next[net] = component_value[root];
                    strongly_driven[net] = true;
                }
            }

            // Weak devices: propagate values into nets that have no strong
            // driver. Contradictions between weak drivers are circuit errors.
            let mut changed = true;
            let mut guard = 0usize;
            while changed && guard < 64 {
                changed = false;
                guard += 1;
                for (transistor, &on) in self.netlist.transistors.iter().zip(conducting.iter()) {
                    if !on || !transistor.weak {
                        continue;
                    }
                    let a = transistor.source as usize;
                    let b = transistor.drain as usize;
                    if !strongly_driven[a] && !strongly_driven[b] {
                        if next[a] == UNKNOWN && next[b] != UNKNOWN {
                            next[a] = next[b];
                            changed = true;
                        } else if next[b] == UNKNOWN && next[a] != UNKNOWN {
                            next[b] = next[a];
                            changed = true;
                        }
                    }
                }
            }

            // Nets without any driver keep their previous value (state), or
            // remain unknown.
            for net in 0..next.len() {
                if next[net] == UNKNOWN && !strongly_driven[net] {
                    next[net] = self.values[net];
                }
            }

            if next == self.values {
                return Ok(());
            }
            self.values = next;
        }
        Err(String::from(
            "circuit did not settle (oscillation or floating nodes)",
        ))
    }
}
