//! `docs/COVERAGE.md`: the overview, and the lists behind it.

use std::fmt::Write as _;

use crate::coverage::{Coverage, Row, Status};
use crate::record::Record;

const HEAD: &str = "# Coverage

How much of what Apple's tools accept Paron handles, counted by a script.

<!-- This file is generated: do not edit it. `make coverage` writes it again, on any machine, and
a test fails when it is out of date. The website reads it too. -->

What a gap means for an app is in the [known limitations](LIMITATIONS.md), and what comes next is
in the [plan](PLAN.md).

";

const HOW: &str = "
What the columns mean:

* **Paron supports**: `paron` gives the same result as Apple's tool. The lists below call this
  **Same**.
* **Partly**: some values give the same result, and others stop the build.
* **Refused**: the build stops, or prints a warning, and names what is missing.
* **Differs**: it compiles, and the result is not the one of Apple's tool.
* **Lost**: it compiles, but the feature is dropped **without a message**. These are bugs.

How each is measured:

* **Storyboards.** Class names come from the files of Interface Builder, and settings and
  their values from the headers of the SDK. Each one goes into a small storyboard, and it
  counts when it changes what `ibtool` writes. `paron` then compiles the same storyboard, and
  the two results are compared. A setting is tried on one element that has it, with one
  value for a number, a text or a colour, and with every value of an enumeration.
* **Asset catalogues.** The kinds of set are the ones that `actool` tells from a plain
  folder, of those that `paron` has a name for. Here, **Same** only means that `paron`
  compiles the set without a warning. What it leaves out of a set is in
  [`LIMITATIONS.md`](LIMITATIONS.md#asset-catalogues).

For the files of a project and the options of `xcodebuild` there is no small file to compare,
so the second table counts names. They come from the specification files of Xcode and from
`xcodebuild -help`:

* **Known**: `paron` takes it. It may still ignore a part of it.
* **Refused**: the build stops and names it.
* **Not known**: `paron` does not know the name.

Build settings and types of targets are not here: Swift Build applies them, and it is a part of
Xcode too. What `paron` cannot build with it is in [`SWIFT_BUILD.md`](SWIFT_BUILD.md).
";

/// Write the whole file.
pub fn render(record: &Record, coverage: &Coverage) -> String {
    let mut text = String::from(HEAD);
    let _ = writeln!(text, "Measured against Xcode {}.\n", record.xcode);
    overview(&mut text, coverage);
    text.push_str(HOW);
    elements(&mut text, coverage);
    for (title, rows) in &coverage.features {
        let _ = writeln!(text, "\n## {title}\n");
        by_status(&mut text, rows);
    }
    text.push_str("\n## Kinds of set in an asset catalogue\n\n");
    by_status(&mut text, &coverage.sets);
    text.push_str("\n## Files that a compiler of Xcode reads\n\n");
    by_status(&mut text, &coverage.files);
    text.push_str("\n## Options of `xcodebuild`\n\n");
    by_status(&mut text, &coverage.options);
    text
}

/// The two tables alone, for the summary of a CI run.
pub fn summary(record: &Record, coverage: &Coverage) -> String {
    let mut text = format!(
        "## Coverage\n\nWhat `paron` handles of what Xcode {} accepts. What is **Lost** gives no \
         message.\n\n",
        record.xcode
    );
    overview(&mut text, coverage);
    text
}

fn overview(text: &mut String, coverage: &Coverage) {
    text.push_str(
        "| Area | Xcode supports | Paron supports | Partly | Refused | Differs | Lost |\n\
         | --- | ---: | ---: | ---: | ---: | ---: | ---: |\n",
    );
    let count = |rows: &[&Row], status| rows.iter().filter(|row| row.status == status).count();
    let mut line = |title: &str, rows: &[&Row]| {
        let _ = writeln!(
            text,
            "| {title} | {} | {} | {} | {} | {} | {} |",
            rows.len(),
            count(rows, Status::Same),
            count(rows, Status::Partly),
            count(rows, Status::Refused),
            count(rows, Status::Differs),
            count(rows, Status::Lost),
        );
    };
    let elements: Vec<&Row> = coverage.elements.iter().map(|it| &it.row).collect();
    line("Storyboard elements", &elements);
    let settings: Vec<&Row> = coverage
        .elements
        .iter()
        .flat_map(|it| &it.settings)
        .collect();
    line("Settings of those elements", &settings);
    for (title, rows) in &coverage.features {
        line(title, &Vec::from_iter(rows));
    }
    line(
        "Kinds of set in an asset catalogue",
        &Vec::from_iter(&coverage.sets),
    );
    let unconfirmed: usize = coverage
        .elements
        .iter()
        .map(|it| it.unconfirmed.len())
        .sum();
    let _ = writeln!(
        text,
        "\nNot counted: {unconfirmed} fields of Interface Builder's inspectors that match no \
         setting found here. They are in the lists as **Not tested**.\n\n\
         | Area, by name | Xcode supports | Known | Refused | Not known |\n\
         | --- | ---: | ---: | ---: | ---: |"
    );
    let mut line = |title: &str, rows: &[&Row]| {
        let _ = writeln!(
            text,
            "| {title} | {} | {} | {} | {} |",
            rows.len(),
            count(rows, Status::Named),
            count(rows, Status::Refused),
            count(rows, Status::Unnamed),
        );
    };
    line(
        "Files that a compiler of Xcode reads",
        &Vec::from_iter(&coverage.files),
    );
    line(
        "Options of `xcodebuild`",
        &Vec::from_iter(&coverage.options),
    );
}

fn elements(text: &mut String, coverage: &Coverage) {
    text.push_str(
        "\n## Storyboard elements\n\n\
         The settings of a class are on one element that has it, so those that every view\n\
         has are on `view`, and those of a control are on one control.\n\n\
         | Element | `paron` | Settings that are the same |\n| --- | --- | ---: |\n",
    );
    for it in &coverage.elements {
        let same = it.settings.iter().filter(|row| row.status == Status::Same);
        let settings = if it.settings.is_empty() {
            "none of its own".to_string()
        } else {
            format!("{} of {}", same.count(), it.settings.len())
        };
        let _ = writeln!(
            text,
            "| `{}` | {} | {settings} |",
            it.row.name,
            title(it.row.status)
        );
    }
    text.push_str("\n### Settings of each element\n");
    for it in &coverage.elements {
        if it.settings.is_empty() && it.unconfirmed.is_empty() {
            continue;
        }
        let _ = writeln!(text, "\n**`{}`** ({})\n", it.row.name, it.place);
        by_status(text, &it.settings);
        if !it.unconfirmed.is_empty() {
            list(
                text,
                "Not tested",
                it.unconfirmed.iter().map(String::as_str),
            );
        }
    }
}

/// The names, in one list for each status.
fn by_status(text: &mut String, rows: &[Row]) {
    use Status::{Differs, Lost, Named, Partly, Refused, Same, Unnamed};
    for status in [Lost, Differs, Unnamed, Refused, Partly, Same, Named] {
        let names = rows.iter().filter(|row| row.status == status);
        list(text, title(status), names.map(|row| row.name.as_str()));
    }
}

fn list<'a>(text: &mut String, title: &str, names: impl Iterator<Item = &'a str>) {
    let names: Vec<String> = names
        .map(|name| {
            if name.contains('`') || name.contains(' ') {
                name.to_string()
            } else {
                format!("`{name}`")
            }
        })
        .collect();
    if !names.is_empty() {
        let _ = writeln!(
            text,
            "* **{title}** ({}): {}",
            names.len(),
            names.join(", ")
        );
    }
}

fn title(status: Status) -> &'static str {
    match status {
        Status::Same => "Same",
        Status::Partly => "Partly",
        Status::Refused => "Refused",
        Status::Differs => "Differs",
        Status::Lost => "Lost",
        Status::Named => "Known",
        Status::Unnamed => "Not known",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_has_the_tables_and_no_lists() {
        let record = Record {
            xcode: "27.2".to_string(),
            ..Record::default()
        };
        let set = Row {
            name: "dataset".to_string(),
            status: Status::Refused,
        };
        let coverage = Coverage {
            elements: Vec::new(),
            features: Vec::new(),
            sets: vec![set],
            options: Vec::new(),
            files: Vec::new(),
        };
        let text = summary(&record, &coverage);
        assert!(text.contains("Xcode 27.2"), "{text}");
        assert!(
            text.contains("| Kinds of set in an asset catalogue | 1 | 0 | 0 | 1 | 0 | 0 |"),
            "{text}"
        );
        assert!(!text.contains("dataset"), "{text}");
    }

    #[test]
    fn names_are_listed_from_the_worst_to_the_best() {
        let row = |name: &str, status| Row {
            name: name.to_string(),
            status,
        };
        let mut text = String::new();
        by_status(
            &mut text,
            &[
                row("a", Status::Same),
                row("b c", Status::Lost),
                row("d", Status::Same),
            ],
        );
        assert_eq!(text, "* **Lost** (1): b c\n* **Same** (2): `a`, `d`\n");
    }
}
