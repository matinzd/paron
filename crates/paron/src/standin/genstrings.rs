//! `genstrings`, which writes the `.strings` files for the texts that a program looks up.
//!
//! `fixtures/genstrings` has what the program of a Mac makes of some sources. It does not know the
//! languages: it takes each call that it finds, also in a comment, and in the arguments of a call it
//! takes the texts between quotes and skips the other words.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Result;
use std::path::PathBuf;

use crate::accents::decomposed;

const USAGE: &str = "Usage: genstrings [OPTION] file1.{m,c,cpp,swift} ... filen.{m,c,cpp,swift}

Options
 -h                       shows this message and exits.
 -s substring             substitute 'substring' for NSLocalizedString.
 -skipTable tablename     skip over the file for 'tablename'.
 -table tablename         only process certain tables.
 -noPositionalParameters  turns off positional parameter support.
 -u                       allow unicode characters.
 -q                       turns off multiple key/value pairs warning.
 -bigEndian               output generated with big endian byte order.
 -littleEndian            output generated with little endian byte order.
 -o dir                   place output files in 'dir'.
";

/// The exit statuses of a Mac.
const NO_INPUT: i32 = 66;
const NO_OUTPUT: i32 = 73;
const WRONG_USE: i32 = 64;

/// The ends of the names of the calls, with the arguments that each has after the key.
const CALLS: [(&str, &[Argument]); 4] = {
    use Argument::{Bundle, Comment, Table, Value};
    [
        ("", &[Comment]),
        ("FromTable", &[Table, Comment]),
        ("FromTableInBundle", &[Table, Bundle, Comment]),
        ("WithDefaultValue", &[Table, Bundle, Value, Comment]),
    ]
};

#[derive(Clone, Copy, PartialEq)]
enum Argument {
    Table,
    Bundle,
    Value,
    Comment,
}

impl Argument {
    /// The argument with this label in Swift.
    fn labelled(label: &str) -> Option<Self> {
        match label {
            "tableName" => Some(Self::Table),
            "bundle" => Some(Self::Bundle),
            "value" => Some(Self::Value),
            "comment" => Some(Self::Comment),
            _ => None,
        }
    }
}

struct Options {
    names: Vec<String>,
    only: Vec<String>,
    skipped: Vec<String>,
    has_positions: bool,
    is_quiet: bool,
    is_big_endian: bool,
    folder: PathBuf,
}

/// A text of a program. All parts have the backslashes of the source.
struct Entry {
    key: String,
    table: String,
    value: String,
    comment: String,
}

/// What a table has for a key.
struct Text {
    value: String,
    comments: BTreeSet<Sorted>,
}

pub(super) fn run(args: &[String]) -> Result<i32> {
    let mut options = Options {
        names: vec!["NSLocalizedString".into(), "CFCopyLocalizedString".into()],
        only: Vec::new(),
        skipped: Vec::new(),
        has_positions: true,
        is_quiet: false,
        is_big_endian: false,
        folder: PathBuf::from("."),
    };
    let mut files = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" => {
                println!("{USAGE}");
                return Ok(0);
            }
            "-s" => options.names.extend(args.next().cloned()),
            "-table" => options.only.extend(args.next().cloned()),
            "-skipTable" => options.skipped.extend(args.next().cloned()),
            "-o" => options.folder = args.next().map_or(PathBuf::from("."), PathBuf::from),
            "-noPositionalParameters" => options.has_positions = false,
            "-q" => options.is_quiet = true,
            "-bigEndian" => options.is_big_endian = true,
            // The other order of the bytes, and characters that are not ASCII, need no option.
            "-littleEndian" | "-u" => {}
            option if option.starts_with('-') => {
                eprintln!("genstrings: error: paron does not support the option {option}");
                return Ok(WRONG_USE);
            }
            file => files.push(file),
        }
    }
    if files.is_empty() {
        println!("{USAGE}");
        return Ok(WRONG_USE);
    }
    if !options.folder.is_dir() {
        let folder = options.folder.display();
        eprintln!("genstrings: error: couldn't connect to output directory {folder}");
        return Ok(NO_INPUT);
    }
    let mut tables: BTreeMap<String, BTreeMap<Sorted, Text>> = BTreeMap::new();
    for file in files {
        let Some(source) = fs::read(file).ok().and_then(decoded) else {
            eprintln!("genstrings: error: failed to read input file {file}");
            return Ok(NO_INPUT);
        };
        for (line, entry) in entries(&source, &options.names) {
            let entry = match entry {
                Ok(entry) => entry,
                Err(message) => {
                    eprintln!(
                        "genstrings: error: bad entry in file {file} (line = {line}): {message}."
                    );
                    continue;
                }
            };
            let value = match options.has_positions {
                true => with_positions(&entry.value),
                false => entry.value,
            };
            let texts = tables.entry(entry.table).or_default();
            let key = &entry.key;
            let text = texts.entry(Sorted::new(key)).or_insert_with(|| Text {
                value: value.clone(),
                comments: BTreeSet::new(),
            });
            if text.value != value {
                let kept = &text.value;
                eprintln!(
                    "Key \"{key}\" used with multiple values. Value \"{kept}\" kept. Value \"{value}\" ignored."
                );
            }
            if !entry.comment.is_empty() {
                text.comments.insert(Sorted::new(&entry.comment));
            }
        }
    }
    for (table, texts) in &tables {
        for (key, text) in texts {
            if text.comments.len() > 1 && !options.is_quiet {
                let comments = joined(&text.comments, "\" & \"");
                let key = &key.text;
                eprintln!(
                    "genstrings: warning: Key \"{key}\" used with multiple comments \"{comments}\""
                );
            }
        }
        if options.skipped.contains(table)
            || (!options.only.is_empty() && !options.only.contains(table))
        {
            continue;
        }
        let file = options.folder.join(format!("{table}.strings"));
        if fs::write(&file, contents(texts, options.is_big_endian)).is_err() {
            eprintln!("genstrings: error: cannot open output file {table}.strings");
            return Ok(NO_OUTPUT);
        }
    }
    Ok(0)
}

/// The text of a source in UTF-8. An old header can have a `©` of another encoding in it, and a Mac
/// goes on after that byte only.
fn decoded(source: Vec<u8>) -> Option<String> {
    let mut wrong = source.utf8_chunks().map(|it| it.invalid());
    let is_read = wrong.all(|it| it.is_empty() || it == [0xa9]);
    is_read.then(|| String::from_utf8_lossy(&source).into_owned())
}

fn joined(comments: &BTreeSet<Sorted>, between: &str) -> String {
    let comments: Vec<_> = comments.iter().map(|it| it.text.as_str()).collect();
    comments.join(between)
}

/// The file of a table, in UTF-16.
fn contents(texts: &BTreeMap<Sorted, Text>, is_big_endian: bool) -> Vec<u8> {
    let mut file = String::from("\u{feff}");
    for (key, text) in texts {
        let comment = match text.comments.is_empty() {
            true => "No comment provided by engineer.".to_string(),
            false => joined(&text.comments, "\n   "),
        };
        let (key, value) = (&key.text, &text.value);
        file += &format!("/* {comment} */\n\"{key}\" = \"{value}\";\n\n");
    }
    let units = file.encode_utf16();
    match is_big_endian {
        true => units.flat_map(u16::to_be_bytes).collect(),
        false => units.flat_map(u16::to_le_bytes).collect(),
    }
}

/// A text in the order of a Mac: capital letters are as small ones, and an accent comes after its
/// letter. Where a Mac sees no difference, its order changes, and here the characters decide.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Sorted {
    folded: String,
    text: String,
}

impl Sorted {
    fn new(text: &str) -> Self {
        let fold = |character: char| {
            let upper: String = character.to_uppercase().collect();
            // `ß` is `ss`.
            match upper.chars().count() {
                1 => character.to_lowercase().collect(),
                _ => upper.to_lowercase(),
            }
        };
        Self {
            folded: decomposed(text).chars().map(fold).collect(),
            text: text.to_string(),
        }
    }
}

/// The calls in a source with one of these names, each with its line.
fn entries<'a>(
    source: &'a str,
    names: &[String],
) -> impl Iterator<Item = (usize, std::result::Result<Entry, &'static str>)> + use<'a> {
    let mut calls = BTreeMap::new();
    for name in names {
        for (at, _) in source.match_indices(name.as_str()) {
            let is_start = !source[..at].ends_with(char::is_alphanumeric);
            let rest = &source[at + name.len()..];
            let end = rest.find(|it: char| !it.is_ascii_alphanumeric());
            let (kind, rest) = rest.split_at(end.unwrap_or(rest.len()));
            let call = CALLS.iter().find(|(end, _)| *end == kind);
            let arguments = rest.trim_start().strip_prefix('(');
            if let (true, Some((_, expected)), Some(arguments)) = (is_start, call, arguments) {
                calls.insert(at, (arguments, *expected));
            }
        }
    }
    let (mut line, mut last) = (1, 0);
    calls.into_iter().map(move |(at, (arguments, expected))| {
        line += source[last..at].matches('\n').count();
        last = at;
        (line, entry(arguments, expected))
    })
}

/// An argument of a call.
#[derive(Default)]
struct Found {
    label: Option<String>,
    /// The texts of the argument, joined.
    text: Option<String>,
    /// The first word that is not in quotes.
    word: String,
    /// Whether it has a `:` that does not end a label.
    has_colon: bool,
}

fn entry(source: &str, expected: &[Argument]) -> std::result::Result<Entry, &'static str> {
    const NOT_A_TEXT: &str = "Argument is not a literal string";
    let found = arguments(source).ok_or(NOT_A_TEXT)?;
    let has_labels = found.iter().skip(1).any(|it| it.label.is_some());
    if !has_labels && found.len() != expected.len() + 1 {
        return Err(NOT_A_TEXT);
    }
    let mut found = found.into_iter();
    let key = found.next().filter(|it| !it.has_colon);
    let key = key.and_then(|it| it.text);
    let key = key.filter(|it| !it.is_empty()).ok_or(NOT_A_TEXT)?;
    let (mut table, mut value, mut comment) = (None, None, None);
    for (at, argument) in found.enumerate() {
        let kind = match &argument.label {
            Some(label) => Argument::labelled(label),
            None => expected.get(at).copied(),
        };
        if argument.has_colon && kind != Some(Argument::Bundle) {
            return Err(NOT_A_TEXT);
        }
        match kind {
            Some(Argument::Table) => table = Some(argument),
            Some(Argument::Value) => value = argument.text,
            Some(Argument::Comment) => comment = Some(argument.text.unwrap_or_default()),
            Some(Argument::Bundle) | None => {}
        }
    }
    let table = match table {
        Some(it) if it.text.is_none() && !["nil", "NULL"].contains(&&*it.word) => {
            return Err("Table is not a literal string");
        }
        table => table.and_then(|it| it.text),
    };
    let table = table.filter(|it| !it.is_empty());
    let key = escaped(&key, "\\n");
    let value = value.filter(|it| !it.is_empty());
    let value = value.map_or_else(|| key.clone(), |it| escaped(&it, "\n"));
    Ok(Entry {
        value: with_unicode(&value),
        key: with_unicode(&key),
        table: table.unwrap_or_else(|| "Localizable".to_string()),
        comment: with_unicode(&comment.ok_or(NOT_A_TEXT)?),
    })
}

/// The arguments up to the end of the call. A comma always ends one, also in brackets.
/// A Mac takes no Swift call with `""""""` as its key, value, comment or table.
fn arguments(source: &str) -> Option<Vec<Found>> {
    let mut found = vec![Found::default()];
    let (mut depth, mut is_start, mut rest) = (0, true, source);
    while let Some(character) = rest.chars().next() {
        if rest.starts_with("\"\"\"\"\"\"") {
            return None;
        }
        let last = found.last_mut().expect("starts with one");
        if let Some((text, after)) = quoted(rest) {
            last.text.get_or_insert_default().push_str(&text);
            (rest, is_start) = (after, false);
            continue;
        }
        let end = rest.find(|it: char| !it.is_alphanumeric() && it != '_');
        let (word, after) = rest.split_at(end.unwrap_or(rest.len()));
        if !word.is_empty() {
            rest = after;
            if let (true, Some(after)) = (is_start, after.trim_start().strip_prefix(':')) {
                last.label = Some(word.to_string());
                rest = after;
            } else if last.word.is_empty() {
                last.word = word.to_string();
            }
            is_start = false;
            continue;
        }
        rest = &rest[character.len_utf8()..];
        match character {
            '(' => depth += 1,
            ')' if depth == 0 => return Some(found),
            ')' => depth -= 1,
            ',' => {
                // Swift lets a comma stand after the last one.
                if last.label.is_some() && rest.trim_start().starts_with(')') && depth == 0 {
                    return Some(found);
                }
                found.push(Found::default());
                is_start = true;
                continue;
            }
            ':' if last.label.is_none() => last.has_colon = true,
            _ => {}
        }
        is_start &= character.is_whitespace();
    }
    None
}

/// The text in the quotes that a source starts with, and what comes after them.
fn quoted(source: &str) -> Option<(String, &str)> {
    let rest = source.strip_prefix('"')?;
    if let Some(rest) = rest.strip_prefix("\"\"") {
        let (text, after) = rest.split_once("\"\"\"")?;
        return Some((lines(text), after));
    }
    // The brackets of a value in a text of Swift, `\(name("x"))`, can have quotes in them.
    let (mut is_escaped, mut depth) = (false, 0);
    let end = rest.find(|it| {
        let is_end = it == '"' && !is_escaped && depth == 0;
        match it {
            '(' if is_escaped || depth > 0 => depth += 1,
            ')' if depth > 0 => depth -= 1,
            _ => {}
        }
        is_escaped = it == '\\' && !is_escaped;
        is_end
    })?;
    Some((rest[..end].to_string(), &rest[end + 1..]))
}

/// The text of a Swift literal with more than one line, without the spaces before each line.
fn lines(text: &str) -> String {
    let mut lines: Vec<&str> = text.split('\n').collect();
    if lines.len() > 1
        && let Some(indent) = lines.pop_if(|last| last.trim().is_empty())
    {
        for line in &mut lines {
            *line = line.strip_prefix(indent).unwrap_or(line);
        }
        lines.remove(0);
    }
    lines.join("\n").replace("\\\n", "")
}

/// The text as it can be between quotes. A Mac leaves some quotes as they are, and then nothing
/// can read the file.
fn escaped(text: &str, end_of_line: &str) -> String {
    let (mut found, mut is_escaped) = (String::new(), false);
    for character in text.chars() {
        match character {
            '\n' if !is_escaped => found += end_of_line,
            '"' if !is_escaped => found += "\\\"",
            _ => found.push(character),
        }
        is_escaped = character == '\\' && !is_escaped;
    }
    found
}

/// The text with the characters that `\u00e9` and `\U0001F600` stand for.
fn with_unicode(text: &str) -> String {
    let (mut found, mut rest) = (String::new(), text);
    while let Some(at) = rest.find('\\') {
        found += &rest[..at];
        rest = &rest[at..];
        let length = match rest.as_bytes().get(1) {
            Some(b'u') => 6,
            Some(b'U') => 10,
            _ => 0,
        };
        let digits = rest.get(2..length);
        let number = digits.and_then(|it| u32::from_str_radix(it, 16).ok());
        if let Some(character) = number.and_then(char::from_u32) {
            found.push(character);
            rest = &rest[length..];
            continue;
        }
        if length > 0 {
            let sequence: String = rest.chars().take(6).collect();
            eprintln!("invalid unicode sequence: {sequence}");
        }
        // The backslash and the character after it.
        let end = rest.char_indices().nth(2).map_or(rest.len(), |(at, _)| at);
        found += &rest[..end];
        rest = &rest[end..];
    }
    found + rest
}

/// `%@ of %d` as `%1$@ of %2$d`, so that a translation can have them in another order. A text with
/// one such place stays.
fn with_positions(text: &str) -> String {
    let mut places = Vec::new();
    let mut at = 0;
    while let Some(next) = text[at..].find('%') {
        at += next + 1;
        if text[at..].starts_with('%') {
            at += 1;
            continue;
        }
        let digits = text[at..].bytes().take_while(u8::is_ascii_digit).count();
        let has_position = digits > 0 && text[at + digits..].starts_with('$');
        let end = at + digits + usize::from(has_position);
        places.push((at, end, has_position));
        at = end;
    }
    if places
        .iter()
        .filter(|(_, _, has_position)| !has_position)
        .count()
        < 2
    {
        return text.to_string();
    }
    let (mut found, mut last, mut position) = (String::new(), 0, 0);
    for (start, end, has_position) in places {
        found += &text[last..start];
        if !has_position {
            position += 1;
            found += &format!("{position}$");
        }
        last = end;
    }
    found + &text[last..]
}
