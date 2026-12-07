//! Transistor-count minimising synthesis of static complementary CMOS
//! networks.
//!
//! A static CMOS gate is an inverting series-parallel gate: its pull-down
//! network is a series-parallel composition of NMOS devices and its pull-up
//! network is the dual composition of PMOS devices. The cost of a gate is two
//! transistors per device in the pull-down network (the same count appears in
//! the pull-up network). Primary inputs are free; every gate output is a
//! signal that can drive further gates.
//!
//! The exact search is a uniform-cost search over *sets of available signals*.
//! A state is the set of functions produced by the gates chosen so far; the
//! cost is the total transistor count. From a state, every series-parallel gate
//! whose inputs are available signals is a transition. The first state that
//! covers all target functions is therefore a provably minimal network within
//! the model (gates with at most [`Options::max_leaves`] stacked devices).

use alloc::collections::{BTreeMap, BTreeSet, BinaryHeap};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;

use crate::collections::WordKeyMap;
use crate::error::{Error, Result};
use crate::spnet::{compile_shape, shapes, Insn, SpTree};
use crate::truth::TruthTable;

/// Maximum number of variables for which the exact search is attempted.
///
/// The state space of the exact search grows with the number of Boolean
/// functions of the design's variables; four variables is the largest size for
/// which the default budgets are useful in practice. Larger designs are
/// rejected with a clear limit error instead of exhausting memory or time.
pub const MAX_EXACT_VARS: u8 = 4;

/// Search effort presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effort {
    /// Small budget, useful for interactive typing.
    Fast,
    /// Default budget.
    Balanced,
    /// Large budget; may take noticeably longer on hard designs.
    Exhaustive,
}

impl Effort {
    /// Maximum number of search states expanded for this effort.
    #[must_use]
    pub fn max_states(self) -> u64 {
        match self {
            Self::Fast => 100,
            Self::Balanced => 350,
            Self::Exhaustive => 12_000,
        }
    }

    /// Name used in reports.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Fast => "fast",
            Self::Balanced => "balanced",
            Self::Exhaustive => "exhaustive",
        }
    }
}

/// How a network was obtained.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Proven minimal within the synthesis model.
    Exact,
    /// Structural heuristic result; minimality is not proven.
    Heuristic,
}

impl Mode {
    /// Name used in reports.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Exact => "exact",
            Self::Heuristic => "heuristic",
        }
    }
}

/// Options that control the synthesis search.
#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// Search effort preset.
    pub effort: Effort,
    /// Maximum number of devices allowed in one pull-down network.
    pub max_leaves: u8,
    /// Upper limit on the transistor count of a solution.
    pub max_cost: u32,
    /// Override the state budget derived from `effort`.
    pub max_states: Option<u64>,
    /// Maximum number of gates in a synthesised network (None = unlimited).
    pub max_gates: Option<u8>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            effort: Effort::Balanced,
            max_leaves: 4,
            max_cost: 160,
            max_states: None,
            max_gates: None,
        }
    }
}

/// Reference to a signal that drives an output net.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetSignal {
    /// Output is a constant, tied to `VDD` or `GND`.
    Constant(bool),
    /// Output is driven by the primary signal or gate with this index.
    Signal(u32),
}

/// One static CMOS gate in a synthesised network.
#[derive(Debug, Clone)]
pub struct Gate {
    /// Pull-down network; leaves are signal indices.
    pub pdn: SpTree<u32>,
    /// Pull-up network (the dual of `pdn`).
    pub pun: SpTree<u32>,
    /// Input signals in first-use order.
    pub inputs: Vec<u32>,
    /// Number of devices in the pull-down network.
    pub leaves: u8,
    /// Transistor count of this gate (pull-up plus pull-down).
    pub cost: u32,
}

/// A synthesised multi-output network of static CMOS gates.
#[derive(Debug, Clone)]
pub struct Network {
    /// Number of primary signals; signal ids `0..vars` are the kept primary
    /// variables, ids `vars..` are gate outputs in dependency order.
    pub vars: u8,
    /// Indices (in the original truth-table variable order) of the primary
    /// variables that the network uses, in signal order.
    pub primary_indices: Vec<usize>,
    /// Gates in topological order.
    pub gates: Vec<Gate>,
    /// Driver of each target output, in target order.
    pub outputs: Vec<NetSignal>,
    /// Total transistor count.
    pub cost: u32,
    /// How the network was produced.
    pub mode: Mode,
    /// True when minimality was proven.
    pub optimal: bool,
    /// Number of search states expanded.
    pub expanded: u64,
    /// Number of gate candidates evaluated.
    pub candidates: u64,
    /// Non-fatal notes about the synthesis run.
    pub warnings: Vec<String>,
}

/// A target function together with its care mask in the compact 64-bit
/// representation used by the exact search.
#[derive(Debug, Clone, Copy)]
struct TargetSpec {
    /// The required function; only rows selected by `care` matter.
    target: u64,
    /// Rows that the environment can actually present.
    care: u64,
}

impl TargetSpec {
    /// True when a candidate function satisfies this target on every care row.
    fn matches(self, candidate: u64) -> bool {
        (candidate ^ self.target) & self.care == 0
    }

    fn covered_by_signal(self, signals: &[u64]) -> bool {
        signals.iter().any(|&signal| self.matches(signal))
    }

    fn constant_false(self) -> bool {
        self.matches(0)
    }

    fn constant_true(self) -> bool {
        self.matches(u64::MAX)
    }
}

/// Synthesise a transistor network for the given output functions.
///
/// `targets` are the Boolean functions to realise and `care` marks the rows
/// that the environment can actually present. Rows outside the care set are
/// don't-cares that the search may fill in however it likes. The result is
/// minimal when `optimal` is true.
pub fn synthesize(targets: &[TruthTable], care: &[TruthTable], opts: Options) -> Result<Network> {
    if targets.is_empty() {
        return Err(Error::internal("synthesis called without targets"));
    }
    if targets.len() != care.len() {
        return Err(Error::internal(
            "synthesis targets and care sets have different lengths",
        ));
    }
    let n = targets[0].vars();
    for (target, care) in targets.iter().zip(care.iter()) {
        if target.vars() != n || care.vars() != n {
            return Err(Error::internal("target functions have different arity"));
        }
    }

    // Which variables does the design actually depend on?
    let mut used = 0u32;
    for target in targets {
        used |= target.support();
    }
    let primary_indices: Vec<usize> = (0..usize::from(n))
        .filter(|index| used & (1u32 << index) != 0)
        .collect();
    let compact_vars = u8::try_from(primary_indices.len()).unwrap_or(u8::MAX);

    // Project every target onto the used variables. The care mask must be
    // existentially projected: a target row is legal when at least one original
    // assignment that maps to it is legal (the target does not depend on the
    // dropped variables by construction).
    let projected: Vec<TruthTable> = targets
        .iter()
        .map(|target| target.project(&primary_indices))
        .collect();
    let projected_care: Vec<TruthTable> = care
        .iter()
        .map(|care| care.project_exists(&primary_indices))
        .collect();

    // Targets that are constant on all care rows need no logic at all.
    let constants: Vec<Option<bool>> = projected
        .iter()
        .zip(projected_care.iter())
        .map(|(table, care)| table.constant_on_care(care))
        .collect();
    if constants.iter().all(Option::is_some) {
        let outputs = constants
            .iter()
            .map(|value| NetSignal::Constant(value.unwrap_or(false)))
            .collect();
        return Ok(Network {
            vars: 0,
            primary_indices,
            gates: Vec::new(),
            outputs,
            cost: 0,
            mode: Mode::Exact,
            optimal: true,
            expanded: 0,
            candidates: 0,
            warnings: Vec::new(),
        });
    }

    let fallback_reason: Option<String> = if compact_vars <= MAX_EXACT_VARS {
        let specs: Vec<TargetSpec> = projected
            .iter()
            .zip(projected_care.iter())
            .map(|(target, care)| TargetSpec {
                target: compact_bits(target),
                care: compact_bits(care),
            })
            .collect();
        let all_mask = mask_for(compact_vars);
        let budget = opts.max_states.unwrap_or_else(|| opts.effort.max_states());
        let mut find_opts = opts;
        find_opts.max_cost = 300;
        let find_budget = (budget * 2).clamp(1_200, 30_000);
        let upper = best_first_search(&specs, compact_vars, all_mask, find_opts, find_budget);
        match upper {
            Some(mut network) => {
                let cap = network.cost.saturating_sub(2);
                if cap < 2 {
                    network.optimal = true;
                    network.primary_indices = primary_indices;
                    return Ok(network);
                }
                let mut exact_opts = opts;
                exact_opts.max_cost = cap;
                match exact_search(&specs, compact_vars, all_mask, exact_opts, budget) {
                    SearchOutcome::Found(minimal) => {
                        return Ok(Network {
                            vars: compact_vars,
                            primary_indices,
                            warnings: Vec::new(),
                            ..minimal
                        });
                    }
                    SearchOutcome::NoSolutionWithinCap {
                        expanded,
                        candidates,
                    } => {
                        // No network with fewer transistors exists: the best
                        // first result is minimal.
                        network.optimal = true;
                        network.expanded = expanded;
                        network.candidates = candidates;
                        network.primary_indices = primary_indices;
                        return Ok(network);
                    }
                    SearchOutcome::BudgetExhausted { expanded, .. } => {
                        // The best-first phase already found a valid, verified
                        // network; only its minimality could not be proven.
                        network.expanded = expanded;
                        network.optimal = false;
                        network.primary_indices = primary_indices;
                        network.warnings.push(format!(
                            "the network is valid and verified, but its minimality was not proven within the current search budget ({budget} states); use --effort exhaustive to search further"
                        ));
                        return Ok(network);
                    }
                }
            }
            None => {
                let outcome = exact_search(&specs, compact_vars, all_mask, opts, budget);
                match outcome {
                    SearchOutcome::Found(minimal) => {
                        return Ok(Network {
                            vars: compact_vars,
                            primary_indices,
                            warnings: Vec::new(),
                            ..minimal
                        });
                    }
                    SearchOutcome::NoSolutionWithinCap { .. } => Some(format!(
                        "the exact search found no network with at most {} transistors",
                        opts.max_cost
                    )),
                    SearchOutcome::BudgetExhausted {
                        expanded,
                        candidates,
                    } => Some(format!(
                        "the exact search exceeded its {budget}-state budget ({expanded} states expanded, {candidates} candidates evaluated)"
                    )),
                }
            }
        }
    } else {
        Some(format!(
            "the design depends on {compact_vars} input/state variables, more than the {MAX_EXACT_VARS} the exact search supports"
        ))
    };

    let reason =
        fallback_reason.unwrap_or_else(|| String::from("the exact search was not applicable"));
    // The structural mapper needs complete functions: fill every don't-care row
    // with zero. Verification only inspects the care rows, so this arbitrary
    // completion does not affect correctness.
    let completed: Vec<TruthTable> = projected
        .iter()
        .zip(projected_care.iter())
        .map(|(target, care)| target.and(care))
        .collect();
    let mut network = crate::structural::synthesize(&completed, &primary_indices)?;
    network.warnings.push(format!(
        "{reason}; the reported network is a verified structural heuristic (shared BDD mapped to static CMOS multiplexers) and is not proven minimal"
    ));
    Ok(network)
}

// ---------------------------------------------------------------------------
// Exact search
// ---------------------------------------------------------------------------

enum SearchOutcome {
    /// A network was found; with uniform-cost ordering this is minimal within
    /// the configured cost ceiling.
    Found(Network),
    /// Every state within the cost ceiling was explored and no network exists.
    NoSolutionWithinCap { expanded: u64, candidates: u64 },
    /// The state budget ran out before the search space was exhausted.
    BudgetExhausted { expanded: u64, candidates: u64 },
}

struct StateRec {
    funcs: Vec<u64>,
    cost: u32,
    parent: u32,
    gate: Option<GateRec>,
}

struct GateRec {
    func: u64,
    shape_index: u32,
    labels: Vec<u64>,
    leaves: u8,
}

const ROOT_PARENT: u32 = u32::MAX;

struct Program {
    k: u8,
    shape_index: u32,
    insns: Vec<Insn>,
    /// Permutations of leaf positions that give distinct labelled shapes.
    labelings: Vec<[u8; 5]>,
}

struct ProgramSet {
    shapes: Vec<SpTree<u8>>,
    programs: Vec<Program>,
}

fn exact_search(
    specs: &[TargetSpec],
    n: u8,
    all_mask: u64,
    opts: Options,
    max_states: u64,
) -> SearchOutcome {
    let base: Vec<u64> = (0..n).map(|index| var_mask(n, index)).collect();
    let programs = build_programs(usize::from(opts.max_leaves));

    let mut searcher = Searcher {
        arena: vec![StateRec {
            funcs: Vec::new(),
            cost: 0,
            parent: ROOT_PARENT,
            gate: None,
        }],
        visited: WordKeyMap::with_capacity(4096),
        buckets: vec![Vec::new(); (opts.max_cost as usize) / 2 + 1],
        expanded: 0,
        candidates: 0,
        max_states,
        max_cost: opts.max_cost,
        max_gates: opts.max_gates.unwrap_or(255),
    };
    searcher.visited.insert(Vec::new(), 0);
    searcher.buckets[0].push(0);

    let mut state_index = 0usize;
    while state_index < searcher.buckets.len() {
        while let Some(state_id) = searcher.buckets[state_index].pop() {
            // Goal test before expanding the state.
            if is_goal(specs, &base, &searcher.arena[state_id as usize].funcs) {
                let network = reconstruct(
                    &searcher.arena,
                    state_id,
                    &programs,
                    specs,
                    &base,
                    n,
                    searcher.expanded,
                    searcher.candidates,
                );
                return SearchOutcome::Found(network);
            }
            if searcher.expanded >= searcher.max_states {
                return SearchOutcome::BudgetExhausted {
                    expanded: searcher.expanded,
                    candidates: searcher.candidates,
                };
            }
            if (searcher.arena[state_id as usize].funcs.len() as u8) < searcher.max_gates {
                searcher.expand(state_id, &programs, &base, all_mask);
            }
            searcher.expanded += 1;
        }
        state_index += 1;
    }
    SearchOutcome::NoSolutionWithinCap {
        expanded: searcher.expanded,
        candidates: searcher.candidates,
    }
}

/// A best-first (weighted A*) search used to find a good network quickly.
///
/// The priority is `cost + weight * missing_targets`; it is not admissible, so
/// the result is only an upper bound, but it is found fast and gives the exact
/// search a tight cost ceiling.
fn best_first_search(
    specs: &[TargetSpec],
    n: u8,
    all_mask: u64,
    opts: Options,
    max_states: u64,
) -> Option<Network> {
    best_first_search_weighted(specs, n, all_mask, opts, max_states, 40)
}

fn best_first_search_weighted(
    specs: &[TargetSpec],
    n: u8,
    all_mask: u64,
    opts: Options,
    max_states: u64,
    weight: u64,
) -> Option<Network> {
    let base: Vec<u64> = (0..n).map(|index| var_mask(n, index)).collect();
    let programs = build_programs(usize::from(opts.max_leaves));

    let mut arena: Vec<StateRec> = vec![StateRec {
        funcs: Vec::new(),
        cost: 0,
        parent: ROOT_PARENT,
        gate: None,
    }];
    let mut visited = WordKeyMap::with_capacity(4096);
    visited.insert(Vec::new(), 0);
    let mut heap = BinaryHeap::new();
    heap.push(HeapEntry {
        priority: missing_count(specs, &base, &[]) as u64 * weight,
        cost: 0,
        id: 0,
    });
    let mut expanded = 0u64;
    let mut candidates = 0u64;

    while let Some(entry) = heap.pop() {
        let id = entry.id;
        {
            let funcs = arena[id as usize].funcs.clone();
            if is_goal(specs, &base, &funcs) {
                let network =
                    reconstruct(&arena, id, &programs, specs, &base, n, expanded, candidates);
                return Some(network);
            }
            if expanded >= max_states {
                return None;
            }
        }
        let (funcs, cost) = {
            let record = &arena[id as usize];
            (record.funcs.clone(), record.cost)
        };
        if funcs.len() as u8 >= opts.max_gates.unwrap_or(255) {
            expanded += 1;
            continue;
        }
        let available = merge_sorted(&base, &funcs);
        let max_gates = opts.max_gates.unwrap_or(255);
        let mut counter = 0u64;
        let mut added = 0u32;
        let visited_ref = &mut visited;
        let arena_ref = &mut arena;
        let heap_ref = &mut heap;
        let mut expanded_ref = &mut expanded;
        enumerate_candidates(
            &available,
            &programs,
            cost,
            opts.max_cost,
            all_mask,
            &mut |candidate| {
                counter += 1;
                let k = candidate.k;
                let value = candidate.value;
                if value == 0 || value == all_mask || max_gates <= funcs.len() as u8 {
                    return;
                }
                let new_cost = cost + u32::from(k) * 2;
                if new_cost > opts.max_cost {
                    return;
                }
                let mut new_funcs = Vec::with_capacity(funcs.len() + 1);
                match funcs.binary_search(&value) {
                    Ok(_) => return,
                    Err(position) => {
                        new_funcs.extend_from_slice(&funcs[..position]);
                        new_funcs.push(value);
                        new_funcs.extend_from_slice(&funcs[position..]);
                    }
                }
                if !visited_ref.insert(new_funcs.clone(), 0) {
                    return;
                }
                let new_id = u32::try_from(arena_ref.len()).unwrap_or(u32::MAX);
                let missing = missing_count(specs, &base, &new_funcs);
                let priority = u64::from(new_cost) + u64::from(missing) * weight;
                arena_ref.push(StateRec {
                    funcs: new_funcs,
                    cost: new_cost,
                    parent: id,
                    gate: Some(GateRec {
                        func: value,
                        shape_index: candidate.shape_index,
                        labels: candidate.labels[..usize::from(k)].to_vec(),
                        leaves: k,
                    }),
                });
                heap_ref.push(HeapEntry {
                    priority,
                    cost: new_cost,
                    id: new_id,
                });
                added += 1;
            },
        );
        candidates += counter;
        let _ = added;
        let _ = &mut expanded_ref;
        expanded += 1;
    }
    None
}

fn missing_count(specs: &[TargetSpec], base: &[u64], funcs: &[u64]) -> u32 {
    let mut missing = 0;
    for &spec in specs {
        if spec.covered_by_signal(base)
            || spec.covered_by_signal(funcs)
            || spec.constant_false()
            || spec.constant_true()
        {
            continue;
        }
        missing += 1;
    }
    missing
}

struct HeapEntry {
    priority: u64,
    cost: u32,
    id: u32,
}

impl PartialEq for HeapEntry {
    fn eq(&self, other: &Self) -> bool {
        self.priority == other.priority && self.cost == other.cost && self.id == other.id
    }
}

impl Eq for HeapEntry {}

impl PartialOrd for HeapEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for HeapEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        // Reverse ordering: lower priority first, then lower cost, then lower id.
        other
            .priority
            .cmp(&self.priority)
            .then_with(|| other.cost.cmp(&self.cost))
            .then_with(|| other.id.cmp(&self.id))
    }
}

struct Searcher {
    arena: Vec<StateRec>,
    visited: WordKeyMap<u32>,
    buckets: Vec<Vec<u32>>,
    expanded: u64,
    candidates: u64,
    max_states: u64,
    max_cost: u32,
    max_gates: u8,
}

impl Searcher {
    fn expand(&mut self, state_id: u32, programs: &ProgramSet, base: &[u64], all_mask: u64) {
        let (funcs, cost) = {
            let record = &self.arena[state_id as usize];
            (record.funcs.clone(), record.cost)
        };
        let available = merge_sorted(base, &funcs);
        let max_gates = self.max_gates;
        let mut counter = 0u64;
        let visited = &mut self.visited;
        let arena = &mut self.arena;
        let buckets = &mut self.buckets;
        let max_cost = self.max_cost;
        enumerate_candidates(
            &available,
            programs,
            cost,
            max_cost,
            all_mask,
            &mut |candidate| {
                counter += 1;
                let value = candidate.value;
                if value == 0 || value == all_mask || max_gates <= funcs.len() as u8 {
                    return;
                }
                let k = candidate.k;
                let new_cost = cost + u32::from(k) * 2;
                if new_cost > max_cost {
                    return;
                }
                let mut new_funcs = Vec::with_capacity(funcs.len() + 1);
                match funcs.binary_search(&value) {
                    Ok(_) => return,
                    Err(position) => {
                        new_funcs.extend_from_slice(&funcs[..position]);
                        new_funcs.push(value);
                        new_funcs.extend_from_slice(&funcs[position..]);
                    }
                }
                if !visited.insert(new_funcs.clone(), 0) {
                    return;
                }
                let id = u32::try_from(arena.len()).unwrap_or(u32::MAX);
                arena.push(StateRec {
                    funcs: new_funcs,
                    cost: new_cost,
                    parent: state_id,
                    gate: Some(GateRec {
                        func: value,
                        shape_index: candidate.shape_index,
                        labels: candidate.labels[..usize::from(k)].to_vec(),
                        leaves: k,
                    }),
                });
                let bucket = usize::try_from(new_cost / 2).unwrap_or(0);
                if bucket < buckets.len() {
                    buckets[bucket].push(id);
                }
            },
        );
        self.candidates += counter;
    }
}

/// A gate candidate produced by [`enumerate_candidates`].
struct Candidate {
    value: u64,
    shape_index: u32,
    labels: [u64; 5],
    k: u8,
}

/// Enumerate every single-gate candidate available from `available` signals.
fn enumerate_candidates(
    available: &[u64],
    programs: &ProgramSet,
    cost: u32,
    max_cost: u32,
    all_mask: u64,
    emit: &mut impl FnMut(Candidate),
) {
    for program in &programs.programs {
        let k = program.k;
        let gate_cost = u32::from(k) * 2;
        if cost + gate_cost > max_cost {
            continue;
        }
        let mut stack = [0u64; 8];
        let mut labels = [0u64; 5];
        if k == 1 {
            for &signal in available {
                labels[0] = signal;
                let value = (!signal) & all_mask;
                emit(Candidate {
                    value,
                    shape_index: program.shape_index,
                    labels,
                    k,
                });
            }
            continue;
        }
        for_each_combination(available.len(), usize::from(k), |indices| {
            for labeling in &program.labelings {
                for (position, &source) in labeling.iter().enumerate() {
                    labels[position] = available[indices[usize::from(source)]];
                }
                let value = (!eval_program(&program.insns, &labels, &mut stack)) & all_mask;
                emit(Candidate {
                    value,
                    shape_index: program.shape_index,
                    labels,
                    k,
                });
            }
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn reconstruct(
    arena: &[StateRec],
    goal: u32,
    programs: &ProgramSet,
    specs: &[TargetSpec],
    base: &[u64],
    n: u8,
    expanded: u64,
    candidates: u64,
) -> Network {
    // Collect the gate chain from the root to the goal.
    let mut chain = Vec::new();
    let mut cursor = goal;
    while cursor != ROOT_PARENT {
        let record = &arena[cursor as usize];
        if let Some(gate) = &record.gate {
            chain.push((
                cursor,
                gate.func,
                gate.shape_index,
                gate.labels.clone(),
                gate.leaves,
            ));
        }
        cursor = record.parent;
    }
    chain.reverse();

    let mut signal_of: BTreeMap<u64, u32> = BTreeMap::new();
    for (index, &function) in base.iter().enumerate() {
        signal_of.insert(function, u32::try_from(index).unwrap_or(0));
    }
    let mut gates = Vec::with_capacity(chain.len());
    for (index, (_state, function, shape_index, labels, leaves)) in chain.iter().enumerate() {
        let shape = &programs.shapes[*shape_index as usize];
        let signal_id = u32::try_from(usize::from(n) + index).unwrap_or(u32::MAX);
        let pdn = shape.map(&|position: &u8| {
            *signal_of
                .get(&labels[usize::from(*position)])
                .expect("leaf signal is available")
        });
        let pun = pdn.dual();
        let mut inputs = pdn.leaves();
        let mut seen = BTreeSet::new();
        inputs.retain(|input| seen.insert(*input));
        gates.push(Gate {
            pdn,
            pun,
            inputs,
            leaves: *leaves,
            cost: u32::from(*leaves) * 2,
        });
        signal_of.insert(*function, signal_id);
    }

    let mut outputs = Vec::with_capacity(specs.len());
    for spec in specs {
        // A constant driver is free, so prefer it when it satisfies the care set.
        if spec.constant_false() {
            outputs.push(NetSignal::Constant(false));
            continue;
        }
        if spec.constant_true() {
            outputs.push(NetSignal::Constant(true));
            continue;
        }
        let signal = signal_of
            .iter()
            .find(|(function, _)| spec.matches(**function))
            .map(|(_, signal)| *signal);
        if let Some(signal) = signal {
            outputs.push(NetSignal::Signal(signal));
        } else {
            // Should not happen: the goal guarantees coverage.
            outputs.push(NetSignal::Constant(false));
        }
    }

    let cost = arena[goal as usize].cost;
    Network {
        vars: n,
        primary_indices: Vec::new(),
        gates,
        outputs,
        cost,
        mode: Mode::Exact,
        optimal: true,
        expanded,
        candidates,
        warnings: Vec::new(),
    }
}

fn is_goal(specs: &[TargetSpec], base: &[u64], funcs: &[u64]) -> bool {
    for &spec in specs {
        if spec.covered_by_signal(base)
            || spec.covered_by_signal(funcs)
            || spec.constant_false()
            || spec.constant_true()
        {
            continue;
        }
        return false;
    }
    true
}

fn merge_sorted(left: &[u64], right: &[u64]) -> Vec<u64> {
    let mut merged = Vec::with_capacity(left.len() + right.len());
    let mut i = 0;
    let mut j = 0;
    while i < left.len() && j < right.len() {
        if left[i] <= right[j] {
            merged.push(left[i]);
            i += 1;
        } else {
            merged.push(right[j]);
            j += 1;
        }
    }
    merged.extend_from_slice(&left[i..]);
    merged.extend_from_slice(&right[j..]);
    merged
}

fn eval_program(insns: &[Insn], labels: &[u64; 5], stack: &mut [u64; 8]) -> u64 {
    let mut depth = 0usize;
    for insn in insns {
        match insn {
            Insn::Leaf(position) => {
                stack[depth] = labels[usize::from(*position)];
                depth += 1;
            }
            Insn::And => {
                depth -= 1;
                stack[depth - 1] &= stack[depth];
            }
            Insn::Or => {
                depth -= 1;
                stack[depth - 1] |= stack[depth];
            }
        }
    }
    stack[0]
}

fn build_programs(max_leaves: usize) -> ProgramSet {
    let mut all_shapes = Vec::new();
    let mut programs = Vec::new();
    for leaf_count in 1..=max_leaves {
        let mut dedupe = BTreeSet::new();
        for shape in shapes(leaf_count) {
            let key = shape.canonical_key();
            if !dedupe.insert(key) {
                continue;
            }
            let shape_index = u32::try_from(all_shapes.len()).unwrap_or(u32::MAX);
            let insns = compile_shape(&shape);
            let labelings = labelings(&shape, leaf_count);
            programs.push(Program {
                k: u8::try_from(leaf_count).unwrap_or(1),
                shape_index,
                insns,
                labelings,
            });
            all_shapes.push(shape);
        }
    }
    ProgramSet {
        shapes: all_shapes,
        programs,
    }
}

/// All distinct labelings of a shape with labels `0..k-1`, represented as
/// position -> source slot permutations. Labelings that only differ by a tree
/// automorphism are removed so the same gate function is evaluated once.
fn labelings(shape: &SpTree<u8>, k: usize) -> Vec<[u8; 5]> {
    let mut permutations = Vec::new();
    let mut current = [0u8; 5];
    let mut used = [false; 5];
    fn generate(
        depth: usize,
        k: usize,
        current: &mut [u8; 5],
        used: &mut [bool; 5],
        out: &mut Vec<[u8; 5]>,
    ) {
        if depth == k {
            out.push(*current);
            return;
        }
        for candidate in 0..k {
            if used[candidate] {
                continue;
            }
            used[candidate] = true;
            current[depth] = u8::try_from(candidate).unwrap_or(0);
            generate(depth + 1, k, current, used, out);
            used[candidate] = false;
        }
    }
    generate(0, k, &mut current, &mut used, &mut permutations);

    let mut representatives = Vec::new();
    let mut seen = BTreeSet::new();
    for permutation in permutations {
        let labelled = relabel(shape, &permutation).canonical();
        if seen.insert(labelled.canonical_key()) {
            representatives.push(permutation);
        }
    }
    representatives
}

/// Replace every leaf position `i` with the label `mapping[i]`.
fn relabel(shape: &SpTree<u8>, mapping: &[u8; 5]) -> SpTree<u8> {
    match shape {
        SpTree::Leaf(position) => SpTree::Leaf(mapping[usize::from(*position)]),
        SpTree::Series(children) => SpTree::Series(
            children
                .iter()
                .map(|child| relabel(child, mapping))
                .collect(),
        ),
        SpTree::Parallel(children) => SpTree::Parallel(
            children
                .iter()
                .map(|child| relabel(child, mapping))
                .collect(),
        ),
    }
}

fn for_each_combination(n: usize, k: usize, mut visit: impl FnMut(&[usize])) {
    if k > n || k == 0 {
        return;
    }
    let mut indices = vec![0usize; k];
    fn recurse(
        start: usize,
        depth: usize,
        n: usize,
        k: usize,
        indices: &mut [usize],
        visit: &mut impl FnMut(&[usize]),
    ) {
        if depth == k {
            visit(indices);
            return;
        }
        let remaining = k - depth - 1;
        for index in start..=(n - remaining - 1) {
            indices[depth] = index;
            recurse(index + 1, depth + 1, n, k, indices, visit);
        }
    }
    recurse(0, 0, n, k, &mut indices, &mut visit);
}

/// Truth table of variable `index` as a 64-bit function (for `n <= 6`).
#[must_use]
pub fn var_mask(n: u8, index: u8) -> u64 {
    let mut mask = 0u64;
    let stride = 1usize << index;
    let block = stride * 2;
    let rows = 1usize << n;
    let mut row = stride;
    while row < rows {
        for offset in 0..stride {
            mask |= 1u64 << (row + offset);
        }
        row += block;
    }
    mask
}

/// Bit mask covering the `2^n` rows of an `n`-variable function.
#[must_use]
pub fn mask_for(n: u8) -> u64 {
    let rows = 1u32 << n;
    if rows >= 64 {
        u64::MAX
    } else {
        (1u64 << rows) - 1
    }
}

fn compact_bits(table: &TruthTable) -> u64 {
    table.words().first().copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design;
    use crate::truth::TruthTable;

    fn functions(source: &str) -> Vec<TruthTable> {
        let evaluated = design::compile(source).unwrap();
        evaluated
            .targets
            .into_iter()
            .map(|target| target.table)
            .collect()
    }

    fn network_cost(source: &str) -> Network {
        let targets = functions(source);
        let care: Vec<TruthTable> = targets
            .iter()
            .map(|target| TruthTable::constant(target.vars(), true))
            .collect();
        let opts = Options {
            effort: Effort::Balanced,
            ..Options::default()
        };
        synthesize(&targets, &care, opts).unwrap()
    }

    #[test]
    fn inverter_is_two_transistors() {
        let network = network_cost("port: X, Y;\nY = not(X);\n");
        assert!(network.optimal);
        assert_eq!(network.cost, 2);
        assert_eq!(network.gates.len(), 1);
        assert_eq!(network.gates[0].leaves, 1);
    }

    #[test]
    fn nand_is_four_transistors() {
        let network = network_cost("port: X1, X2, Y;\nY = not(and(X1, X2));\n");
        assert!(network.optimal);
        assert_eq!(network.cost, 4);
        assert_eq!(network.gates[0].leaves, 2);
    }

    #[test]
    fn xor_is_ten_transistors() {
        let network = network_cost("port: X1, X2, Y;\nY = xor(X1, X2);\n");
        assert!(network.optimal);
        assert_eq!(
            network.cost,
            10,
            "gates={:?} expanded={}",
            network.gates.len(),
            network.expanded
        );
    }

    #[test]
    fn half_adder_is_fourteen_transistors() {
        let network = network_cost("port: X1, X2, S, C;\nS = xor(X1, X2);\nC = and(X1, X2);\n");
        assert!(network.optimal);
        assert_eq!(
            network.cost,
            14,
            "gates={:?} expanded={}",
            network.gates.len(),
            network.expanded
        );
    }

    #[test]
    fn full_adder_is_twenty_eight_transistors() {
        let network = network_cost(
            "port: X1, X2, CL, S, C;\nS = xor(xor(X1, X2), CL);\nC = xor(and(X1, X2), and(xor(X1, X2), CL));\n",
        );
        assert_eq!(network.cost, 28, "gates={:?}", network.gates.len());
        assert_eq!(network.gates.len(), 5);
    }

    #[test]
    fn constant_output_needs_no_transistors() {
        let network = network_cost("port: Y;\nY = 1;\n");
        assert_eq!(network.cost, 0);
        assert_eq!(network.outputs, vec![NetSignal::Constant(true)]);
    }

    #[test]
    fn buffer_output_is_free() {
        let network = network_cost("port: A, Y;\nY = A;\n");
        assert_eq!(network.cost, 0);
        assert_eq!(network.outputs, vec![NetSignal::Signal(0)]);
    }

    #[test]
    fn var_mask_shapes() {
        assert_eq!(var_mask(2, 0), 0b1010);
        assert_eq!(var_mask(2, 1), 0b1100);
        assert_eq!(var_mask(3, 0), 0b1010_1010);
        assert_eq!(mask_for(2), 0b1111);
        assert_eq!(mask_for(6), u64::MAX);
    }
}
