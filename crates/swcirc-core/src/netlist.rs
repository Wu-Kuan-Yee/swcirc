//! Transistor netlist model and assembly from a synthesised gate network.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::design::{Evaluated, TargetKind};
use crate::error::{Error, Result};
use crate::spnet::SpTree;
use crate::synth::{Gate, NetSignal, Network};

/// Role of a net in the circuit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetRole {
    /// Positive supply rail.
    Vdd,
    /// Ground rail.
    Gnd,
    /// Primary data input.
    Input,
    /// Combinational output.
    Output,
    /// Registered state output.
    State,
    /// Clock input.
    Clock,
    /// Inverted clock generated on chip.
    ClockBar,
    /// Connection inside a gate or storage element.
    Internal,
}

impl NetRole {
    /// Stable name used in reports.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Vdd => "vdd",
            Self::Gnd => "gnd",
            Self::Input => "input",
            Self::Output => "output",
            Self::State => "state",
            Self::Clock => "clock",
            Self::ClockBar => "clock_bar",
            Self::Internal => "internal",
        }
    }
}

/// A named electrical net.
#[derive(Debug, Clone)]
pub struct Net {
    /// Net name as printed in reports and on schematics.
    pub name: String,
    /// Role of the net.
    pub role: NetRole,
    /// Additional port names that resolve to the same net.
    pub aliases: Vec<String>,
}

/// MOSFET type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransistorKind {
    /// P-channel MOSFET.
    Pmos,
    /// N-channel MOSFET.
    Nmos,
}

impl TransistorKind {
    /// Stable name used in reports.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Pmos => "pmos",
            Self::Nmos => "nmos",
        }
    }
}

/// One MOSFET with all terminals resolved to net indices.
#[derive(Debug, Clone)]
pub struct Transistor {
    /// Reference designator such as `M0`.
    pub name: String,
    /// Device type.
    pub kind: TransistorKind,
    /// Gate net.
    pub gate: u32,
    /// Source net.
    pub source: u32,
    /// Drain net.
    pub drain: u32,
    /// Bulk (body) net.
    pub bulk: u32,
    /// True for the deliberately weak feedback devices of latches.
    pub weak: bool,
}

/// Relative strength of a gate's output drivers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strength {
    /// Normal, minimum-sized static gate.
    Strong,
    /// Weak feedback inverter used inside a latch loop.
    Weak,
}

impl Strength {
    /// Stable name used in reports.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Strong => "strong",
            Self::Weak => "weak",
        }
    }
}

/// Edge sensitivity of a flip-flop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DffEdge {
    /// Rising clock edge.
    Rising,
    /// Falling clock edge.
    Falling,
}

impl DffEdge {
    /// Stable name used in reports.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Rising => "rising",
            Self::Falling => "falling",
        }
    }
}

/// Transparency phase of a level-sensitive latch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatchPhase {
    /// Transparent while the clock is high.
    High,
    /// Transparent while the clock is low.
    Low,
}

impl LatchPhase {
    /// Stable name used in reports.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Low => "low",
        }
    }
}

/// Polarity of a transmission-gate enable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TgSense {
    /// Conducts while the enable net is high.
    High,
    /// Conducts while the enable net is low.
    Low,
}

impl TgSense {
    /// Stable name used in reports.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Low => "low",
        }
    }
}

/// A schematic-friendly primitive of the netlist.
#[derive(Debug, Clone)]
pub enum Primitive {
    /// Complementary static CMOS gate.
    Cmos {
        /// Primitive id.
        id: String,
        /// Net driven by the gate.
        output: u32,
        /// Unique input nets in first-use order.
        inputs: Vec<u32>,
        /// Pull-up network (PMOS transistors).
        pun: SpTree<u32>,
        /// Pull-down network (NMOS transistors).
        pdn: SpTree<u32>,
        /// Driver strength.
        strength: Strength,
    },
    /// Transmission gate.
    Tg {
        /// Primitive id.
        id: String,
        /// One side of the switch.
        a: u32,
        /// Other side of the switch.
        b: u32,
        /// Control net.
        enable: u32,
        /// Polarity of the control net that closes the switch.
        sense: TgSense,
        /// NMOS transistor id.
        nmos: u32,
        /// PMOS transistor id.
        pmos: u32,
    },
    /// Level-sensitive latch.
    Latch {
        /// Primitive id.
        id: String,
        /// Transparency phase.
        phase: LatchPhase,
        /// Data input net.
        d: u32,
        /// State output net.
        q: u32,
        /// Clock net.
        enable: u32,
        /// Child primitive ids.
        children: Vec<String>,
    },
    /// Edge-triggered flip-flop.
    Dff {
        /// Primitive id.
        id: String,
        /// Triggering edge.
        edge: DffEdge,
        /// Data input net.
        d: u32,
        /// State output net.
        q: u32,
        /// Clock net.
        clock: u32,
        /// Child primitive ids.
        children: Vec<String>,
    },
}

/// Binding of an output port to the net that drives it.
#[derive(Debug, Clone)]
pub struct BoundOutput {
    /// Port name.
    pub name: String,
    /// Net that carries the output value (may be `VDD`/`GND` for constants).
    pub net: u32,
}

/// A complete transistor-level circuit.
#[derive(Debug, Clone)]
pub struct Netlist {
    /// Nets in id order.
    pub nets: Vec<Net>,
    /// Transistors in id order.
    pub transistors: Vec<Transistor>,
    /// Hierarchical primitives for drawing and manual assembly.
    pub primitives: Vec<Primitive>,
    /// Net index of the positive supply.
    pub vdd: u32,
    /// Net index of ground.
    pub gnd: u32,
    /// Output port bindings, in design output order.
    pub outputs: Vec<BoundOutput>,
}

impl Netlist {
    /// Number of PMOS transistors.
    #[must_use]
    pub fn pmos_count(&self) -> usize {
        self.transistors
            .iter()
            .filter(|transistor| transistor.kind == TransistorKind::Pmos)
            .count()
    }

    /// Number of NMOS transistors.
    #[must_use]
    pub fn nmos_count(&self) -> usize {
        self.transistors
            .iter()
            .filter(|transistor| transistor.kind == TransistorKind::Nmos)
            .count()
    }

    /// Number of complementary CMOS gates.
    #[must_use]
    pub fn gate_count(&self) -> usize {
        self.primitives
            .iter()
            .filter(|primitive| matches!(primitive, Primitive::Cmos { .. }))
            .count()
    }

    /// Number of inverter gates.
    #[must_use]
    pub fn inverter_count(&self) -> usize {
        self.primitives
            .iter()
            .filter(|primitive| match primitive {
                Primitive::Cmos { pdn, .. } => pdn.leaf_count() == 1,
                _ => false,
            })
            .count()
    }

    /// Net name by id.
    #[must_use]
    pub fn net_name(&self, id: u32) -> &str {
        self.nets
            .get(id as usize)
            .map_or("<invalid net>", |net| net.name.as_str())
    }

    /// Transistor name by id.
    #[must_use]
    pub fn transistor_name(&self, id: u32) -> &str {
        self.transistors
            .get(id as usize)
            .map_or("<invalid transistor>", |transistor| {
                transistor.name.as_str()
            })
    }

    /// Find the net bound to an output port.
    #[must_use]
    pub fn output_net(&self, port: &str) -> Option<u32> {
        self.outputs
            .iter()
            .find(|output| output.name == port)
            .map(|output| output.net)
    }
}

/// Assemble a transistor netlist from a synthesised gate network.
pub struct NetlistBuilder<'a> {
    evaluated: &'a Evaluated,
    nets: Vec<Net>,
    transistors: Vec<Transistor>,
    primitives: Vec<Primitive>,
    vdd: u32,
    gnd: u32,
    input_nets: Vec<u32>,
    state_nets: Vec<u32>,
    clock_net: Option<u32>,
    clock_bar_net: Option<u32>,
    /// Net of every network signal: the kept primary variables first, then the
    /// gate outputs in gate order.
    signal_nets: Vec<u32>,
    state_d_nets: Vec<(usize, u32)>,
    outputs: Vec<BoundOutput>,
    internal_counter: u32,
    cmos_counter: u32,
    tg_counter: u32,
    ff_counter: u32,
    latch_counter: u32,
}

impl<'a> NetlistBuilder<'a> {
    /// Build the netlist.
    pub fn build(evaluated: &'a Evaluated, network: &'a Network) -> Result<Netlist> {
        let design = &evaluated.design;
        let mut builder = Self {
            evaluated,
            nets: Vec::new(),
            transistors: Vec::new(),
            primitives: Vec::new(),
            vdd: 0,
            gnd: 0,
            input_nets: Vec::new(),
            state_nets: Vec::new(),
            clock_net: None,
            clock_bar_net: None,
            signal_nets: Vec::new(),
            state_d_nets: Vec::new(),
            outputs: Vec::new(),
            internal_counter: 0,
            cmos_counter: 0,
            tg_counter: 0,
            ff_counter: 0,
            latch_counter: 0,
        };
        builder.vdd = builder.push_net("VDD", NetRole::Vdd);
        builder.gnd = builder.push_net("GND", NetRole::Gnd);
        for name in &design.inputs {
            let net = builder.push_net(name, NetRole::Input);
            builder.input_nets.push(net);
        }
        if let Some(clock) = &design.clock {
            builder.clock_net = Some(builder.push_net(clock, NetRole::Clock));
        }
        for state in &design.states {
            let net = builder.push_net(&state.name, NetRole::State);
            builder.state_nets.push(net);
        }

        let n_inputs = design.inputs.len();

        // Map network primary signals onto input/state nets.
        for &original_index in &network.primary_indices {
            let net = if original_index < n_inputs {
                *builder
                    .input_nets
                    .get(original_index)
                    .ok_or_else(|| Error::internal("primary signal out of range"))?
            } else {
                let state_index = original_index - n_inputs;
                *builder
                    .state_nets
                    .get(state_index)
                    .ok_or_else(|| Error::internal("primary state out of range"))?
            };
            builder.signal_nets.push(net);
        }

        // Allocate a net for every gate output.
        for _ in 0..network.gates.len() {
            let net = builder.new_internal_net();
            builder.signal_nets.push(net);
        }

        // Bind combinational outputs to nets and remember next-state D nets.
        for (target_index, target) in evaluated.targets.iter().enumerate() {
            let net_signal = network
                .outputs
                .get(target_index)
                .copied()
                .ok_or_else(|| Error::internal("network output missing"))?;
            let net = match net_signal {
                NetSignal::Constant(value) => {
                    if value {
                        builder.vdd
                    } else {
                        builder.gnd
                    }
                }
                NetSignal::Signal(signal) => *builder
                    .signal_nets
                    .get(signal as usize)
                    .ok_or_else(|| Error::internal("output signal out of range"))?,
            };
            match target.kind {
                TargetKind::CombinationalOutput(_) => {
                    builder.bind_output(&target.net_name, net);
                }
                TargetKind::NextState(state_index) => {
                    builder.state_d_nets.push((state_index, net));
                    let state_name = design
                        .states
                        .get(state_index)
                        .map(|state| state.name.clone())
                        .unwrap_or_else(|| target.net_name.clone());
                    let state_net = builder
                        .state_nets
                        .get(state_index)
                        .copied()
                        .unwrap_or(builder.gnd);
                    builder.bind_output(&state_name, state_net);
                }
            }
        }

        // Emit the combinational gates in dependency order.
        let primary_count = network.primary_indices.len();
        for (gate_index, gate) in network.gates.iter().enumerate() {
            let output_net = builder.signal_nets[primary_count + gate_index];
            builder.emit_gate(gate, output_net)?;
        }

        // Clock inverter and storage elements.
        builder.emit_storage()?;

        Ok(Netlist {
            nets: builder.nets,
            transistors: builder.transistors,
            primitives: builder.primitives,
            vdd: builder.vdd,
            gnd: builder.gnd,
            outputs: builder.outputs,
        })
    }

    fn push_net(&mut self, name: &str, role: NetRole) -> u32 {
        let id = u32::try_from(self.nets.len()).unwrap_or(u32::MAX);
        self.nets.push(Net {
            name: String::from(name),
            role,
            aliases: Vec::new(),
        });
        id
    }

    fn new_internal_net(&mut self) -> u32 {
        let name = format!("n{}", self.internal_counter);
        self.internal_counter += 1;
        self.push_net(&name, NetRole::Internal)
    }

    fn name_internal_net(&mut self, net: u32, name: &str) {
        if let Some(entry) = self.nets.get_mut(net as usize) {
            if entry.role == NetRole::Internal {
                entry.name = String::from(name);
            }
        }
    }

    fn bind_output(&mut self, port: &str, net: u32) {
        self.outputs.push(BoundOutput {
            name: String::from(port),
            net,
        });
        if let Some(entry) = self.nets.get_mut(net as usize) {
            if entry.role == NetRole::Internal {
                entry.name = String::from(port);
                entry.role = NetRole::Output;
            } else if entry.name != port {
                entry.aliases.push(String::from(port));
            }
        }
    }

    fn push_transistor(
        &mut self,
        kind: TransistorKind,
        gate: u32,
        source: u32,
        drain: u32,
        weak: bool,
    ) -> u32 {
        let id = u32::try_from(self.transistors.len()).unwrap_or(u32::MAX);
        let bulk = match kind {
            TransistorKind::Pmos => self.vdd,
            TransistorKind::Nmos => self.gnd,
        };
        self.transistors.push(Transistor {
            name: format!("M{id}"),
            kind,
            gate,
            source,
            drain,
            bulk,
            weak,
        });
        id
    }

    fn next_cmos_id(&mut self) -> String {
        let id = format!("G{}", self.cmos_counter);
        self.cmos_counter += 1;
        id
    }

    fn next_tg_id(&mut self) -> String {
        let id = format!("T{}", self.tg_counter);
        self.tg_counter += 1;
        id
    }

    fn next_ff_id(&mut self) -> String {
        let id = format!("FF{}", self.ff_counter);
        self.ff_counter += 1;
        id
    }

    fn next_latch_id(&mut self) -> String {
        let id = format!("L{}", self.latch_counter);
        self.latch_counter += 1;
        id
    }

    /// Emit a transistor tree, wiring `from` to `to` and returning the
    /// corresponding tree of transistor ids.
    fn emit_transistor_tree(
        &mut self,
        tree: &SpTree<u32>,
        from: u32,
        to: u32,
        kind: TransistorKind,
        weak: bool,
    ) -> SpTree<u32> {
        match tree {
            SpTree::Leaf(gate_net) => {
                let id = self.push_transistor(kind, *gate_net, from, to, weak);
                SpTree::Leaf(id)
            }
            SpTree::Series(children) => {
                let mut ids = Vec::with_capacity(children.len());
                let mut current = from;
                for (index, child) in children.iter().enumerate() {
                    let is_last = index + 1 == children.len();
                    let next = if is_last { to } else { self.new_internal_net() };
                    ids.push(self.emit_transistor_tree(child, current, next, kind, weak));
                    current = next;
                }
                SpTree::Series(ids)
            }
            SpTree::Parallel(children) => SpTree::Parallel(
                children
                    .iter()
                    .map(|child| self.emit_transistor_tree(child, from, to, kind, weak))
                    .collect(),
            ),
        }
    }

    /// Emit a complementary CMOS gate from a pull-down tree over signal ids.
    fn emit_cmos(
        &mut self,
        pdn_over_signals: &SpTree<u32>,
        output_net: u32,
        strength: Strength,
    ) -> Result<()> {
        let leaves: Vec<u32> = pdn_over_signals.leaves();
        let mut inputs = Vec::new();
        for signal in leaves {
            let net = *self
                .signal_nets
                .get(signal as usize)
                .ok_or_else(|| Error::internal("gate input signal out of range"))?;
            if !inputs.contains(&net) {
                inputs.push(net);
            }
        }
        // Map the network signal ids to the actual nets that carry them.
        let pdn_controls: SpTree<u32> = pdn_over_signals.map(&|signal: &u32| {
            self.signal_nets
                .get(*signal as usize)
                .copied()
                .unwrap_or(self.gnd)
        });
        let pun_controls = pdn_controls.dual();
        let pdn = self.emit_transistor_tree(
            &pdn_controls,
            output_net,
            self.gnd,
            TransistorKind::Nmos,
            strength == Strength::Weak,
        );
        let pun = self.emit_transistor_tree(
            &pun_controls,
            self.vdd,
            output_net,
            TransistorKind::Pmos,
            strength == Strength::Weak,
        );
        let id = self.next_cmos_id();
        self.primitives.push(Primitive::Cmos {
            id,
            output: output_net,
            inputs,
            pun,
            pdn,
            strength,
        });
        Ok(())
    }

    fn emit_gate(&mut self, gate: &Gate, output_net: u32) -> Result<()> {
        self.emit_cmos(&gate.pdn, output_net, Strength::Strong)
    }

    /// Emit an inverter with the given driver strength.
    fn emit_inverter(&mut self, input_net: u32, output_net: u32, strength: Strength) -> String {
        let weak = strength == Strength::Weak;
        let pdn = self.push_transistor(TransistorKind::Nmos, input_net, output_net, self.gnd, weak);
        let pun = self.push_transistor(TransistorKind::Pmos, input_net, self.vdd, output_net, weak);
        let id = self.next_cmos_id();
        self.primitives.push(Primitive::Cmos {
            id: id.clone(),
            output: output_net,
            inputs: vec![input_net],
            pun: SpTree::Leaf(pun),
            pdn: SpTree::Leaf(pdn),
            strength,
        });
        id
    }

    /// Emit a transmission gate. `a` and `b` are the two sides of the switch.
    fn emit_tg(&mut self, a: u32, b: u32, enable: u32, sense: TgSense, clock_bar: u32) -> String {
        let (nmos_gate, pmos_gate) = match sense {
            TgSense::High => (enable, clock_bar),
            TgSense::Low => (clock_bar, enable),
        };
        let nmos = self.push_transistor(TransistorKind::Nmos, nmos_gate, a, b, false);
        let pmos = self.push_transistor(TransistorKind::Pmos, pmos_gate, a, b, false);
        let id = self.next_tg_id();
        self.primitives.push(Primitive::Tg {
            id: id.clone(),
            a,
            b,
            enable,
            sense,
            nmos,
            pmos,
        });
        id
    }

    fn emit_storage(&mut self) -> Result<()> {
        let design = &self.evaluated.design;
        if design.states.is_empty() {
            return Ok(());
        }
        let clock = self
            .clock_net
            .ok_or_else(|| Error::internal("sequential design has no clock net"))?;
        let clock_bar = self.new_internal_net();
        self.name_internal_net(clock_bar, "CLKn");
        if let Some(entry) = self.nets.get_mut(clock_bar as usize) {
            entry.role = NetRole::ClockBar;
        }
        self.clock_bar_net = Some(clock_bar);
        let _clock_inverter = self.emit_inverter(clock, clock_bar, Strength::Strong);

        for (state_index, state) in design.states.iter().enumerate() {
            let d_net = self
                .state_d_nets
                .iter()
                .find(|(index, _)| *index == state_index)
                .map(|(_, net)| *net)
                .ok_or_else(|| Error::internal("missing next-state net"))?;
            let q_net = *self
                .state_nets
                .get(state_index)
                .ok_or_else(|| Error::internal("missing state net"))?;
            let edge = state.edge;
            if edge.is_edge_triggered() {
                let m = self.new_internal_net();
                self.name_internal_net(m, &format!("m_{}", state.name));
                let qm = self.new_internal_net();
                self.name_internal_net(qm, &format!("qm_{}", state.name));
                let s = self.new_internal_net();
                self.name_internal_net(s, &format!("s_{}", state.name));
                let master_sense = if edge == crate::ast::Edge::Rising {
                    TgSense::Low
                } else {
                    TgSense::High
                };
                let slave_sense = if edge == crate::ast::Edge::Rising {
                    TgSense::High
                } else {
                    TgSense::Low
                };
                let tg_master = self.emit_tg(d_net, m, clock, master_sense, clock_bar);
                let inv_master = self.emit_inverter(m, qm, Strength::Strong);
                let inv_master_feedback = self.emit_inverter(qm, m, Strength::Weak);
                let tg_slave = self.emit_tg(qm, s, clock, slave_sense, clock_bar);
                let inv_slave = self.emit_inverter(s, q_net, Strength::Strong);
                let inv_slave_feedback = self.emit_inverter(q_net, s, Strength::Weak);
                let id = self.next_ff_id();
                self.primitives.push(Primitive::Dff {
                    id,
                    edge: if edge == crate::ast::Edge::Rising {
                        DffEdge::Rising
                    } else {
                        DffEdge::Falling
                    },
                    d: d_net,
                    q: q_net,
                    clock,
                    children: vec![
                        tg_master,
                        inv_master,
                        inv_master_feedback,
                        tg_slave,
                        inv_slave,
                        inv_slave_feedback,
                    ],
                });
            } else {
                let m = self.new_internal_net();
                self.name_internal_net(m, &format!("m_{}", state.name));
                let sense = if edge == crate::ast::Edge::High {
                    TgSense::High
                } else {
                    TgSense::Low
                };
                let tg = self.emit_tg(d_net, m, clock, sense, clock_bar);
                let inverter = self.emit_inverter(m, q_net, Strength::Strong);
                let feedback = self.emit_inverter(q_net, m, Strength::Weak);
                let id = self.next_latch_id();
                self.primitives.push(Primitive::Latch {
                    id,
                    phase: if edge == crate::ast::Edge::High {
                        LatchPhase::High
                    } else {
                        LatchPhase::Low
                    },
                    d: d_net,
                    q: q_net,
                    enable: clock,
                    children: vec![tg, inverter, feedback],
                });
            }
        }
        Ok(())
    }
}
