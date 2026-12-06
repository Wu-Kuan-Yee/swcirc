//! Diagnostics: invalid designs must produce precise errors instead of
//! netlists, and the netlist must stay consistent for tricky designs.

use swcirc_core::design::compile;
use swcirc_core::error::ErrorKind;

fn error(source: &str) -> swcirc_core::error::Error {
    compile(source).expect_err("design should be rejected")
}

#[test]
fn unknown_operator_is_a_parse_error() {
    let error = error("port: X, Y;\nY = annd(X, X);\n");
    assert_eq!(error.kind, ErrorKind::Parse);
    assert!(error.message.contains("unknown function"));
    assert_eq!(error.line, Some(2));
    assert!(error.snippet.is_some());
}

#[test]
fn unknown_name_is_rejected() {
    let error = error("port: X, Y;\nY = or(X, Z);\n");
    assert!(error.message.contains("unknown name 'Z'"));
}

#[test]
fn duplicate_assignment_is_rejected() {
    assert!(error("port: A, Y;\nY = A;\nY = not(A);\n")
        .message
        .contains("more than once"));
}

#[test]
fn combinational_cycles_are_rejected() {
    let error = error("port: A, Y;\na = not(b);\nb = not(a);\nY = a;\n");
    assert!(error.message.contains("cycle"), "{}", error.message);
}

#[test]
fn clock_cannot_be_data() {
    let error = error("port: CLK, Q;\nnext<up>(Q) = CLK;\n");
    assert!(error.message.contains("clock"));
}

#[test]
fn next_target_must_be_a_port() {
    let error = error("port: T, Q;\nnext<up>(R) = T;\n");
    assert!(error.message.contains("declared port"));
}

#[test]
fn reserved_rail_names_are_rejected() {
    let error = error("port: VDD, Y;\nY = VDD;\n");
    assert!(error.message.contains("reserved"));
}

#[test]
fn empty_design_is_rejected() {
    let error = error("");
    assert!(error.message.contains("port"));
}

#[test]
fn no_outputs_is_rejected() {
    let error = error("port: A, B;\n");
    assert!(error.message.contains("no outputs"));
}

#[test]
fn malformed_syntax_is_rejected() {
    let error = error("port: X, Y;\nY = not(X);\n;;;\n");
    assert_eq!(error.kind, ErrorKind::Parse);
}

#[test]
fn undefined_local_is_rejected() {
    let error = error("port: X, Y;\nt = and(X, Z);\nY = t;\n");
    assert!(error.message.contains("unknown name 'Z'"));
}

#[test]
fn latch_designs_have_complemented_data_path() {
    // A latch stores the inverse of its data input; the netlist builder must
    // hide that detail behind the level-sensitive primitive.
    let evaluated = compile("port: CLK, D, Q;\nnext<up_flat>(Q) = D;\n").unwrap();
    let circuit = swcirc_core::run::synthesize_design(
        "port: CLK, D, Q;\nnext<up_flat>(Q) = D;\n",
        &swcirc_core::run::Options::default(),
    )
    .unwrap();
    assert_eq!(evaluated.design.states.len(), 1);
    assert_eq!(
        circuit.verification.status,
        swcirc_core::verify::VerificationStatus::Passed
    );
    let latch = circuit
        .netlist
        .primitives
        .iter()
        .find(|primitive| matches!(primitive, swcirc_core::netlist::Primitive::Latch { .. }))
        .expect("latch primitive");
    match latch {
        swcirc_core::netlist::Primitive::Latch { phase, .. } => {
            assert_eq!(*phase, swcirc_core::netlist::LatchPhase::High);
        }
        other => panic!("unexpected primitive {other:?}"),
    }
}

#[test]
fn five_variables_are_reported_as_limit() {
    let error = swcirc_core::run::synthesize_design(
        "port: A, B, C, D, E, Y;\nY = and(A, B, C, D, E);\n",
        &swcirc_core::run::Options::default(),
    )
    .expect_err("five variables are beyond the exact search limit");
    assert_eq!(error.kind, ErrorKind::Limit);
    assert!(
        error.message.contains("supports at most 4"),
        "{}",
        error.message
    );
}

#[test]
fn excess_variables_are_reported_as_limit() {
    // 21 input variables is beyond the engine limit of 20.
    let mut ports = String::new();
    for index in 0..21 {
        ports.push_str(&format!("X{index}, "));
    }
    ports.push('Y');
    let mut source = format!("port: {ports};\nY = and(");
    for index in 0..20 {
        source.push_str(&format!("X{index}, "));
    }
    source.push_str("X20);\n");
    let error = compile(&source).expect_err("too many variables");
    assert_eq!(error.kind, ErrorKind::Limit);
}
