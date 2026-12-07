//! `swcirc` command line interface.

use std::env;
use std::fs;
use std::io::{Read, Write};
use std::process::ExitCode;
use std::time::Instant;

use swcirc_core::run::{self, Options};

const HELP: &str = r#"swcirc - transistor-level CMOS circuit synthesis

USAGE:
    swcirc [OPTIONS] [FILE]
    swcirc -e "<design source>"

Reads a design description (from FILE, from --expr, or from standard input) and
prints the transistor netlist that implements it with the smallest number of
PMOS and NMOS devices.

LANGUAGE:
    port: X, Y;                 every external pin, once
    Y = expression;             combinational output
    next<rising>(Q)  = expr;    edge-triggered register (or next<falling>)
    latch<high>(Q)   = expr;    transparent latch (or latch<low>)
    assume: expression;         environment constraint (makes rows don't-care)
    assert: expression;         property checked by the verifier
    forbidden: expression;      same as assume: ~(expression);

OPTIONS:
    -e, --expr <TEXT>       design source given on the command line
    -f, --format <FORMAT>   output format: text (default), json, spice
    -o, --output <FILE>     write the report to FILE instead of stdout
        --effort <LEVEL>    search effort: fast, balanced (default), exhaustive
        --max-leaves <N>    maximum stacked devices in one complex gate [1-6, default 4]
        --max-cost <N>      maximum transistor count of the combinational logic [default 200]
        --no-verify         skip the switch-level verification of the result
        --quiet             do not print warnings to standard error
    -h, --help              print this help
    -V, --version           print version information

EXIT STATUS:
    0  success
    1  invalid design or synthesis failure
    2  command line usage error

EXAMPLES:
    swcirc examples/half_adder.swcirc
    swcirc --format json examples/full_adder.swcirc
    swcirc -e "port: X, Y; Y = not(X);" -f spice
"#;

struct Cli {
    source: String,
    format: Format,
    output: Option<String>,
    options: Options,
    quiet: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Text,
    Json,
    Spice,
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match parse_args(&args) {
        Ok(Some(cli)) => run_cli(cli),
        Ok(None) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            eprintln!("Try 'swcirc --help' for usage information.");
            ExitCode::from(2)
        }
    }
}

fn parse_args(args: &[String]) -> Result<Option<Cli>, String> {
    let mut source: Option<String> = None;
    let mut file: Option<String> = None;
    let mut format = Format::Text;
    let mut output = None;
    let mut options = Options::default();
    let mut quiet = false;

    let mut index = 0;
    while index < args.len() {
        let argument = &args[index];
        match argument.as_str() {
            "-h" | "--help" => {
                print!("{HELP}");
                return Ok(None);
            }
            "-V" | "--version" => {
                println!("swcirc {}", swcirc_core::VERSION);
                return Ok(None);
            }
            "-e" | "--expr" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| String::from("--expr needs a design source argument"))?;
                source = Some(value.clone());
            }
            "-f" | "--format" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| String::from("--format needs an argument"))?;
                format = match value.as_str() {
                    "text" => Format::Text,
                    "json" => Format::Json,
                    "spice" | "sp" | "cir" => Format::Spice,
                    other => return Err(format!("unknown format '{other}'")),
                };
            }
            "-o" | "--output" => {
                index += 1;
                output = Some(
                    args.get(index)
                        .ok_or_else(|| String::from("--output needs a file name"))?
                        .clone(),
                );
            }
            "--effort" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| String::from("--effort needs an argument"))?;
                let effort = run::parse_effort(value).ok_or_else(|| {
                    format!("unknown effort '{value}' (expected fast, balanced or exhaustive)")
                })?;
                options.effort = effort;
            }
            "--max-leaves" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| String::from("--max-leaves needs a number"))?;
                let parsed: u8 = value
                    .parse()
                    .map_err(|_| format!("invalid number '{value}'"))?;
                if !(1..=6).contains(&parsed) {
                    return Err(String::from("--max-leaves must be between 1 and 6"));
                }
                options.max_leaves = parsed;
            }
            "--max-cost" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| String::from("--max-cost needs a number"))?;
                options.max_cost = value
                    .parse()
                    .map_err(|_| format!("invalid number '{value}'"))?;
            }
            "--no-verify" => options.verify = false,
            "--quiet" => quiet = true,
            "-" => {}
            other if other.starts_with('-') => {
                return Err(format!("unknown option '{other}'"));
            }
            other => {
                if file.is_some() {
                    return Err(String::from("only one design file may be given"));
                }
                file = Some(String::from(other));
            }
        }
        index += 1;
    }

    let source = match (source, file) {
        (Some(text), None) => text,
        (None, Some(path)) => {
            fs::read_to_string(&path).map_err(|error| format!("cannot read '{path}': {error}"))?
        }
        (None, None) => {
            let mut buffer = String::new();
            std::io::stdin()
                .read_to_string(&mut buffer)
                .map_err(|error| format!("cannot read standard input: {error}"))?;
            buffer
        }
        (Some(_), Some(_)) => {
            return Err(String::from(
                "give either --expr or a design file, not both",
            ))
        }
    };
    if source.trim().is_empty() {
        return Err(String::from("the design source is empty"));
    }
    Ok(Some(Cli {
        source,
        format,
        output,
        options,
        quiet,
    }))
}

fn run_cli(cli: Cli) -> ExitCode {
    let started = Instant::now();
    let result = run::synthesize_design(&cli.source, &cli.options);
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    match result {
        Ok(circuit) => {
            if !cli.quiet {
                for warning in circuit
                    .network
                    .warnings
                    .iter()
                    .chain(circuit.evaluated.design.warnings.iter())
                {
                    eprintln!("warning: {warning}");
                }
            }
            let report = swcirc_core::report::build(&circuit, elapsed_ms);
            let content = match cli.format {
                Format::Text => report.text,
                Format::Json => report.json,
                Format::Spice => report.spice,
            };
            if let Err(error) = write_output(cli.output.as_deref(), &content) {
                eprintln!("error: {error}");
                return ExitCode::from(1);
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            if cli.format == Format::Json {
                let json = run::error_json(&error);
                let _ = write_output(cli.output.as_deref(), &json);
            }
            eprintln!("error: {error}");
            if let Some(snippet) = &error.snippet {
                eprintln!("  | {snippet}");
                if let Some(column) = error.column {
                    let padding = " ".repeat(column.saturating_sub(1) as usize);
                    eprintln!("  | {padding}^");
                }
            }
            ExitCode::from(1)
        }
    }
}

fn write_output(path: Option<&str>, content: &str) -> Result<(), String> {
    match path {
        Some(path) => {
            fs::write(path, content).map_err(|error| format!("cannot write '{path}': {error}"))
        }
        None => {
            let mut stdout = std::io::stdout().lock();
            stdout
                .write_all(content.as_bytes())
                .map_err(|error| format!("cannot write to standard output: {error}"))
        }
    }
}
