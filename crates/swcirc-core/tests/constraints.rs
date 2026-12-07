//! Tests for `assume:` / `assert:` constraints, care-set (don't-care) aware
//! synthesis, and the register/latch trigger syntax.

use swcirc_core::design::compile;
use swcirc_core::run::{synthesize_design, synthesize_to_json, synthesize_to_text, Options};
use swcirc_core::verify::VerificationStatus;

fn circuit(source: &str) -> swcirc_core::run::Circuit {
    synthesize_design(source, &Options::default())
        .unwrap_or_else(|error| panic!("{source}: {error}"))
}

fn assert_verified(source: &str) -> swcirc_core::run::Circuit {
    let circuit = circuit(source);
    assert_eq!(
        circuit.verification.status,
        VerificationStatus::Passed,
        "{source}: {:?}",
        circuit.verification.detail
    );
    circuit
}

fn assert_error(source: &str, needle: &str) {
    let error = synthesize_design(source, &Options::default()).unwrap_err();
    assert!(
        error.message.contains(needle),
        "expected error containing {needle:?}, got {:?}",
        error.message
    );
}

#[test]
fn constrained_sr_latch_is_verified_and_cheaper() {
    let constrained = assert_verified(
        "port: CLK, S, R, Q, QN;\n\
         assume: ~(S & R);\n\
         assume: Q ^ QN;\n\
         assert: Q ^ QN;\n\
         latch<high>(Q)  = S | (~R & Q);\n\
         latch<high>(QN) = R | (~S & QN);\n",
    );
    let unconstrained = assert_verified(
        "port: CLK, S, R, Q, QN;\n\
         latch<high>(Q)  = S | (~R & Q);\n\
         latch<high>(QN) = R | (~S & QN);\n",
    );
    assert!(
        constrained.netlist.transistors.len() < unconstrained.netlist.transistors.len(),
        "don't-cares should reduce the transistor count: {} vs {}",
        constrained.netlist.transistors.len(),
        unconstrained.netlist.transistors.len()
    );
}

#[test]
fn multiple_assume_and_assert_statements_are_anded() {
    let circuit = assert_verified(
        "port: A, B, C, Y;\n\
         assume: ~(A & B);\n\
         assume: ~(B & C);\n\
         assert: Y | ~A;\n\
         assert: ~(B & C & Y);\n\
         Y = A | B;\n",
    );
    assert_eq!(circuit.evaluated.design.assumes.len(), 2);
    assert_eq!(circuit.evaluated.design.asserts.len(), 2);
}

#[test]
fn forbidden_is_sugar_for_assume_not() {
    let forbidden = compile("port: A, B, Y;\nforbidden: A & B;\nY = A & B;\n").unwrap();
    let assumed = compile("port: A, B, Y;\nassume: ~(A & B);\nY = A & B;\n").unwrap();
    assert_eq!(
        forbidden.targets[0].care.words(),
        assumed.targets[0].care.words()
    );
}

#[test]
fn combinational_dont_cares_are_minimised_and_skipped() {
    // Y is one only on the excluded assignment, so on all legal rows it is 0
    // and the network can tie Y to ground with no transistors.
    let circuit = assert_verified("port: A, B, Y;\nassume: ~(A & B);\nY = A & B;\n");
    assert_eq!(circuit.netlist.transistors.len(), 0);
}

#[test]
fn assertion_failure_reports_a_counterexample() {
    assert_error(
        "port: CLK, S, R, Q, QN;\n\
         latch<high>(Q)  = S | (~R & Q);\n\
         latch<high>(QN) = R | (~S & QN);\n\
         assert: Q ^ QN;\n",
        "assertion",
    );
}

#[test]
fn false_input_assertion_is_rejected_early() {
    assert_error("port: A, Y;\nassert: 0;\nY = A;\n", "false for every input");
}

#[test]
fn contradictory_assumptions_are_rejected() {
    assert_error(
        "port: A, B, Y;\nassume: A;\nassume: ~A;\nY = A & B;\n",
        "exclude every input/state assignment",
    );
}

#[test]
fn assumptions_may_not_reference_combinational_outputs_or_locals() {
    assert_error(
        "port: A, Y;\nassume: Y;\nY = A;\n",
        "assume constraint may only reference",
    );
    assert_error(
        "port: A, Y;\nt = A;\nassume: t;\nY = t;\n",
        "assume constraint may only reference",
    );
}

#[test]
fn assertions_may_not_reference_locals() {
    assert_error(
        "port: A, Y;\nt = A;\nassert: t;\nY = t;\n",
        "assert constraint may only reference ports",
    );
}

#[test]
fn onehot_functions_have_expected_truth_tables() {
    let onehot = compile("port: A, B, C, Y;\nY = onehot(A, B, C);\n").unwrap();
    let table = &onehot.targets[0].table;
    // Rows where exactly one variable is one: 1, 2 and 4.
    for row in 0usize..8 {
        let expected = (row as u32).count_ones() == 1;
        assert_eq!(table.get(row), expected, "onehot row {row}");
    }
    let onehot0 = compile("port: A, B, C, Y;\nY = onehot0(A, B, C);\n").unwrap();
    let table = &onehot0.targets[0].table;
    for row in 0usize..8 {
        let expected = (row as u32).count_ones() <= 1;
        assert_eq!(table.get(row), expected, "onehot0 row {row}");
    }
}

#[test]
fn assumption_can_restrict_states() {
    let evaluated = compile(
        "port: CLK, S, R, Q, QN;\n\
         assume: ~(S & R);\n\
         assume: Q ^ QN;\n\
         latch<high>(Q) = S | (~R & Q);\n\
         latch<high>(QN) = R | (~S & QN);\n",
    )
    .unwrap();
    // Care rows are exactly the ones with S and R not both high and Q != QN.
    for row in 0..16 {
        let s = row & 1 != 0;
        let r = row & 2 != 0;
        let q = row & 4 != 0;
        let qn = row & 8 != 0;
        let legal = !(s && r) && (q != qn);
        assert_eq!(evaluated.targets[0].care.get(row), legal, "row {row}");
    }
}

#[test]
fn structural_fallback_uses_dont_cares() {
    let circuit = assert_verified(
        "port: A, B, C, D, E, Y;\n\
         assume: ~(A & B);\n\
         assert: Y | ~E;\n\
         Y = A | B | C | D | E;\n",
    );
    assert_eq!(circuit.network.mode.name(), "heuristic");
}

#[test]
fn report_exposes_constraints() {
    let source = "port: A, B, Y;\nassume: ~(A & B);\nassert: ~Y | ~A;\nY = A & B;\n";
    let circuit = assert_verified(source);
    let report = swcirc_core::report::build(&circuit, 0.0);
    assert!(report.json.contains("\"assume\""));
    assert!(report.json.contains("not(and(A, B))"));
    assert!(report.json.contains("\"assert\""));
    assert!(report.text.contains("assume:  not(and(A, B))"));
    assert!(report.text.contains("assert:  or(not(Y), not(A))"));
}

#[test]
fn trigger_names_are_reported_with_standard_terms() {
    let source = "port: CLK, D, Q, QN;\n\
                  next<rising>(Q) = D;\n\
                  latch<low>(QN) = ~D;\n";
    let circuit = assert_verified(source);
    let report = swcirc_core::report::build(&circuit, 0.0);
    assert!(report.json.contains("\"trigger\": \"rising\""));
    assert!(report.json.contains("\"trigger\": \"low\""));
    assert!(report.text.contains("Q (rising)"));
    assert!(report.text.contains("QN (low)"));
}

#[test]
fn json_report_is_stable_with_constraints() {
    let source = "port: A, Y;\nassume: ~A;\nassert: Y;\nY = 1;\n";
    let json = synthesize_to_json(source, &Options::default(), 1.0).unwrap();
    assert!(json.contains("\"assume\""));
    assert!(json.contains("\"assert\""));
    let _ = synthesize_to_text(source, &Options::default());
}

#[test]
fn care_is_projected_when_assumptions_use_unused_inputs() {
    // A and B only appear in the assumption; the output depends on C alone.
    // With A = B = 0 the only legal rows have C = 1, so Y is constant one on
    // the care set and needs no transistors.
    let circuit = assert_verified("port: A, B, C, Y;\nassume: ~A & ~B & C;\nY = C;\n");
    assert_eq!(circuit.netlist.transistors.len(), 0);
}

#[test]
fn assertion_is_only_required_on_legal_rows() {
    // The assertion is false on the excluded A=B=1 row, which is fine.
    let circuit =
        assert_verified("port: A, B, Y;\nassume: ~(A & B);\nassert: ~(A & B);\nY = A & B;\n");
    assert_eq!(circuit.netlist.transistors.len(), 0);
}

#[test]
fn assumption_violation_is_detected_on_reachable_states() {
    assert_error(
        "port: CLK, D, Q;\nassume: Q;\nnext<rising>(Q) = D;\n",
        "assume constraints violated",
    );
}

#[test]
fn assertion_with_multiple_clauses_reports_failure() {
    assert_error(
        "port: CLK, D, Q;\nassert: Q ^ D;\nnext<rising>(Q) = D;\n",
        "assertion",
    );
}

#[test]
fn care_marks_rows_after_existential_projection() {
    let evaluated = compile("port: A, B, C, Y;\nassume: ~A & ~B & C;\nY = C;\n").unwrap();
    let care = &evaluated.targets[0].care;
    assert_eq!(care.rows(), 8);
    for row in 0..8 {
        let a = row & 1 != 0;
        let b = row & 2 != 0;
        let c = row & 4 != 0;
        assert_eq!(care.get(row), !a && !b && c, "row {row}");
    }
}

#[test]
fn constraint_example_files_stay_valid() {
    assert_verified(include_str!("../../../examples/sr_latch.swcirc"));
    assert_verified(include_str!("../../../examples/constrained_encoder.swcirc"));
}
