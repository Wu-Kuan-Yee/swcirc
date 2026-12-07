//! End-to-end tests: every documented example must synthesise, verify and
//! produce the expected transistor count.

use swcirc_core::run::{synthesize_design, Options};
use swcirc_core::synth::Effort;
use swcirc_core::verify::VerificationStatus;

fn run(source: &str, options: Options) -> swcirc_core::run::Circuit {
    synthesize_design(source, &options).expect("design should synthesise")
}

fn assert_circuit(source: &str, expected_transistors: usize) -> swcirc_core::run::Circuit {
    let circuit = run(source, Options::default());
    assert_eq!(
        circuit.verification.status,
        VerificationStatus::Passed,
        "verification failed: {:?}",
        circuit.verification.detail
    );
    assert_eq!(
        circuit.netlist.transistors.len(),
        expected_transistors,
        "unexpected transistor count"
    );
    assert_eq!(
        circuit.netlist.transistors.len(),
        circuit.netlist.pmos_count() + circuit.netlist.nmos_count()
    );
    circuit
}

#[test]
fn inverter() {
    let circuit = assert_circuit("port: X, Y;\nY = not(X);\n", 2);
    assert!(circuit.network.optimal);
}

#[test]
fn nand_gate() {
    let circuit = assert_circuit("port: X1, X2, Y;\nY = not(and(X1, X2));\n", 4);
    assert!(circuit.network.optimal);
}

#[test]
fn xor_gate() {
    let circuit = assert_circuit("port: X1, X2, Y;\nY = xor(X1, X2);\n", 10);
    assert!(circuit.network.optimal);
}

#[test]
fn half_adder() {
    let circuit = assert_circuit(
        "port: X1, X2, S, C;\nS = xor(X1, X2);\nC = and(X1, X2);\n",
        14,
    );
    assert!(circuit.network.optimal);
}

#[test]
fn full_adder() {
    let circuit = assert_circuit(
        "port: X1, X2, CL, S, C;\nS = xor(xor(X1, X2), CL);\nC = xor(and(X1, X2), and(xor(X1, X2), CL));\n",
        28,
    );
    // The 28-transistor full adder is the smallest known complementary CMOS
    // implementation; proving that exhaustively is beyond the default budget.
    assert_eq!(circuit.network.gates.len(), 5);
}

#[test]
fn rising_edge_flip_flop() {
    let circuit = assert_circuit("port: CLK, T, Q;\nnext<rising>(Q) = xor(T, Q);\n", 24);
    assert_eq!(circuit.netlist.primitives.len(), 10);
}

#[test]
fn falling_edge_flip_flop() {
    let circuit = assert_circuit("port: CLK, T, Q;\nnext<falling>(Q) = xor(T, Q);\n", 24);
    assert!(circuit.network.optimal);
}

#[test]
fn high_level_latch() {
    let circuit = assert_circuit("port: CLK, D, Q;\nlatch<high>(Q) = D;\n", 10);
    assert!(circuit.network.optimal);
}

#[test]
fn low_level_latch() {
    let circuit = assert_circuit("port: CLK, D, Q;\nlatch<low>(Q) = D;\n", 10);
    assert!(circuit.network.optimal);
}

#[test]
fn two_bit_counter() {
    let circuit = assert_circuit(
        "port: CLK, EN, Q0, Q1;\nnext<rising>(Q0) = xor(and(EN, not(Q1)), Q0);\nnext<rising>(Q1) = xor(and(EN, Q0), Q1);\n",
        50,
    );
    // A shared clock inverter plus the inverters inside the two flip-flops and
    // the next-state logic.
    assert_eq!(circuit.netlist.inverter_count(), 9);
}

#[test]
fn sequential_with_combinational_output() {
    let circuit = assert_circuit(
        "port: CLK, D, Q, Z;\nZ = and(D, Q);\nnext<rising>(Q) = D;\n",
        20,
    );
    assert!(circuit.verification.checks > 0);
}

#[test]
fn mixed_edge_types() {
    let circuit = assert_circuit(
        "port: CLK, A, B;\nnext<rising>(A) = not(A);\nnext<falling>(B) = not(B);\n",
        30,
    );
    assert_eq!(circuit.netlist.gate_count(), 11);
}

#[test]
fn constants_and_buffers_are_free() {
    let circuit = run(
        "port: A, Y, Z, W;\nY = A;\nZ = 1;\nW = 0;\n",
        Options::default(),
    );
    assert_eq!(circuit.netlist.transistors.len(), 0);
    let source = swcirc_core::report::build(&circuit, 0.0).json;
    assert!(source.contains("\"transistors\": 0"));
}

#[test]
fn all_two_input_functions() {
    // Build every Boolean function of two inputs from its minterms and check
    // that it synthesises into a verified circuit.
    for mask in 0u32..16 {
        let mut terms = Vec::new();
        for row in 0..4u32 {
            if mask >> row & 1 == 1 {
                let a = if row & 1 == 1 { "X1" } else { "not(X1)" };
                let b = if row & 2 == 2 { "X2" } else { "not(X2)" };
                terms.push(format!("and({a}, {b})"));
            }
        }
        let expression = if terms.is_empty() {
            String::from("0")
        } else if terms.len() == 1 {
            terms.pop().unwrap()
        } else {
            format!("or({})", terms.join(", "))
        };
        let source = format!("port: X1, X2, Y;\nY = {expression};\n");
        let circuit = synthesize_design(&source, &Options::fast())
            .unwrap_or_else(|error| panic!("mask {mask}: {error}"));
        assert_eq!(
            circuit.verification.status,
            VerificationStatus::Passed,
            "mask {mask}"
        );
        assert_eq!(circuit.netlist.transistors.len() % 2, 0, "mask {mask}");
    }
}

#[test]
fn json_report_shape() {
    let circuit = run(
        "port: X1, X2, S, C;\nS = xor(X1, X2);\nC = and(X1, X2);\n",
        Options::default(),
    );
    let report = swcirc_core::report::build(&circuit, 1.0);
    for key in [
        "\"ok\": true",
        "\"kind\": \"combinational\"",
        "\"pmos\": 7",
        "\"nmos\": 7",
        "\"transistors\": 14",
        "\"verification\":",
        "\"status\": \"passed\"",
        "\"text\":",
        "\"spice\":",
    ] {
        assert!(report.json.contains(key), "missing {key} in JSON report");
    }
    assert!(report.text.contains("transistors: 14"));
    assert!(report.spice.contains(".SUBCKT swcirc X1 X2 S C"));
    assert!(report.spice.contains(".ENDS swcirc"));
}

#[test]
fn every_pmos_and_nmos_is_connected_to_its_rail() {
    let circuit = run(
        "port: X1, X2, CL, S, C;\nS = xor(xor(X1, X2), CL);\nC = xor(and(X1, X2), and(xor(X1, X2), CL));\n",
        Options::default(),
    );
    for transistor in &circuit.netlist.transistors {
        let expected_bulk = match transistor.kind {
            swcirc_core::netlist::TransistorKind::Pmos => circuit.netlist.vdd,
            swcirc_core::netlist::TransistorKind::Nmos => circuit.netlist.gnd,
        };
        assert_eq!(transistor.bulk, expected_bulk);
    }
}

#[test]
fn clock_may_be_renamed() {
    let circuit = run(
        "port: CK, T, Q;\nclock: CK;\nnext<rising>(Q) = xor(T, Q);\n",
        Options::default(),
    );
    assert_eq!(circuit.verification.status, VerificationStatus::Passed);
    assert!(circuit
        .netlist
        .nets
        .iter()
        .any(|net| net.name == "CK" && net.role == swcirc_core::netlist::NetRole::Clock));
}

#[test]
fn exhaustive_effort_is_available() {
    let circuit = synthesize_design(
        "port: X1, X2, Y;\nY = xor(X1, X2);\n",
        &Options {
            effort: Effort::Exhaustive,
            ..Options::default()
        },
    )
    .unwrap();
    assert_eq!(circuit.netlist.transistors.len(), 10);
    assert!(circuit.network.optimal);
}
