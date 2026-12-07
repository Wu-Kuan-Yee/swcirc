//! Top-level synthesis pipeline: parse, synthesise, build the netlist and
//! verify it.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::design::{self, Evaluated, Target, TargetKind};
use crate::error::{Error, Result};
use crate::netlist::{self, Netlist};
use crate::synth::{self, Effort, Network};
use crate::verify::{self, Verification, VerificationStatus};

/// Options controlling a synthesis run.
#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// Search effort preset.
    pub effort: Effort,
    /// Maximum number of stacked devices in one complex gate.
    pub max_leaves: u8,
    /// Upper limit on the transistor count of the combinational logic.
    pub max_cost: u32,
    /// Run the switch-level verifier before returning the result.
    pub verify: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            effort: Effort::Balanced,
            max_leaves: 4,
            max_cost: 200,
            verify: true,
        }
    }
}

impl Options {
    /// Fast preset for interactive use.
    #[must_use]
    pub fn fast() -> Self {
        Self {
            effort: Effort::Fast,
            ..Self::default()
        }
    }

    /// Exhaustive preset for the smallest transistor count.
    #[must_use]
    pub fn exhaustive() -> Self {
        Self {
            effort: Effort::Exhaustive,
            ..Self::default()
        }
    }
}

/// A verified circuit ready for reporting.
#[derive(Debug, Clone)]
pub struct Circuit {
    /// Evaluated design (interface and truth tables).
    pub evaluated: Evaluated,
    /// Synthesised combinational network.
    pub network: Network,
    /// Transistor-level netlist.
    pub netlist: Netlist,
    /// Result of the switch-level verification.
    pub verification: Verification,
    /// Effort preset used for this run.
    pub effort: Effort,
}

/// Parse, synthesise, build and verify a design.
pub fn synthesize_design(source: &str, options: &Options) -> Result<Circuit> {
    let evaluated = design::compile(source)?;
    let targets = synthesis_targets(&evaluated);
    let tables: Vec<crate::truth::TruthTable> =
        targets.iter().map(|target| target.table.clone()).collect();
    let care: Vec<crate::truth::TruthTable> =
        targets.iter().map(|target| target.care.clone()).collect();
    let network = synth::synthesize(
        &tables,
        &care,
        synth::Options {
            effort: options.effort,
            max_leaves: options.max_leaves,
            max_cost: options.max_cost,
            max_states: None,
            max_gates: None,
        },
    )?;
    let netlist = netlist::NetlistBuilder::build(&evaluated, &network)?;
    let verification = if options.verify {
        verify::verify(&evaluated, &netlist)
    } else {
        Verification::skipped()
    };
    if verification.status == VerificationStatus::Failed {
        return Err(Error::internal(alloc::format!(
            "generated netlist failed switch-level verification: {}",
            verification.detail.as_deref().unwrap_or("no detail")
        )));
    }
    Ok(Circuit {
        evaluated,
        network,
        netlist,
        verification,
        effort: options.effort,
    })
}

/// Turn the evaluated output functions into synthesis targets.
///
/// Level-sensitive latches store the inverse of their data input internally
/// (a transmission-gate latch has an inverter in its loop), so their
/// next-state function is complemented here; edge-triggered flip-flops take
/// the function as is.
fn synthesis_targets(evaluated: &Evaluated) -> Vec<Target> {
    evaluated
        .targets
        .iter()
        .map(|target| {
            let table = match target.kind {
                TargetKind::NextState(state_index) => {
                    let state = &evaluated.design.states[state_index];
                    if state.edge.is_level_sensitive() {
                        target.table.not()
                    } else {
                        target.table.clone()
                    }
                }
                TargetKind::CombinationalOutput(_) => target.table.clone(),
            };
            Target {
                name: target.name.clone(),
                table,
                care: target.care.clone(),
                kind: target.kind,
                net_name: target.net_name.clone(),
            }
        })
        .collect()
}

/// Convenience wrapper returning the JSON report for a design source.
///
/// `elapsed_ms` is supplied by the caller because the core crate does not
/// depend on a clock.
pub fn synthesize_to_json(source: &str, options: &Options, elapsed_ms: f64) -> Result<String> {
    let circuit = synthesize_design(source, options)?;
    Ok(crate::report::build(&circuit, elapsed_ms).json)
}

/// Convenience wrapper returning the human-readable netlist.
pub fn synthesize_to_text(source: &str, options: &Options) -> Result<String> {
    let circuit = synthesize_design(source, options)?;
    Ok(crate::report::build(&circuit, 0.0).text)
}

/// Error JSON for a failed run, matching the documented error schema.
#[must_use]
pub fn error_json(error: &Error) -> String {
    use crate::json::Json;
    let fields = vec![
        ("ok", Json::Bool(false)),
        ("tool", Json::string("swcirc")),
        ("version", Json::string(crate::VERSION)),
        ("error", {
            let mut error_fields = vec![
                ("kind", Json::string(error.kind.as_str())),
                ("message", Json::string(error.message.clone())),
            ];
            if let Some(line) = error.line {
                error_fields.push(("line", Json::Int(i64::from(line))));
            }
            if let Some(column) = error.column {
                error_fields.push(("column", Json::Int(i64::from(column))));
            }
            if let Some(snippet) = &error.snippet {
                error_fields.push(("snippet", Json::string(snippet.clone())));
            }
            Json::object(error_fields)
        }),
    ];
    Json::Object(
        fields
            .into_iter()
            .map(|(key, value)| (String::from(key), value))
            .collect(),
    )
    .to_string_pretty()
}

/// Parse the effort preset from its command line name.
#[must_use]
pub fn parse_effort(name: &str) -> Option<Effort> {
    match name {
        "fast" => Some(Effort::Fast),
        "balanced" => Some(Effort::Balanced),
        "exhaustive" => Some(Effort::Exhaustive),
        _ => None,
    }
}
