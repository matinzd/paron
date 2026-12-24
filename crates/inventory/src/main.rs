//! `inventory`: what Apple's tools accept, and how much of it `paron` covers.
//!
//! `record` asks the installed Xcode and writes `apple.tsv`, and `record-arguments`
//! writes what `xcodebuild` passes for each build setting; both need a Mac.
//! `report` compiles the same small files with `paron` and writes
//! `docs/COVERAGE.md`; it needs nothing of Apple's. `summary` prints only the tables
//! of that file, for a CI run.

mod apple;
mod arguments;
mod coverage;
mod feature;
mod headers;
mod probe;
mod record;
mod report;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use coverage::Coverage;
use record::Record;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let result = match words[..] {
        ["record"] => apple::record().and_then(|record| write(&recorded(), &record.write())),
        ["record-arguments"] => {
            arguments::record().and_then(|text| write(&recorded_arguments(), &text))
        }
        ["report"] => overview(report::render).and_then(|text| write(&report_path(), &text)),
        ["summary"] => overview(report::summary).map(|text| print!("{text}")),
        _ => Err("usage: inventory record | record-arguments | report | summary".to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("inventory: {error}");
            ExitCode::FAILURE
        }
    }
}

/// A text about what was recorded and what `paron` does now.
fn overview(render: impl Fn(&Record, &Coverage) -> String) -> Result<String, String> {
    let path = recorded();
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let record = Record::read(&text)?;
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../paron/src");
    let coverage = Coverage::of(&record, &source)?;
    Ok(render(&record, &coverage))
}

fn recorded() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("apple.tsv")
}

fn recorded_arguments() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/BuildSettings/arguments.tsv")
}

fn report_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/COVERAGE.md")
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))?;
    println!("wrote {}", path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_overview_is_up_to_date() {
        let written = std::fs::read_to_string(report_path()).expect("read docs/COVERAGE.md");
        assert!(
            written == overview(report::render).expect("an overview"),
            "docs/COVERAGE.md is out of date: run `make coverage`"
        );
    }
}
