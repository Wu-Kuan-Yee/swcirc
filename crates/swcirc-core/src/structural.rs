//! Structural fallback synthesis for designs that are too large for the exact
//! search.
//!
//! Every output and next-state function is compiled into a shared reduced
//! ordered binary decision diagram (ROBDD). Each BDD node is then mapped to a
//! static CMOS gate implementing a 2:1 multiplexer:
//!
//! ```text
//! f = s ? hi : lo
//! ¬f = (s + ¬lo) · (¬s + ¬hi)
//! ```
//!
//! The pull-down network of that gate is a series connection of two parallel
//! pairs (four devices, eight transistors); each node also gets a two
//! transistor inverter so that both polarities are available to its parents. A
//! node with a constant child collapses to a two-device AND/OR style gate. The
//! result is functionally correct and verified like every other netlist, but it
//! is a structural mapping, not a minimised network, so it is reported with
//! `mode: "heuristic"`.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::error::{Error, Result};
use crate::spnet::SpTree;
use crate::synth::{Gate, Mode, NetSignal, Network};
use crate::truth::{TruthTable, MAX_VARS};

/// BDD terminal ids.
const FALSE: u32 = 0;
const TRUE: u32 = 1;

/// Hard limits of the structural mapper. They keep a pathological design from
/// exhausting memory or the user's patience; a design that exceeds them gets a
/// clear `limit` error instead of a partial answer.
const NODE_LIMIT: usize = 12_000;
const WORK_LIMIT: u64 = 400_000_000;
const TRANSISTOR_LIMIT: u32 = 120_000;

struct BddNode {
    /// Recursion level (which variable is tested here).
    level: u8,
    /// Compact variable index of the selector signal.
    var: u8,
    /// Child for the selector being one.
    hi: u32,
    /// Child for the selector being zero.
    lo: u32,
}

struct Bdd {
    nodes: Vec<BddNode>,
    roots: Vec<u32>,
}

/// Synthesise a structural (non-minimal) network for the given functions.
///
/// The functions are over `n <= MAX_VARS` variables; `primary_indices` records
/// which original design variables the compact variables correspond to and is
/// copied into the returned network.
pub fn synthesize(targets: &[TruthTable], primary_indices: &[usize]) -> Result<Network> {
    if targets.is_empty() {
        return Err(Error::internal(
            "structural synthesis called without targets",
        ));
    }
    let n = targets[0].vars();
    if n > MAX_VARS {
        return Err(Error::limit(alloc::format!(
            "structural synthesis supports at most {MAX_VARS} variables, the design uses {n}"
        )));
    }

    // Build with the natural variable order; for moderately sized designs also
    // try the reversed order and keep the smaller diagram.
    let natural: Vec<u8> = (0..n).collect();
    let (mut best_bdd, mut best_count) = build_bdd(targets, n, &natural)?;
    if best_count > 2_000 && n <= 14 {
        let reversed: Vec<u8> = (0..n).rev().collect();
        if let Ok((bdd, count)) = build_bdd(targets, n, &reversed) {
            if count < best_count {
                best_bdd = bdd;
                best_count = count;
            }
        }
    }
    let _ = best_count;
    materialize(&best_bdd, n, primary_indices)
}

fn build_bdd(targets: &[TruthTable], n: u8, order: &[u8]) -> Result<(Bdd, usize)> {
    let mut builder = Builder::new(order);
    let mut roots = Vec::with_capacity(targets.len());
    for target in targets {
        let table = permute(target, n, order);
        let root = builder.build(&table, n, 0)?;
        roots.push(root);
    }
    let count = builder.node_count();
    Ok((
        Bdd {
            nodes: builder.nodes,
            roots,
        },
        count,
    ))
}

/// Reorder the variables of a truth table so that BDD level `k` tests the
/// original variable `order[k]`.
fn permute(table: &TruthTable, n: u8, order: &[u8]) -> Vec<u64> {
    let words = table.words().len();
    let identity = order
        .iter()
        .enumerate()
        .all(|(index, &var)| var as usize == index);
    if identity {
        return table.words().to_vec();
    }
    let rows = 1usize << n;
    let reversed = order
        .iter()
        .enumerate()
        .all(|(index, &var)| var as usize == n as usize - 1 - index);
    let mut out = vec![0u64; words];
    for row in 0..rows {
        let new_row = if reversed {
            reverse_low_bits(row as u32, n) as usize
        } else {
            let mut value = 0usize;
            for (index, &var) in order.iter().enumerate() {
                if (row >> var) & 1 == 1 {
                    value |= 1 << index;
                }
            }
            value
        };
        if table.get(row) {
            out[new_row / 64] |= 1u64 << (new_row % 64);
        }
    }
    out
}

fn reverse_low_bits(value: u32, bits: u8) -> u32 {
    if bits >= 32 {
        value.reverse_bits()
    } else {
        value.reverse_bits() >> (32 - u32::from(bits))
    }
}

struct Builder {
    order: Vec<u8>,
    nodes: Vec<BddNode>,
    unique: BTreeMap<(u8, u32, u32), u32>,
    memo: BTreeMap<(u8, u64), u32>,
    work: u64,
}

impl Builder {
    fn new(order: &[u8]) -> Self {
        Self {
            order: order.to_vec(),
            nodes: vec![
                BddNode {
                    level: 0,
                    var: 0,
                    hi: 0,
                    lo: 0,
                },
                BddNode {
                    level: 0,
                    var: 0,
                    hi: 1,
                    lo: 1,
                },
            ],
            unique: BTreeMap::new(),
            memo: BTreeMap::new(),
            work: 0,
        }
    }

    fn node_count(&self) -> usize {
        self.nodes.len().saturating_sub(2)
    }

    /// Build the BDD of the function in `table`, starting at BDD `level`.
    ///
    /// `table` holds `2^(n - level)` bits; bit `i` selects the truth value for
    /// the row formed by the remaining variables.
    fn build(&mut self, table: &[u64], n: u8, level: u8) -> Result<u32> {
        let bits = 1usize << (n - level);
        self.work += bits as u64;
        if self.work > WORK_LIMIT {
            return Err(Error::limit(String::from(
                "structural synthesis exceeded its work budget; the design is too complex for the fallback mapper",
            )));
        }
        if all_zeros(table, bits) {
            return Ok(FALSE);
        }
        if all_ones(table, bits) {
            return Ok(TRUE);
        }
        let key = (level, fingerprint(table, level));
        if let Some(&node) = self.memo.get(&key) {
            return Ok(node);
        }
        if self.node_count() >= NODE_LIMIT {
            return Err(Error::limit(alloc::format!(
                "structural synthesis needs more than {NODE_LIMIT} BDD nodes; the design is too complex for the fallback mapper"
            )));
        }
        let half_bits = bits / 2;
        let lo_table = cofactor(table, half_bits, 0);
        let hi_table = cofactor(table, half_bits, 1);
        let lo = self.build(&lo_table, n, level + 1)?;
        let hi = self.build(&hi_table, n, level + 1)?;
        let var = self.order[usize::from(level)];
        let node = if hi == lo {
            hi
        } else if let Some(&node) = self.unique.get(&(var, hi, lo)) {
            node
        } else {
            let id = u32::try_from(self.nodes.len()).unwrap_or(u32::MAX);
            self.nodes.push(BddNode { level, var, hi, lo });
            self.unique.insert((var, hi, lo), id);
            id
        };
        self.memo.insert(key, node);
        Ok(node)
    }
}

fn fingerprint(table: &[u64], level: u8) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64 ^ u64::from(level);
    for &word in table {
        hash ^= word;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn all_zeros(table: &[u64], bits: usize) -> bool {
    if table.is_empty() {
        return true;
    }
    for (index, &word) in table.iter().enumerate() {
        let remaining = bits.saturating_sub(index * 64);
        let mask = if remaining >= 64 {
            u64::MAX
        } else {
            (1u64 << remaining) - 1
        };
        if word & mask != 0 {
            return false;
        }
    }
    true
}

fn all_ones(table: &[u64], bits: usize) -> bool {
    if table.is_empty() {
        return true;
    }
    let full_words = bits / 64;
    let tail = bits % 64;
    for (index, &word) in table.iter().enumerate() {
        let expected = if index < full_words {
            u64::MAX
        } else if index == full_words && tail > 0 {
            (1u64 << tail) - 1
        } else {
            0
        };
        if word != expected {
            return false;
        }
    }
    true
}

/// Extract the cofactor of a truth table with respect to the lowest variable.
fn cofactor(table: &[u64], half_bits: usize, value: u32) -> Vec<u64> {
    let mut out = vec![0u64; half_bits.div_ceil(64)];
    for index in 0..half_bits {
        let source = index * 2 + value as usize;
        if (table[source / 64] >> (source % 64)) & 1 == 1 {
            out[index / 64] |= 1u64 << (index % 64);
        }
    }
    out
}

fn materialize(bdd: &Bdd, n: u8, primary_indices: &[usize]) -> Result<Network> {
    let mut network = Network {
        vars: n,
        primary_indices: primary_indices.to_vec(),
        gates: Vec::new(),
        outputs: Vec::with_capacity(bdd.roots.len()),
        cost: 0,
        mode: Mode::Heuristic,
        optimal: false,
        expanded: 0,
        candidates: 0,
        warnings: Vec::new(),
    };
    let mut variable_negatives: Vec<Option<u32>> = vec![None; usize::from(n)];
    let mut node_positive: Vec<Option<u32>> = vec![None; bdd.nodes.len()];
    let mut node_negative: Vec<Option<u32>> = vec![None; bdd.nodes.len()];

    // Children always have a higher BDD level than their parent, so mapping
    // the nodes from the deepest level upwards makes every child signal
    // available before it is used.
    let mut order: Vec<u32> = (2..u32::try_from(bdd.nodes.len()).unwrap_or(2)).collect();
    order.sort_by_key(|&index| core::cmp::Reverse(bdd.nodes[index as usize].level));

    for id in order {
        let node = &bdd.nodes[id as usize];
        let var = usize::from(node.var);
        let var_positive = node.var as u32;
        let hi_terminal = node.hi <= 1;
        let lo_terminal = node.lo <= 1;

        let (positive, negative) = if hi_terminal && !lo_terminal {
            let lo_negative = child_negative(&node_negative, node.lo)?;
            if node.hi == TRUE {
                // f = s + lo  ->  ¬f = ¬s · ¬lo
                let var_negative =
                    ensure_variable_negative(&mut network, &mut variable_negatives, var)?;
                let positive = push_gate(
                    &mut network,
                    SpTree::Series(vec![SpTree::Leaf(var_negative), SpTree::Leaf(lo_negative)]),
                    2,
                )?;
                (positive, None)
            } else {
                // f = ¬s · lo  ->  ¬f = s + ¬lo
                let positive = push_gate(
                    &mut network,
                    SpTree::Parallel(vec![SpTree::Leaf(var_positive), SpTree::Leaf(lo_negative)]),
                    2,
                )?;
                (positive, None)
            }
        } else if !hi_terminal && lo_terminal {
            // f = ¬s + hi  (lo == 1) or f = s · hi (lo == 0)
            let hi_negative = child_negative(&node_negative, node.hi)?;
            if node.lo == TRUE {
                let positive = push_gate(
                    &mut network,
                    SpTree::Series(vec![SpTree::Leaf(var_positive), SpTree::Leaf(hi_negative)]),
                    2,
                )?;
                (positive, None)
            } else {
                let var_negative =
                    ensure_variable_negative(&mut network, &mut variable_negatives, var)?;
                let positive = push_gate(
                    &mut network,
                    SpTree::Parallel(vec![SpTree::Leaf(var_negative), SpTree::Leaf(hi_negative)]),
                    2,
                )?;
                (positive, None)
            }
        } else if hi_terminal && lo_terminal {
            // hi != lo because equal children are reduced.
            if node.hi == TRUE {
                // f = s
                let var_negative =
                    ensure_variable_negative(&mut network, &mut variable_negatives, var)?;
                (var_positive, Some(var_negative))
            } else {
                // f = ¬s
                let var_negative =
                    ensure_variable_negative(&mut network, &mut variable_negatives, var)?;
                (var_negative, Some(var_positive))
            }
        } else {
            // General 2:1 multiplexer:
            // ¬f = (s + ¬lo) · (¬s + ¬hi)
            let hi_negative = child_negative(&node_negative, node.hi)?;
            let lo_negative = child_negative(&node_negative, node.lo)?;
            let var_negative =
                ensure_variable_negative(&mut network, &mut variable_negatives, var)?;
            let positive = push_gate(
                &mut network,
                SpTree::Series(vec![
                    SpTree::Parallel(vec![SpTree::Leaf(var_positive), SpTree::Leaf(lo_negative)]),
                    SpTree::Parallel(vec![SpTree::Leaf(var_negative), SpTree::Leaf(hi_negative)]),
                ]),
                4,
            )?;
            (positive, None)
        };
        let negative = match negative {
            Some(signal) => signal,
            None => push_gate(&mut network, SpTree::Leaf(positive), 1)?,
        };
        node_positive[id as usize] = Some(positive);
        node_negative[id as usize] = Some(negative);
    }

    for &root in &bdd.roots {
        let output = match root {
            FALSE => NetSignal::Constant(false),
            TRUE => NetSignal::Constant(true),
            node => NetSignal::Signal(
                node_positive[node as usize]
                    .ok_or_else(|| Error::internal("BDD root was not materialised"))?,
            ),
        };
        network.outputs.push(output);
    }
    Ok(network)
}

fn child_negative(node_negative: &[Option<u32>], child: u32) -> Result<u32> {
    node_negative
        .get(child as usize)
        .copied()
        .flatten()
        .ok_or_else(|| Error::internal("BDD child signal was not materialised"))
}

fn ensure_variable_negative(
    network: &mut Network,
    cache: &mut [Option<u32>],
    variable: usize,
) -> Result<u32> {
    if let Some(signal) = cache[variable] {
        return Ok(signal);
    }
    let signal = push_gate(network, SpTree::Leaf(variable as u32), 1)?;
    cache[variable] = Some(signal);
    Ok(signal)
}

/// Add a complementary CMOS gate whose pull-down network is `pdn`.
fn push_gate(network: &mut Network, pdn: SpTree<u32>, leaves: u8) -> Result<u32> {
    let cost = u32::from(leaves) * 2;
    if network.cost + cost > TRANSISTOR_LIMIT {
        return Err(Error::limit(alloc::format!(
            "structural synthesis needs more than {TRANSISTOR_LIMIT} transistors; the design is too large for the fallback mapper"
        )));
    }
    let signal = u32::try_from(usize::from(network.vars) + network.gates.len())
        .map_err(|_| Error::internal("signal index overflow in structural mapper"))?;
    let mut inputs: Vec<u32> = pdn.leaves();
    let mut unique = Vec::with_capacity(inputs.len());
    for input in inputs.drain(..) {
        if !unique.contains(&input) {
            unique.push(input);
        }
    }
    network.gates.push(Gate {
        pun: pdn.dual(),
        pdn,
        inputs: unique,
        leaves,
        cost,
    });
    network.cost += cost;
    Ok(signal)
}
