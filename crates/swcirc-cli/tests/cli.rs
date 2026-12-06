//! Command line interface integration tests.

use std::path::PathBuf;
use std::process::{Command, Stdio};

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_swcirc")
}

fn examples_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("examples")
}

#[test]
fn text_output_of_inverter() {
    let output = Command::new(binary())
        .arg(examples_dir().join("not.swcirc"))
        .output()
        .expect("run swcirc");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("design: combinational"));
    assert!(stdout.contains("transistors: 2 (1 PMOS, 1 NMOS)"));
    assert!(stdout.contains("verified: yes"));
}

#[test]
fn json_output_is_machine_readable() {
    let output = Command::new(binary())
        .args(["--format", "json"])
        .arg(examples_dir().join("nand.swcirc"))
        .output()
        .expect("run swcirc");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"ok\": true"));
    assert!(stdout.contains("\"pmos\": 2"));
    assert!(stdout.contains("\"nmos\": 2"));
    assert!(stdout.contains("\"verification\""));
}

#[test]
fn spice_output_has_subcircuit() {
    let output = Command::new(binary())
        .args(["--format", "spice"])
        .arg(examples_dir().join("half_adder.swcirc"))
        .output()
        .expect("run swcirc");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(".SUBCKT swcirc"));
    assert!(stdout.contains("PMOS"));
    assert!(stdout.contains("NMOS"));
}

#[test]
fn design_expression_argument() {
    let output = Command::new(binary())
        .args(["-e", "port: X, Y; Y = not(X);"])
        .output()
        .expect("run swcirc");
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("transistors: 2"));
}

#[test]
fn stdin_design_input() {
    let mut child = Command::new(binary())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn swcirc");
    {
        use std::io::Write;
        child
            .stdin
            .as_mut()
            .expect("stdin")
            .write_all(b"port: A, B, Y;\nY = and(A, B);\n")
            .expect("write stdin");
    }
    let output = child.wait_with_output().expect("wait");
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("transistors: 6"));
}

#[test]
fn invalid_design_returns_exit_code_one() {
    let output = Command::new(binary())
        .args(["-e", "port: X, Y; Y = nope(X);"])
        .output()
        .expect("run swcirc");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("unknown function"));
}

#[test]
fn invalid_json_error_is_json() {
    let output = Command::new(binary())
        .args(["--format", "json", "-e", "port: X, Y; Y = 2;"])
        .output()
        .expect("run swcirc");
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"ok\": false"));
    assert!(stdout.contains("\"kind\": \"parse\""));
}

#[test]
fn usage_errors_return_exit_code_two() {
    let output = Command::new(binary())
        .args(["--format", "nonsense"])
        .output()
        .expect("run swcirc");
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn help_and_version() {
    let help = Command::new(binary()).arg("--help").output().expect("help");
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("USAGE"));
    let version = Command::new(binary())
        .arg("--version")
        .output()
        .expect("version");
    assert!(version.status.success());
    assert!(String::from_utf8_lossy(&version.stdout).contains("swcirc 0.1.0"));
}

#[test]
fn output_file_option() {
    let directory = std::env::temp_dir().join("swcirc-cli-test");
    let _ = std::fs::create_dir_all(&directory);
    let path = directory.join("report.json");
    let output = Command::new(binary())
        .args(["--format", "json", "--output"])
        .arg(&path)
        .arg(examples_dir().join("not.swcirc"))
        .output()
        .expect("run swcirc");
    assert!(output.status.success());
    let content = std::fs::read_to_string(&path).expect("report file");
    assert!(content.contains("\"ok\": true"));
    let _ = std::fs::remove_file(&path);
}
