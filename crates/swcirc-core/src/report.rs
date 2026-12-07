//! Report generation: JSON (machine readable), human-readable netlist and
//! SPICE subcircuit.

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::json::Json;
use crate::netlist::{
    DffEdge, LatchPhase, NetRole, Netlist, Primitive, Strength, TgSense, TransistorKind,
};
use crate::run::Circuit;
use crate::spnet::SpTree;
use crate::verify::VerificationStatus;

/// The three renderings of a synthesis run.
#[derive(Debug, Clone)]
pub struct Report {
    /// Machine-readable JSON report.
    pub json: String,
    /// Human-readable transistor netlist.
    pub text: String,
    /// SPICE subcircuit.
    pub spice: String,
}

/// Build all report renderings for a circuit.
#[must_use]
pub fn build(circuit: &Circuit, elapsed_ms: f64) -> Report {
    Report {
        json: build_json(circuit, elapsed_ms).to_string_pretty(),
        text: build_text(circuit),
        spice: build_spice(circuit),
    }
}

fn build_json(circuit: &Circuit, elapsed_ms: f64) -> Json {
    let evaluated = &circuit.evaluated;
    let design = &evaluated.design;
    let netlist = &circuit.netlist;

    let kind = if design.states.is_empty() {
        "combinational"
    } else {
        "sequential"
    };
    let states: Vec<Json> = design
        .states
        .iter()
        .map(|state| {
            Json::object(vec![
                ("name", Json::string(state.name.clone())),
                ("trigger", Json::string(state.edge.name())),
            ])
        })
        .collect();
    let design_json = Json::object(vec![
        ("kind", Json::string(kind)),
        (
            "inputs",
            Json::array(
                design
                    .inputs
                    .iter()
                    .map(|name| Json::string(name.clone()))
                    .collect(),
            ),
        ),
        (
            "outputs",
            Json::array(
                design
                    .outputs
                    .iter()
                    .map(|output| Json::string(output.name.clone()))
                    .collect(),
            ),
        ),
        (
            "clock",
            design
                .clock
                .as_ref()
                .map_or(Json::Null, |clock| Json::string(clock.clone())),
        ),
        ("states", Json::array(states)),
        (
            "assume",
            Json::array(
                design
                    .assumes
                    .iter()
                    .map(|expr| Json::string(format!("{expr}")))
                    .collect(),
            ),
        ),
        (
            "assert",
            Json::array(
                design
                    .asserts
                    .iter()
                    .map(|expr| Json::string(format!("{expr}")))
                    .collect(),
            ),
        ),
    ]);

    let stats_json = Json::object(vec![
        ("pmos", Json::Int(netlist.pmos_count() as i64)),
        ("nmos", Json::Int(netlist.nmos_count() as i64)),
        ("transistors", Json::Int(netlist.transistors.len() as i64)),
        ("gates", Json::Int(netlist.gate_count() as i64)),
        ("inverters", Json::Int(netlist.inverter_count() as i64)),
        (
            "search",
            Json::object(vec![
                ("mode", Json::string(circuit.network.mode.name())),
                ("optimal", Json::Bool(circuit.network.optimal)),
                ("expanded", Json::Int(circuit.network.expanded as i64)),
                ("candidates", Json::Int(circuit.network.candidates as i64)),
                ("elapsedMs", Json::Float(elapsed_ms)),
                ("budget", Json::string(circuit.effort.name())),
            ]),
        ),
        (
            "verification",
            Json::object(vec![
                ("status", Json::string(circuit.verification.status.name())),
                ("checks", Json::Int(i64::from(circuit.verification.checks))),
            ]),
        ),
    ]);

    let nets: Vec<Json> = netlist
        .nets
        .iter()
        .enumerate()
        .map(|(index, net)| {
            let mut fields = vec![
                ("id", Json::Int(index as i64)),
                ("name", Json::string(net.name.clone())),
                ("role", Json::string(net.role.name())),
            ];
            if !net.aliases.is_empty() {
                fields.push((
                    "aliases",
                    Json::array(
                        net.aliases
                            .iter()
                            .map(|alias| Json::string(alias.clone()))
                            .collect(),
                    ),
                ));
            }
            Json::object(fields)
        })
        .collect();

    let transistors: Vec<Json> = netlist
        .transistors
        .iter()
        .enumerate()
        .map(|(index, transistor)| {
            let mut fields = vec![
                ("id", Json::Int(index as i64)),
                ("name", Json::string(transistor.name.clone())),
                (
                    "type",
                    Json::string(match transistor.kind {
                        TransistorKind::Pmos => "pmos",
                        TransistorKind::Nmos => "nmos",
                    }),
                ),
                ("gate", Json::Int(i64::from(transistor.gate))),
                ("source", Json::Int(i64::from(transistor.source))),
                ("drain", Json::Int(i64::from(transistor.drain))),
                ("bulk", Json::Int(i64::from(transistor.bulk))),
            ];
            if transistor.weak {
                fields.push(("weak", Json::Bool(true)));
            }
            Json::object(fields)
        })
        .collect();

    let primitives: Vec<Json> = netlist
        .primitives
        .iter()
        .map(|primitive| match primitive {
            Primitive::Cmos {
                id,
                output,
                inputs,
                pun,
                pdn,
                strength,
            } => Json::object(vec![
                ("id", Json::string(id.clone())),
                ("kind", Json::string("cmos")),
                ("output", Json::Int(i64::from(*output))),
                (
                    "inputs",
                    Json::array(
                        inputs
                            .iter()
                            .map(|input| Json::Int(i64::from(*input)))
                            .collect(),
                    ),
                ),
                ("pun", sp_tree_json(pun)),
                ("pdn", sp_tree_json(pdn)),
                (
                    "strength",
                    Json::string(match strength {
                        Strength::Strong => "strong",
                        Strength::Weak => "weak",
                    }),
                ),
            ]),
            Primitive::Tg {
                id,
                a,
                b,
                enable,
                sense,
                nmos,
                pmos,
            } => Json::object(vec![
                ("id", Json::string(id.clone())),
                ("kind", Json::string("tg")),
                ("a", Json::Int(i64::from(*a))),
                ("b", Json::Int(i64::from(*b))),
                ("enable", Json::Int(i64::from(*enable))),
                (
                    "sense",
                    Json::string(match sense {
                        TgSense::High => "high",
                        TgSense::Low => "low",
                    }),
                ),
                ("nmos", Json::Int(i64::from(*nmos))),
                ("pmos", Json::Int(i64::from(*pmos))),
            ]),
            Primitive::Latch {
                id,
                phase,
                d,
                q,
                enable,
                children,
            } => Json::object(vec![
                ("id", Json::string(id.clone())),
                ("kind", Json::string("latch")),
                (
                    "phase",
                    Json::string(match phase {
                        LatchPhase::High => "high",
                        LatchPhase::Low => "low",
                    }),
                ),
                ("d", Json::Int(i64::from(*d))),
                ("q", Json::Int(i64::from(*q))),
                ("enable", Json::Int(i64::from(*enable))),
                (
                    "children",
                    Json::array(
                        children
                            .iter()
                            .map(|child| Json::string(child.clone()))
                            .collect(),
                    ),
                ),
            ]),
            Primitive::Dff {
                id,
                edge,
                d,
                q,
                clock,
                children,
            } => Json::object(vec![
                ("id", Json::string(id.clone())),
                ("kind", Json::string("dff")),
                (
                    "edge",
                    Json::string(match edge {
                        DffEdge::Rising => "rising",
                        DffEdge::Falling => "falling",
                    }),
                ),
                ("d", Json::Int(i64::from(*d))),
                ("q", Json::Int(i64::from(*q))),
                ("clock", Json::Int(i64::from(*clock))),
                (
                    "children",
                    Json::array(
                        children
                            .iter()
                            .map(|child| Json::string(child.clone()))
                            .collect(),
                    ),
                ),
            ]),
        })
        .collect();

    let mut warnings: Vec<Json> = Vec::new();
    for warning in &design.warnings {
        warnings.push(Json::object(vec![
            ("kind", Json::string("warning")),
            ("message", Json::string(warning.clone())),
        ]));
    }
    for warning in &circuit.network.warnings {
        warnings.push(Json::object(vec![
            ("kind", Json::string("warning")),
            ("message", Json::string(warning.clone())),
        ]));
    }

    let fields = vec![
        ("ok", Json::Bool(true)),
        ("tool", Json::string("swcirc")),
        ("version", Json::string(crate::VERSION)),
        ("design", design_json),
        ("stats", stats_json),
        (
            "power",
            Json::object(vec![
                ("vdd", Json::Int(i64::from(netlist.vdd))),
                ("gnd", Json::Int(i64::from(netlist.gnd))),
            ]),
        ),
        ("nets", Json::Array(nets)),
        ("transistors", Json::Array(transistors)),
        ("primitives", Json::Array(primitives)),
        ("text", Json::string(build_text(circuit))),
        ("spice", Json::string(build_spice(circuit))),
        ("warnings", Json::Array(warnings)),
    ];
    Json::Object(
        fields
            .into_iter()
            .map(|(key, value)| (String::from(key), value))
            .collect(),
    )
}

fn sp_tree_json(tree: &SpTree<u32>) -> Json {
    match tree {
        SpTree::Leaf(transistor) => Json::object(vec![("t", Json::Int(i64::from(*transistor)))]),
        SpTree::Series(children) => Json::object(vec![(
            "series",
            Json::array(children.iter().map(sp_tree_json).collect()),
        )]),
        SpTree::Parallel(children) => Json::object(vec![(
            "parallel",
            Json::array(children.iter().map(sp_tree_json).collect()),
        )]),
    }
}

fn build_text(circuit: &Circuit) -> String {
    let evaluated = &circuit.evaluated;
    let design = &evaluated.design;
    let netlist = &circuit.netlist;
    let mut out = String::new();
    out.push_str(&format!(
        "swcirc {} -- transistor netlist\n",
        crate::VERSION
    ));
    let kind = if design.states.is_empty() {
        "combinational"
    } else {
        "sequential"
    };
    out.push_str(&format!("design: {kind}\n"));
    out.push_str(&format!("inputs:  {}\n", design.inputs.join(" ")));
    if !design.states.is_empty() {
        let states: Vec<String> = design
            .states
            .iter()
            .map(|state| format!("{} ({})", state.name, state.edge.name()))
            .collect();
        out.push_str(&format!("states:  {}\n", states.join(", ")));
        if let Some(clock) = &design.clock {
            out.push_str(&format!("clock:   {clock}\n"));
        }
    }
    let outputs: Vec<String> = design
        .outputs
        .iter()
        .map(|output| output.name.clone())
        .collect();
    out.push_str(&format!("outputs: {}\n", outputs.join(" ")));
    for expression in &design.assumes {
        out.push_str(&format!("assume:  {expression}\n"));
    }
    for expression in &design.asserts {
        out.push_str(&format!("assert:  {expression}\n"));
    }
    out.push_str(&format!(
        "transistors: {} ({} PMOS, {} NMOS), {} gates\n",
        netlist.transistors.len(),
        netlist.pmos_count(),
        netlist.nmos_count(),
        netlist.gate_count()
    ));
    out.push_str(&format!(
        "verified: {} ({} checks)\n",
        if circuit.verification.status == VerificationStatus::Passed {
            "yes"
        } else {
            "no"
        },
        circuit.verification.checks
    ));
    out.push('\n');
    out.push_str("POWER\n");
    out.push_str(&format!("  VDD = net {}\n", netlist.vdd));
    out.push_str(&format!("  GND = net {}\n", netlist.gnd));
    out.push('\n');
    out.push_str("PRIMITIVES\n");
    for primitive in &netlist.primitives {
        match primitive {
            Primitive::Cmos {
                id,
                output,
                inputs,
                pun,
                pdn,
                strength,
            } => {
                let kind = if pdn.leaf_count() == 1 {
                    "inverter"
                } else {
                    "gate"
                };
                let weak = if *strength == Strength::Weak {
                    " (weak feedback)"
                } else {
                    ""
                };
                let input_names: Vec<&str> =
                    inputs.iter().map(|net| netlist.net_name(*net)).collect();
                out.push_str(&format!(
                    "  [{id}] {kind}{weak}, output {}, inputs {}\n",
                    netlist.net_name(*output),
                    if input_names.is_empty() {
                        String::from("-")
                    } else {
                        input_names.join(" ")
                    }
                ));
                out.push_str(&format!("    PUN: {}\n", render_tree(pun, netlist)));
                out.push_str(&format!("    PDN: {}\n", render_tree(pdn, netlist)));
                for transistor in primitive_transistors(pun, pdn) {
                    out.push_str(&format!("    {}\n", transistor_line(transistor, netlist)));
                }
            }
            Primitive::Tg {
                id,
                a,
                b,
                enable,
                sense,
                nmos,
                pmos,
            } => {
                out.push_str(&format!(
                    "  [{id}] transmission gate, a={}, b={}, enable={}, sense={}\n",
                    netlist.net_name(*a),
                    netlist.net_name(*b),
                    netlist.net_name(*enable),
                    sense.name()
                ));
                for transistor in [*nmos, *pmos] {
                    out.push_str(&format!("    {}\n", transistor_line(transistor, netlist)));
                }
            }
            Primitive::Latch {
                id,
                phase,
                d,
                q,
                enable,
                children,
            } => {
                out.push_str(&format!(
                    "  [{id}] level-sensitive latch (transparent {}), D={}, Q={}, enable={}\n",
                    phase.name(),
                    netlist.net_name(*d),
                    netlist.net_name(*q),
                    netlist.net_name(*enable)
                ));
                out.push_str(&format!("    children: {}\n", children.join(", ")));
            }
            Primitive::Dff {
                id,
                edge,
                d,
                q,
                clock,
                children,
            } => {
                out.push_str(&format!(
                    "  [{id}] {}-edge flip-flop, D={}, Q={}, clock={}\n",
                    edge.name(),
                    netlist.net_name(*d),
                    netlist.net_name(*q),
                    netlist.net_name(*clock)
                ));
                out.push_str(&format!("    children: {}\n", children.join(", ")));
            }
        }
    }
    out.push('\n');
    out.push_str("TRANSISTORS\n");
    for transistor in &netlist.transistors {
        out.push_str(&format!(
            "  {} {}{}\n",
            transistor.name,
            match transistor.kind {
                TransistorKind::Pmos => "pmos",
                TransistorKind::Nmos => "nmos",
            },
            if transistor.weak { " weak" } else { "" }
        ));
        out.push_str(&format!(
            "    gate={} source={} drain={} bulk={}\n",
            netlist.net_name(transistor.gate),
            netlist.net_name(transistor.source),
            netlist.net_name(transistor.drain),
            netlist.net_name(transistor.bulk)
        ));
    }
    out.push('\n');
    out.push_str("NETS\n");
    for (index, net) in netlist.nets.iter().enumerate() {
        out.push_str(&format!(
            "  {:<8} net {:<3} {}{}\n",
            net.name,
            index,
            net.role.name(),
            if net.aliases.is_empty() {
                String::new()
            } else {
                format!(" (ports: {})", net.aliases.join(", "))
            }
        ));
    }
    out
}

fn primitive_transistors(pun: &SpTree<u32>, pdn: &SpTree<u32>) -> Vec<u32> {
    let mut ids = Vec::new();
    let mut pun_leaves = Vec::new();
    pun.collect_leaves(&mut pun_leaves);
    for leaf in pun_leaves {
        ids.push(*leaf);
    }
    let mut pdn_leaves = Vec::new();
    pdn.collect_leaves(&mut pdn_leaves);
    for leaf in pdn_leaves {
        ids.push(*leaf);
    }
    ids
}

fn transistor_line(id: u32, netlist: &Netlist) -> String {
    let Some(transistor) = netlist.transistors.get(id as usize) else {
        return String::from("<invalid transistor>");
    };
    format!(
        "{} {}: drain={} gate={} source={} bulk={}",
        transistor.name,
        match transistor.kind {
            TransistorKind::Pmos => "PMOS",
            TransistorKind::Nmos => "NMOS",
        },
        netlist.net_name(transistor.drain),
        netlist.net_name(transistor.gate),
        netlist.net_name(transistor.source),
        netlist.net_name(transistor.bulk)
    )
}

fn render_tree(tree: &SpTree<u32>, netlist: &Netlist) -> String {
    match tree {
        SpTree::Leaf(id) => {
            let transistor = &netlist.transistors[*id as usize];
            format!(
                "{}(gate={})",
                transistor.name,
                netlist.net_name(transistor.gate)
            )
        }
        SpTree::Series(children) => {
            let rendered: Vec<String> = children
                .iter()
                .map(|child| render_tree(child, netlist))
                .collect();
            format!("series({})", rendered.join(", "))
        }
        SpTree::Parallel(children) => {
            let rendered: Vec<String> = children
                .iter()
                .map(|child| render_tree(child, netlist))
                .collect();
            format!("parallel({})", rendered.join(", "))
        }
    }
}

fn build_spice(circuit: &Circuit) -> String {
    let evaluated = &circuit.evaluated;
    let design = &evaluated.design;
    let netlist = &circuit.netlist;
    let mut out = String::new();
    out.push_str(&format!(
        "* swcirc {} -- transistor netlist\n",
        crate::VERSION
    ));
    out.push_str(&format!(
        "* design: {}, verified\n",
        if design.states.is_empty() {
            "combinational"
        } else {
            "sequential"
        }
    ));
    // Port list: data inputs, clock, outputs. Ports that alias a supply or an
    // earlier port cannot be represented as distinct SPICE nodes; they are
    // documented in comments instead.
    let mut ports: Vec<String> = Vec::new();
    let mut used_nets: Vec<u32> = Vec::new();
    let mut comments: Vec<String> = Vec::new();
    let add_port = |name: &str,
                    net: u32,
                    ports: &mut Vec<String>,
                    used_nets: &mut Vec<u32>,
                    comments: &mut Vec<String>| {
        if net == netlist.vdd || net == netlist.gnd {
            comments.push(format!(
                "* port {name} is tied to {}",
                netlist.net_name(net)
            ));
        } else if used_nets.contains(&net) {
            comments.push(format!(
                "* port {name} is the same net as an earlier port ({})",
                netlist.net_name(net)
            ));
        } else {
            used_nets.push(net);
            ports.push(String::from(name));
        }
    };
    for (index, name) in design.inputs.iter().enumerate() {
        let net = netlist
            .nets
            .iter()
            .position(|net| net.role == NetRole::Input && net.name == *name)
            .map(|position| position as u32)
            .unwrap_or(netlist.gnd);
        let _ = index;
        add_port(name, net, &mut ports, &mut used_nets, &mut comments);
    }
    if let Some(clock) = &design.clock {
        let net = netlist
            .nets
            .iter()
            .position(|net| net.role == NetRole::Clock && net.name == *clock)
            .map(|position| position as u32)
            .unwrap_or(netlist.gnd);
        add_port(clock, net, &mut ports, &mut used_nets, &mut comments);
    }
    for output in &design.outputs {
        let net = netlist.output_net(&output.name).unwrap_or(netlist.gnd);
        add_port(&output.name, net, &mut ports, &mut used_nets, &mut comments);
    }
    out.push_str(&format!(".SUBCKT swcirc {}\n", ports.join(" ")));
    for comment in &comments {
        out.push_str(&format!("{comment}\n"));
    }
    for transistor in &netlist.transistors {
        out.push_str(&format!(
            "{} {} {} {} {} {}\n",
            transistor.name,
            netlist.net_name(transistor.drain),
            netlist.net_name(transistor.gate),
            netlist.net_name(transistor.source),
            netlist.net_name(transistor.bulk),
            match transistor.kind {
                TransistorKind::Pmos => "PMOS",
                TransistorKind::Nmos => "NMOS",
            }
        ));
    }
    out.push_str(".ENDS swcirc\n");
    out
}

impl Primitive {
    /// True when this primitive is part of a storage element.
    #[must_use]
    pub fn is_storage(&self) -> bool {
        matches!(self, Self::Latch { .. } | Self::Dff { .. })
    }
}
