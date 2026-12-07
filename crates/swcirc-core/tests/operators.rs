//! The operator notation and the function-call notation describe the same
//! Boolean functions; these tests check that parsing, precedence and
//! evaluation agree, and that both forms synthesise and verify.

use swcirc_core::design::compile;
use swcirc_core::run::{synthesize_design, Options};
use swcirc_core::verify::VerificationStatus;

fn target_tables(source: &str) -> Vec<Vec<u64>> {
    compile(source)
        .unwrap_or_else(|error| panic!("{source}: {error}"))
        .targets
        .iter()
        .map(|target| target.table.words().to_vec())
        .collect()
}

fn assert_same_function(operators: &str, functions: &str) {
    assert_eq!(
        target_tables(operators),
        target_tables(functions),
        "operator and function forms must compute the same function"
    );
}

fn assert_synthesises(source: &str) {
    let circuit = synthesize_design(source, &Options::default())
        .unwrap_or_else(|error| panic!("{source}: {error}"));
    assert_eq!(
        circuit.verification.status,
        VerificationStatus::Passed,
        "{source}: {:?}",
        circuit.verification.detail
    );
}

#[test]
fn and_or_not_and_xor_operators() {
    assert_same_function(
        "port: X1, X2, X3, Y;\nY = X1 & X2 | ~X3;\n",
        "port: X1, X2, X3, Y;\nY = or(and(X1, X2), not(X3));\n",
    );
    assert_same_function(
        "port: X1, X2, X3, Y;\nY = X1 ^ X2 ^ X3;\n",
        "port: X1, X2, X3, Y;\nY = xor(xor(X1, X2), X3);\n",
    );
}

#[test]
fn aliases_and_double_operators() {
    assert_same_function(
        "port: A, B, C, Y;\nY = ~A * B + C && A;\n",
        "port: A, B, C, Y;\nY = or(and(not(A), B), and(C, A));\n",
    );
    assert_same_function(
        "port: A, B, C, Y;\nY = (A || B) && !C;\n",
        "port: A, B, C, Y;\nY = and(or(A, B), not(C));\n",
    );
}

#[test]
fn parentheses_change_the_default_precedence() {
    // A | B & C is A | (B & C); parentheses make it (A | B) & C.
    let default = target_tables("port: A, B, C, Y;\nY = A | B & C;\n");
    let grouped = target_tables("port: A, B, C, Y;\nY = (A | B) & C;\n");
    assert_ne!(default, grouped);
    assert_eq!(
        grouped,
        target_tables("port: A, B, C, Y;\nY = and(or(A, B), C);\n")
    );
}

#[test]
fn mixed_function_and_operator_syntax() {
    assert_same_function(
        "port: A, B, C, D, Y;\nY = not(A & B) | (C ^ ~D);\n",
        "port: A, B, C, D, Y;\nY = or(not(and(A, B)), xor(C, not(D)));\n",
    );
}

#[test]
fn sequential_operator_expression() {
    assert_same_function(
        "port: CLK, E, D, Q;\nnext<rising>(Q) = (~E & Q) | (E & D);\n",
        "port: CLK, E, D, Q;\nnext<rising>(Q) = or(and(not(E), Q), and(E, D));\n",
    );
    assert_synthesises("port: CLK, E, D, Q;\nnext<rising>(Q) = (~E & Q) | (E & D);\n");
}

#[test]
fn operator_forms_synthesise_and_verify() {
    assert_synthesises("port: X1, X2, X3, Y;\nY = X1 & X2 | ~X3;\n");
    assert_synthesises("port: X1, X2, X3, Y;\nY = (X1 | X2) & (X3 ^ X1);\n");
    assert_synthesises(
        "port: X1, X2, CL, S, C;\nS = X1 ^ X2 ^ CL;\nC = (X1 & X2) | (CL & (X1 ^ X2));\n",
    );
}

#[test]
fn operator_forms_match_function_form_transistor_counts() {
    let operators = synthesize_design(
        "port: X1, X2, CL, S, C;\nS = X1 ^ X2 ^ CL;\nC = (X1 & X2) | (CL & (X1 ^ X2));\n",
        &Options::default(),
    )
    .unwrap();
    let functions = synthesize_design(
        "port: X1, X2, CL, S, C;\nS = xor(xor(X1, X2), CL);\nC = or(and(X1, X2), and(CL, xor(X1, X2)));\n",
        &Options::default(),
    )
    .unwrap();
    assert_eq!(
        operators.netlist.transistors.len(),
        functions.netlist.transistors.len()
    );
    assert_eq!(operators.network.optimal, functions.network.optimal);
}
