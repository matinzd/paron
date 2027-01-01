//! `inventory`: what Apple's tools accept, and how much of it `paron` covers.
//!
//! `record` asks the installed Xcode and writes `apple.tsv`; it needs a Mac.
//! `types` asks it for the type of each file extension, which `paron` writes into an
//! `Assets.car`; it needs a Mac too, best one without other apps that declare types.
//! `report` compiles the same small files with `paron` and writes
//! `docs/COVERAGE.md`; it needs nothing of Apple's. `summary` prints only the tables
//! of that file, for a CI run.
//! `compare` says what is different between the apps that `scripts/compare-with-xcode.sh` made, and
//! `shows` whether an app shows something in a picture of the screen. `screens` compares several
//! pictures of the app of Xcode with several ones of the app of `paron`.

mod apple;
mod compare;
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
        ["types"] => read(&types_path())
            .and_then(|table| apple::file_types(&table))
            .and_then(|table| write(&types_path(), &table)),
        ["report"] => overview(report::render).and_then(|text| write(&report_path(), &text)),
        ["summary"] => overview(report::summary).map(|text| print!("{text}")),
        ["shows", picture] => compare::shows(Path::new(picture)),
        ["screens", ref pictures @ ..] => pictures
            .split(|word| *word == "--")
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| "usage: inventory screens <pictures of Xcode> -- <of Paron>".to_string())
            .and_then(|[theirs, ours]: [&[&str]; 2]| compare::screens(theirs, ours))
            .map(|text| println!("{text}")),
        ["compare", "--some", folder, ref names @ ..] => {
            compare::run(Path::new(folder), names, false)
        }
        ["compare", folder, ref names @ ..] => compare::run(Path::new(folder), names, true),
        _ => Err(
            "usage: inventory record | types | report | summary | shows <picture> | screens <pictures> -- <pictures> | compare [--some] <folder> <apps>"
                .to_string(),
        ),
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
    let record = Record::read(&read(&recorded())?)?;
    let coverage = Coverage::of(&record)?;
    Ok(render(&record, &coverage))
}

fn recorded() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("apple.tsv")
}

fn report_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/COVERAGE.md")
}

fn types_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../paron/src/assets/file-types.tsv")
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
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
