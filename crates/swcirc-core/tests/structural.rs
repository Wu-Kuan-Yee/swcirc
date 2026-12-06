//! Structural (BDD/MUX) fallback: designs that are too large for the exact
//! search must still produce a verified transistor netlist, marked as a
//! heuristic result.

use swcirc_core::run::{synthesize_design, Circuit, Options};
use swcirc_core::synth::Mode;
use swcirc_core::verify::VerificationStatus;

fn run(source: &str) -> Circuit {
    let circuit = synthesize_design(source, &Options::default())
        .unwrap_or_else(|error| panic!("{source}: {error}"));
    assert_eq!(
        circuit.verification.status,
        VerificationStatus::Passed,
        "{source}: {:?}",
        circuit.verification.detail
    );
    assert_eq!(circuit.netlist.transistors.len() % 2, 0);
    circuit
}

#[test]
fn five_variable_and_uses_structural_fallback() {
    let circuit = run("port: A, B, C, D, E, Y;\nY = and(A, B, C, D, E);\n");
    assert_eq!(circuit.network.mode, Mode::Heuristic);
    assert!(!circuit.network.optimal);
    assert!(!circuit.network.warnings.is_empty());
    assert!(circuit.netlist.transistors.len() > 10);
}

#[test]
fn twenty_variable_and_is_supported() {
    let mut ports = String::new();
    for index in 1..=20 {
        ports.push_str(&format!("A{index}, "));
    }
    ports.push('Y');
    let mut expression = String::from("and(");
    for index in 1..=20 {
        expression.push_str(&format!("A{index}"));
        if index < 20 {
            expression.push_str(", ");
        }
    }
    expression.push(')');
    let circuit = run(&format!("port: {ports};\nY = {expression};\n"));
    assert_eq!(circuit.network.mode, Mode::Heuristic);
    assert!(circuit.verification.checks > 0);
}

#[test]
fn four_bit_ripple_adder() {
    let circuit = run(include_str!("../../../examples/adder4.swcirc"));
    assert_eq!(circuit.network.mode, Mode::Heuristic);
    assert!(!circuit.network.optimal);
    // A structural mapping is larger than the hand-optimised circuit but has
    // to stay in a sensible range.
    assert!(
        circuit.netlist.transistors.len() < 2_000,
        "{} transistors",
        circuit.netlist.transistors.len()
    );
    assert!(circuit.verification.checks >= 1000);
}

#[test]
fn four_bit_counter_sequential_fallback() {
    let circuit = run(include_str!("../../../examples/counter4.swcirc"));
    assert_eq!(circuit.network.mode, Mode::Heuristic);
    assert_eq!(circuit.evaluated.design.states.len(), 4);
    assert!(circuit.netlist.gate_count() > 10);
}

#[test]
fn exact_designs_keep_their_optimal_marking() {
    let circuit = run("port: X1, X2, Y;\nY = xor(X1, X2);\n");
    assert_eq!(circuit.network.mode, Mode::Exact);
    assert!(circuit.network.optimal);
    assert_eq!(circuit.netlist.transistors.len(), 10);
}
