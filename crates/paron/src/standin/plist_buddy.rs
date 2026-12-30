//! `PlistBuddy`, which a script calls to read and to change a property list.
//!
//! `fixtures/PlistBuddy` has what the program of a Mac answers. Some things are different here. A
//! dictionary is printed in the order of its keys, where a Mac has an order of its own. A date is
//! printed in UTC, and can't be set. The commands `ls` and `cd` are missing.

use std::fs;
use std::io::{BufRead, Result, Write};
use std::path::Path;

use crate::formats::plist::{Plist, PlistDict, Scalar, parse_any, parse_strings};
use crate::formats::xmlplist::{bytes_of_data, data_of_bytes, to_xml};

const USAGE: &str = r#"Usage: PlistBuddy [-cxlh] <file.plist>
    -c "<command>" execute command, otherwise run in interactive mode
    -x output will be in the form of an xml plist where appropriate
    -l if the path to <file.plist> contains symbolic links, they will
       not be followed.
    -h print the complete help info, with command guide
"#;

const HELP: &str = include_str!("plist_buddy_help.txt");

/// Why a command is not done.
enum Failure {
    Error(String),
    /// Said in the output, with the exit status of a success.
    Ignored(&'static str),
}

type Done = std::result::Result<(), Failure>;

fn error<T>(text: impl Into<String>) -> std::result::Result<T, Failure> {
    Err(Failure::Error(text.into()))
}

const OPEN_QUOTES: &str = "Parse Error: Unclosed Quotes";

/// The names of the commands. What follows one can come without a space, as in `Print:Name`.
const NAMES: [&str; 15] = [
    "add", "bye", "clear", "copy", "delete", "exit", "help", "import", "merge", "print", "quit",
    "revert", "save", "set", "?",
];

enum Command {
    /// The place, an empty value of the type, and the text of the value.
    Add(Entry, Plist, String),
    Clear(Plist),
    Copy(Entry, Entry),
    Delete(Entry),
    Exit,
    Help,
    Import(Entry, String),
    Merge(String, Entry),
    /// Something that a Mac says and does not do, but saves the file.
    Nothing,
    Print(Entry),
    Revert,
    Save,
    Set(Entry, String),
}

impl Command {
    /// Read a command. The error is for the output.
    fn new(command: &str) -> std::result::Result<Self, String> {
        let start = |name: &&&str| {
            let start = command.get(..name.len());
            start.is_some_and(|it| it.eq_ignore_ascii_case(name))
        };
        let Some(name) = NAMES.iter().find(start) else {
            return Err("Unrecognized Command".to_string());
        };
        let rest = command[name.len()..].trim_start();
        let word = |text, needs: &str| {
            let word = unquoted(text, false).map(|(word, rest)| (word, rest.trim_start()));
            word.ok_or_else(|| format!("{OPEN_QUOTES}\n{needs}"))
        };
        Ok(match *name {
            "add" => {
                let (entry, rest) = word(rest, "Entry Required for Add Command")?;
                let (kind, rest) = word(rest, "Type Required for Add Command")?;
                let value = value_of_type(&kind);
                let value = value.ok_or_else(|| format!("Unrecognized Type: {kind}"))?;
                let Some((content, _)) = unquoted(rest, true) else {
                    println!("{OPEN_QUOTES}");
                    return Ok(match is_container(&value) {
                        true => Self::Add(Entry::new(entry), value, String::new()),
                        false => Self::Nothing,
                    });
                };
                Self::Add(Entry::new(entry), value, without_backslashes(&content))
            }
            "clear" => {
                let kind = unquoted(rest, false).map(|(kind, _)| without_backslashes(&kind));
                let value = kind.as_deref().and_then(value_of_type);
                Self::Clear(value.unwrap_or_else(|| {
                    match kind {
                        Some(kind) => println!("Unrecognized Type: {kind}"),
                        None => println!("{OPEN_QUOTES}"),
                    }
                    Plist::from(Vec::<(String, Plist)>::new())
                }))
            }
            "copy" => {
                let (from, rest) = word(rest, "Entry Required for Copy Command")?;
                let (to, _) = word(rest, "Two Entries Required for Copy Command")?;
                Self::Copy(Entry::new(from), Entry::new(to))
            }
            "delete" => {
                let (entry, _) = word(rest, "Entry Required for Delete Command")?;
                Self::Delete(Entry::new(entry))
            }
            "import" => {
                let (entry, rest) = word(rest, "Entry Required for Import Command")?;
                let (file, _) = word(rest, "File required for Import Command")?;
                Self::Import(Entry::new(entry), without_backslashes(&file))
            }
            "merge" => {
                let (file, rest) = word(rest, "File required for Merge Command")?;
                let (entry, _) = word(rest, "Entry Required for Merge Command")?;
                Self::Merge(without_backslashes(&file), Entry::new(entry))
            }
            "print" => {
                let (entry, _) = word(rest, "Entry Required for Print Command")?;
                Self::Print(Entry::new(entry))
            }
            "set" => {
                let (entry, rest) = word(rest, "Entry Required for Set Command")?;
                let value = unquoted(rest, true);
                let value = value
                    .ok_or_else(|| format!("{OPEN_QUOTES}\nValue Required for Set Command"))?;
                Self::Set(Entry::new(entry), without_backslashes(&value.0))
            }
            "revert" => Self::Revert,
            "save" => Self::Save,
            "help" | "?" => Self::Help,
            _ => Self::Exit,
        })
    }
}

pub(super) fn run(args: &[String]) -> Result<i32> {
    let (mut commands, mut files) = (Vec::new(), Vec::new());
    let (mut is_xml, mut keeps_links) = (false, false);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-c" => commands.extend(args.next()),
            "-x" => is_xml = true,
            "-l" => keeps_links = true,
            "-h" | "--help" => {
                print!("{HELP}");
                return Ok(1);
            }
            _ => files.push(arg),
        }
    }
    let file = match files[..] {
        [] => {
            println!("{USAGE}");
            return Ok(1);
        }
        [file] => Path::new(file),
        _ => {
            println!("Invalid Arguments\n");
            return Ok(1);
        }
    };
    if keeps_links && file.is_symlink() {
        eprintln!("Error Reading File: {} is a symbolic link", file.display());
        return Ok(1);
    }
    let Some(root) = open(file) else {
        eprintln!("Error Reading File: {}", file.display());
        return Ok(1);
    };
    let mut buddy = Buddy {
        file,
        root,
        is_xml,
        is_changed: false,
    };
    let mut status = 0;
    if commands.is_empty() {
        let mut input = std::io::stdin().lock();
        loop {
            print!("Command: ");
            std::io::stdout().flush()?;
            let mut line = String::new();
            input.read_line(&mut line)?;
            // Without the end of a line, it is no command.
            let Some(line) = line.strip_suffix('\n') else {
                return Ok(status);
            };
            match Command::new(line) {
                _ if line.is_empty() => {}
                Ok(Command::Exit) => return Ok(status),
                Ok(command) => status |= buddy.execute(command),
                Err(text) => println!("{text}"),
            }
        }
    }
    // With one that is wrong, a Mac does none of them.
    let mut known = Vec::new();
    for command in commands {
        match Command::new(command) {
            Ok(command) => known.push(command),
            Err(text) => {
                println!("{text}");
                return Ok(1);
            }
        }
    }
    for command in known {
        status |= buddy.execute(command);
    }
    if buddy.is_changed {
        buddy.save();
    }
    Ok(status)
}

/// The property list of a file, or an empty one for a file that is not there.
fn open(file: &Path) -> Option<Plist> {
    if !file.exists() {
        println!("File Doesn't Exist, Will Create: {}", file.display());
        return Some(Plist::from(Vec::<(String, Plist)>::new()));
    }
    read(file)
}

/// The property list of a file. Says why there is none.
fn read(file: &Path) -> Option<Plist> {
    let bytes = match fs::read(file) {
        Ok(bytes) => bytes,
        Err(error) => {
            let name = file.display();
            eprintln!("Error Opening File: {name} [{}]", reason(&error));
            return None;
        }
    };
    parse_any(&bytes)
        .or_else(|error| {
            // A `.strings` file has no braces.
            let text = std::str::from_utf8(&bytes).ok();
            let texts = text.and_then(|it| parse_strings(it).ok());
            let texts = texts.filter(|it| !it.is_empty()).ok_or(error)?;
            let texts = texts.into_iter().map(|(key, text)| (key, text.into()));
            Ok(Plist::from(texts.collect::<Vec<_>>()))
        })
        .map_err(|error: String| eprintln!("{error}"))
        .ok()
}

/// The message of the system, without the number that Rust puts after it.
fn reason(error: &std::io::Error) -> String {
    let text = error.to_string();
    let end = text.find(" (os error").unwrap_or(text.len());
    text[..end].to_string()
}

/// The text without quotes, and what comes after it. Each quote opens or closes, also one of the
/// other kind. This stops at a space outside of quotes, unless it takes the `whole` text. There is
/// none if a quote is still open at the end.
fn unquoted(text: &str, whole: bool) -> Option<(String, &str)> {
    let (mut found, mut is_quoted) = (String::new(), false);
    let mut characters = text.char_indices();
    while let Some((at, character)) = characters.next() {
        match character {
            '\'' | '"' => is_quoted = !is_quoted,
            '\\' => {
                found.push('\\');
                found.extend(characters.next().map(|(_, next)| next));
            }
            _ if character.is_whitespace() && !is_quoted && !whole => {
                return Some((found, &text[at..]));
            }
            _ => found.push(character),
        }
    }
    (!is_quoted).then_some((found, ""))
}

fn without_backslashes(text: &str) -> String {
    let mut found = String::new();
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        match character {
            '\\' => found.extend(characters.next().map(|next| match next {
                'n' => '\n',
                't' => '\t',
                other => other,
            })),
            _ => found.push(character),
        }
    }
    found
}

/// The place of a value, such as `:List:0`.
struct Entry {
    /// As the command has it, for a message.
    text: String,
    /// The keys and indexes on the way. The last one can be empty, for a new value at the end.
    parts: Vec<String>,
}

impl Entry {
    fn new(text: String) -> Self {
        let mut parts = vec![String::new()];
        let mut characters = text.chars();
        while let Some(character) = characters.next() {
            let last = parts.last_mut().expect("starts with one");
            match character {
                ':' if last.is_empty() => {}
                ':' => parts.push(String::new()),
                '\\' => {
                    last.push('\\');
                    last.extend(characters.next());
                }
                _ => last.push(character),
            }
        }
        let parts = parts.iter().map(|it| without_backslashes(it)).collect();
        Self { text, parts }
    }

    /// The value at this place.
    fn find<'a>(&self, root: &'a mut Plist) -> Option<&'a mut Plist> {
        let (last, above) = self.parts.split_last()?;
        let last = Some(last).filter(|it| !it.is_empty());
        let mut value = root;
        for part in above.iter().chain(last) {
            value = child(value, part)?;
        }
        Some(value)
    }

    /// Put a new value at this place, with the dictionaries on the way that are not there.
    fn insert(&self, root: &mut Plist, value: Plist, command: &str) -> Done {
        let failure = || {
            let text = &self.text;
            Failure::Error(format!("{command}: Can't Add Entry, \"{text}\", to Parent"))
        };
        let Some((last, above)) = self.parts.split_last() else {
            return Err(failure());
        };
        let mut parent = root;
        for part in above {
            parent = match child(parent, part) {
                Some(_) => child(parent, part),
                None => add(parent, part, Plist::from(Vec::<(String, Plist)>::new())),
            }
            .ok_or_else(failure)?;
        }
        add(parent, last, value).map(|_| ()).ok_or_else(failure)
    }
}

/// The number at the start of a text, or 0.
fn number(text: &str) -> i64 {
    let text = text.trim_start();
    let (sign, digits) = match text.strip_prefix('-') {
        Some(digits) => (-1, digits),
        None => (1, text.strip_prefix('+').unwrap_or(text)),
    };
    let digits = digits.chars().map_while(|it| it.to_digit(10));
    digits.fold(0_i64, |number, digit| {
        let digit = i64::from(digit) * sign;
        number.saturating_mul(10).saturating_add(digit)
    })
}

/// Each text is an index: `a` is 0.
fn index(part: &str) -> Option<usize> {
    usize::try_from(number(part)).ok()
}

fn child<'a>(parent: &'a mut Plist, part: &str) -> Option<&'a mut Plist> {
    match parent {
        Plist::Dict(dict) => {
            let mut entries = dict.entries_mut().iter_mut();
            entries.find(|(key, _)| key == part).map(|(_, it)| it)
        }
        Plist::Array(items) => items.get_mut(index(part)?),
        _ => None,
    }
}

/// Put a new value in a container, and return it there.
fn add<'a>(parent: &'a mut Plist, part: &str, value: Plist) -> Option<&'a mut Plist> {
    match parent {
        Plist::Dict(dict) => dict.insert(part, value),
        Plist::Array(items) => {
            let end = items.len();
            let at = if part.is_empty() {
                end
            } else {
                index(part)?.min(end)
            };
            items.insert(at, value);
            return items.get_mut(at);
        }
        _ => return None,
    }
    child(parent, part)
}

/// An empty value of a type.
fn value_of_type(name: &str) -> Option<Plist> {
    let scalar = |kind, text: &str| Plist::Scalar(kind, text.to_string());
    Some(match name.to_ascii_lowercase().as_str() {
        "string" => Plist::from(""),
        "array" => Plist::Array(Vec::new()),
        "dict" => Plist::from(Vec::<(String, Plist)>::new()),
        "bool" => Plist::Bool(false),
        "real" => scalar(Scalar::Real, "0"),
        "integer" => scalar(Scalar::Integer, "0"),
        "data" => data_of_bytes(&[]),
        "date" => scalar(Scalar::Date, ""),
        _ => return None,
    })
}

/// Give a value another content, and keep its type. Without one, it is empty.
fn change(value: &mut Plist, content: &[u8]) -> Done {
    let Ok(text) = std::str::from_utf8(content) else {
        *value = match value {
            Plist::Scalar(Scalar::Data, _) => data_of_bytes(content),
            _ => return error("the new value is not a text"),
        };
        return Ok(());
    };
    let starts_with_number = || {
        let digits = text.trim_start().trim_start_matches(['+', '-']);
        text.is_empty() || digits.starts_with(|it: char| it.is_ascii_digit())
    };
    match value {
        Plist::String(old) => *old = text.to_string(),
        Plist::Bool(old) => {
            *old = ["true", "yes", "1"].contains(&&*text.to_ascii_lowercase());
        }
        Plist::Scalar(Scalar::Integer, old) if starts_with_number() => {
            *old = number(text).to_string();
        }
        Plist::Scalar(Scalar::Integer, _) => {
            return Err(Failure::Ignored("Unrecognized Integer Format"));
        }
        Plist::Scalar(Scalar::Real, old) => match real(text) {
            Some(number) => *old = number.to_string(),
            None => return Err(Failure::Ignored("Unrecognized Real Format")),
        },
        Plist::Scalar(Scalar::Data, _) => *value = data_of_bytes(content),
        Plist::Scalar(Scalar::Date, _) => {
            return error("a date can't be set, because paron does not support it");
        }
        Plist::Dict(_) | Plist::Array(_) => unreachable!("the callers refuse a container"),
    }
    Ok(())
}

/// The number at the start of a text. A Mac reads it with 32 bits.
fn real(text: &str) -> Option<f64> {
    if text.is_empty() {
        return Some(0.0);
    }
    let text = text.trim_start();
    let ends = (1..=text.len())
        .rev()
        .filter(|it| text.is_char_boundary(*it));
    let number = ends
        .into_iter()
        .find_map(|end| text[..end].parse::<f32>().ok());
    number.map(f64::from)
}

fn is_container(value: &Plist) -> bool {
    matches!(value, Plist::Dict(_) | Plist::Array(_))
}

fn type_name(value: &Plist) -> &'static str {
    match value {
        Plist::Dict(_) => "dict",
        Plist::Array(_) => "array",
        Plist::String(_) => "string",
        Plist::Bool(_) => "bool",
        Plist::Scalar(Scalar::Integer, _) => "integer",
        Plist::Scalar(Scalar::Real, _) => "real",
        Plist::Scalar(Scalar::Date, _) => "date",
        Plist::Scalar(Scalar::Data, _) => "data",
    }
}

struct Buddy<'a> {
    file: &'a Path,
    root: Plist,
    is_xml: bool,
    /// Whether a command ran since the last `Revert` that can change the property list.
    is_changed: bool,
}

impl Buddy<'_> {
    /// Do what a command says, and return its exit status.
    fn execute(&mut self, command: Command) -> i32 {
        self.is_changed = match command {
            Command::Exit | Command::Help | Command::Print(_) => self.is_changed,
            Command::Revert => false,
            _ => true,
        };
        let done = match command {
            Command::Add(entry, value, text) => self.add(&entry, value, &text),
            Command::Clear(value) => {
                println!("Initializing Plist...");
                self.root = value;
                Ok(())
            }
            Command::Copy(from, to) => self.copy(&from, &to),
            Command::Delete(entry) => self.delete(&entry),
            Command::Exit | Command::Nothing => Ok(()),
            Command::Help => {
                print!("{HELP}");
                Ok(())
            }
            Command::Import(entry, file) => self.import(&entry, &file),
            Command::Merge(file, entry) => self.merge(&file, &entry),
            Command::Print(entry) => self.print(&entry),
            Command::Revert => {
                println!("Reverting to last saved state...");
                if let Some(root) = open(self.file) {
                    self.root = root;
                }
                Ok(())
            }
            Command::Save => {
                println!("Saving...");
                self.save();
                Ok(())
            }
            Command::Set(entry, text) => self.set(&entry, &text),
        };
        match done {
            Ok(()) => 0,
            Err(Failure::Ignored(text)) => {
                println!("{text}");
                0
            }
            Err(Failure::Error(text)) => {
                eprintln!("{text}");
                1
            }
        }
    }

    /// A file that can't be written is no failure on a Mac either, but it is said.
    fn save(&self) {
        if let Err(error) = fs::write(self.file, to_xml(&in_order(&self.root))) {
            let file = self.file.display();
            eprintln!("Error Opening Destination: {file} [{}]", reason(&error));
        }
    }

    fn print(&mut self, entry: &Entry) -> Done {
        let Some(value) = entry.find(&mut self.root) else {
            let text = &entry.text;
            return error(format!("Print: Entry, \"{text}\", Does Not Exist"));
        };
        let value = in_order(value);
        let mut text = Vec::new();
        if self.is_xml {
            text.extend(to_xml(&value).into_bytes());
        } else {
            write_value(&mut text, &value, 0);
            text.push(b'\n');
        }
        let written = std::io::stdout().write_all(&text);
        written.or_else(|it| error(reason(&it)))
    }

    fn set(&mut self, entry: &Entry, content: &str) -> Done {
        let is_in_value = entry.parts.last().is_some_and(String::is_empty);
        let Some(value) = entry.find(&mut self.root) else {
            let text = &entry.text;
            return error(format!("Set: Entry, \"{text}\", Does Not Exist"));
        };
        if is_container(value) {
            return error("Set: Cannot Perform Set On Containers");
        }
        if is_in_value {
            return error("Set: Internal Error Occurred");
        }
        change(value, content.as_bytes())
    }

    fn add(&mut self, entry: &Entry, mut value: Plist, content: &str) -> Done {
        let is_new = entry.parts.last().is_some_and(String::is_empty);
        if !is_new && !self.is_in_list(entry) && entry.find(&mut self.root).is_some() {
            let text = &entry.text;
            return error(format!("Add: \"{text}\" Entry Already Exists"));
        }
        if !is_container(&value) {
            change(&mut value, content.as_bytes())?;
        }
        entry.insert(&mut self.root, value, "Add")
    }

    /// Whether the place is in an array, where a new value moves the others.
    fn is_in_list(&mut self, entry: &Entry) -> bool {
        let above = entry.parts.len() - 1;
        let mut above = entry.parts[..above].iter();
        let list = above.try_fold(&mut self.root, |value, part| child(value, part));
        matches!(list, Some(Plist::Array(_)))
    }

    fn copy(&mut self, from: &Entry, to: &Entry) -> Done {
        let Some(value) = from.find(&mut self.root).cloned() else {
            let text = &from.text;
            return error(format!("Copy: Entry, \"{text}\", Does Not Exist"));
        };
        let is_new = to.parts.last().is_some_and(String::is_empty);
        if !is_new && !self.is_in_list(to) && to.find(&mut self.root).is_some() {
            let text = &to.text;
            return error(format!("Copy: \"{text}\" Entry Already Exists"));
        }
        to.insert(&mut self.root, value, "Copy")
    }

    fn delete(&mut self, entry: &Entry) -> Done {
        if entry.parts == [""] {
            return Err(Failure::Ignored(
                "Working Container has become Invalid.  Setting to :",
            ));
        }
        if entry.find(&mut self.root).is_none() {
            let text = &entry.text;
            return error(format!("Delete: Entry, \"{text}\", Does Not Exist"));
        }
        let (last, above) = entry.parts.split_last().expect("has one part");
        let mut above = above.iter();
        match above.try_fold(&mut self.root, |value, part| child(value, part)) {
            Some(Plist::Dict(dict)) => dict.entries_mut().retain(|(key, _)| key != last),
            Some(Plist::Array(items)) => {
                if let Some(at) = index(last).filter(|it| *it < items.len()) {
                    items.remove(at);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn merge(&mut self, file: &str, entry: &Entry) -> Done {
        let Some(new) = read(Path::new(file)) else {
            return error(format!("Merge: Error Reading File: {file}"));
        };
        let Some(old) = entry.find(&mut self.root) else {
            let text = &entry.text;
            return error(format!("Merge: \"{text}\" Entry Does Not Exist"));
        };
        let types = (type_name(&new), type_name(old));
        match (old, new) {
            (Plist::Dict(old), Plist::Dict(mut new)) => {
                for (key, value) in std::mem::take(new.entries_mut()) {
                    match old.get(&key) {
                        Some(_) => println!("Duplicate Entry Was Skipped: {key}"),
                        None => old.insert(&key, value),
                    }
                }
                Ok(())
            }
            (Plist::Array(old), Plist::Array(new)) => {
                old.extend(new);
                Ok(())
            }
            (old, _) if !is_container(old) => error("Merge: Specified Entry Must Be a Container"),
            _ => error(format!(
                "Merge: Can't Add {} Entries to {}",
                types.0, types.1
            )),
        }
    }

    fn import(&mut self, entry: &Entry, file: &str) -> Done {
        let old = entry.find(&mut self.root);
        if old.as_ref().is_some_and(|it| is_container(it)) {
            return error("Import: Specified Entry Must Not Be a Container");
        }
        let content = fs::read(file).or_else(|it| {
            let reason = reason(&it);
            error(format!(
                "Error Opening File: {file} [{reason}]\nImport: Error Reading File: {file}"
            ))
        })?;
        match old {
            Some(old) => change(old, &content),
            None => entry.insert(&mut self.root, data_of_bytes(&content), "Import"),
        }
    }
}

/// The value as a Mac writes it: a dictionary in the order of its keys, and each number in one form.
fn in_order(value: &Plist) -> Plist {
    match value {
        Plist::Dict(dict) => {
            let entries = dict.entries().iter();
            let mut entries: Vec<_> = entries
                .map(|(key, value)| (key.clone(), in_order(value)))
                .collect();
            entries.sort_by(|(one, _), (other, _)| one.cmp(other));
            Plist::Dict(PlistDict::from_entries(entries))
        }
        Plist::Array(items) => Plist::Array(items.iter().map(in_order).collect()),
        Plist::Scalar(Scalar::Real, text) => {
            let text = text.parse().map_or_else(|_| text.clone(), text_of_real);
            Plist::Scalar(Scalar::Real, text)
        }
        Plist::Scalar(Scalar::Integer, text) => {
            let hex = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X"));
            let number = hex.and_then(|it| u64::from_str_radix(it, 16).ok());
            let text = number.map_or_else(|| text.clone(), |it| it.to_string());
            Plist::Scalar(Scalar::Integer, text)
        }
        other => other.clone(),
    }
}

/// A number with 17 digits and without the zeros at its end, as `%.17g` of C writes it.
fn text_of_real(number: f64) -> String {
    if number == 0.0 {
        return "0.0".to_string();
    }
    if !number.is_finite() {
        return number.to_string().to_lowercase();
    }
    let text = format!("{number:.16e}");
    let (digits, exponent) = text.split_once('e').expect("has an exponent");
    let exponent: i32 = exponent.parse().expect("is a number");
    let without_zeros = |text: &str| match text.contains('.') {
        true => text.trim_end_matches('0').trim_end_matches('.').to_string(),
        false => text.to_string(),
    };
    if (-4..17).contains(&exponent) {
        let places = usize::try_from(16 - exponent).expect("is not negative");
        return without_zeros(&format!("{number:.places$}"));
    }
    let sign = if exponent < 0 { '-' } else { '+' };
    format!("{}e{sign}{:02}", without_zeros(digits), exponent.abs())
}

/// The value as `Print` shows it.
fn write_value(out: &mut Vec<u8>, value: &Plist, depth: usize) {
    let pad = "    ".repeat(depth);
    match value {
        Plist::Dict(dict) => {
            out.extend(b"Dict {\n");
            for (key, value) in dict.entries() {
                out.extend(format!("{pad}    {key} = ").into_bytes());
                write_value(out, value, depth + 1);
                out.push(b'\n');
            }
            out.extend(format!("{pad}}}").into_bytes());
        }
        Plist::Array(items) => {
            out.extend(b"Array {\n");
            for item in items {
                out.extend(format!("{pad}    ").into_bytes());
                write_value(out, item, depth + 1);
                out.push(b'\n');
            }
            out.extend(format!("{pad}}}").into_bytes());
        }
        Plist::Bool(value) => out.extend(value.to_string().into_bytes()),
        Plist::Scalar(Scalar::Data, text) => out.extend(bytes_of_data(text)),
        Plist::Scalar(Scalar::Real, text) => match text.parse::<f32>() {
            Ok(number) => out.extend(format!("{:.6}", f64::from(number)).to_lowercase().bytes()),
            Err(_) => out.extend(text.bytes()),
        },
        Plist::Scalar(Scalar::Date, text) => out.extend(text_of_date(text).into_bytes()),
        Plist::String(text) | Plist::Scalar(Scalar::Integer, text) => out.extend(text.bytes()),
    }
}

/// `2026-01-05T00:00:09Z` as `Mon Jan 05 00:00:09 UTC 2026`.
fn text_of_date(text: &str) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    /// How many days of the week each month starts after January, with March as the first month.
    const STARTS: [usize; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let parts = || {
        let (date, time) = text.strip_suffix('Z')?.split_once('T')?;
        let mut numbers = date.split('-').map(|it| it.parse::<usize>().ok());
        let (year, month, day) = (numbers.next()??, numbers.next()??, numbers.next()??);
        let at = month.checked_sub(1)?;
        let before = year.checked_sub(usize::from(month < 3))?;
        let weekday = before + before / 4 - before / 100 + before / 400 + STARTS.get(at)? + day;
        let (weekday, month) = (DAYS[weekday % 7], MONTHS[at]);
        Some(format!("{weekday} {month} {day:02} {time} UTC {year}"))
    };
    parts().unwrap_or_else(|| text.to_string())
}
