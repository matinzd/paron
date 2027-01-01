//! What is different between an app of `paron` and the same app of Xcode.
//!
//! The bytes of two builds are never the same, so each kind of file is compared by what it says:
//! the values of a property list or of JSON, the objects of a nib or a data model, the images of a
//! catalogue and what a program loads, exports and needs. `scripts/compare-with-xcode.sh` makes the apps. This needs a Mac.

mod known;
mod report;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use paron::formats::keyed_archive;
use paron::formats::plist::{Plist, parse_any};
use paron::formats::png::{self, Png};
use paron::ib::nib::{Nib, Value};

use known::Known;

/// One thing that is not the same.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Difference {
    /// The path in the app.
    file: String,
    text: String,
}

/// One app, built by both.
struct App {
    name: String,
    differences: Vec<Difference>,
    /// The two screens, as PNG files.
    screens: [Vec<u8>; 2],
}

/// Compare the apps in `folder`, and write `report.html` and `summary.md` there. An error when there
/// is a difference that nobody knew, or when a known one is gone. When only some of the apps are
/// here, a rule for all apps can be needed by another one.
pub fn run(folder: &Path, names: &[&str], has_all_examples: bool) -> Result<(), String> {
    let known = Known::read(include_str!("../known-differences.tsv"))?;
    let apps: Vec<App> = names
        .iter()
        .map(|name| compare(&folder.join(name), name))
        .collect::<Result<_, _>>()?;
    // The apps of others, which are compared by themselves.
    let others = files_of_apps()?;
    let checked = known.check(&apps, has_all_examples.then_some(&others));
    let summary = report::markdown(&apps, &checked);
    print!("{summary}");
    let page = report::html(&apps, &checked);
    for (name, text) in [("report.html", page), ("summary.md", summary)] {
        let path = folder.join(name);
        std::fs::write(&path, text).map_err(|error| format!("{}: {error}", path.display()))?;
    }
    if checked.is_as_expected() {
        Ok(())
    } else {
        Err("the apps are not as expected".to_string())
    }
}

/// The names of the files in the folder `real-apps`.
fn files_of_apps() -> Result<Vec<String>, String> {
    let folder = Path::new("real-apps");
    let failed = |error| format!("{}: {error}", folder.display());
    let files = std::fs::read_dir(folder).map_err(failed)?;
    let names = files.map(|file| {
        let path = file.map_err(failed)?.path();
        Ok(path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned())
    });
    names.collect()
}

fn compare(folder: &Path, name: &str) -> Result<App, String> {
    let bundle = |tool: &str| folder.join(tool).join(format!("{name}.app"));
    let (theirs, ours) = (bundle("xcode"), bundle("paron"));
    let screen = |tool: &str| read(&folder.join(format!("{tool}.png")));
    let screens = [screen("xcode")?, screen("paron")?];
    let mut differences = bundles(&theirs, &ours)?;
    let mut add = |text: String| {
        let file = String::new();
        differences.push(Difference { file, text });
    };
    let pictures = [png::decode(&screens[0])?, png::decode(&screens[1])?];
    if let Some(text) = compare_screens(&pictures[0], &pictures[1]) {
        add(text);
    } else if is_empty(&pictures[0]) {
        add("the app shows nothing".to_string());
    }
    if let Err(error) = tool("codesign", &["--verify", "--deep", "--strict"], &ours) {
        add(format!("the signature is not valid: {error}"));
    }
    Ok(App {
        name: name.to_string(),
        differences,
        screens,
    })
}

/// An error when the screen in a PNG file is still empty.
pub fn shows(picture: &Path) -> Result<(), String> {
    match is_empty(&png::decode(&read(picture)?)?) {
        true => Err(format!("{}: the screen is empty", picture.display())),
        false => Ok(()),
    }
}

/// Whether a screen has one colour, without the bar with the clock and the line at the bottom. An app
/// can have a text directly below the bar.
fn is_empty(screen: &Png) -> bool {
    let all = screen.pixels.len();
    let app = &screen.pixels[bar(screen)..all - all / 25];
    app.iter().all(|pixel| *pixel == app[0])
}

/// How many pixels the bar with the clock has.
fn bar(screen: &Png) -> usize {
    screen.pixels.len() / 14
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))
}

/// What a tool of Xcode prints about a file.
fn tool(name: &str, arguments: &[&str], file: &Path) -> Result<String, String> {
    let output = Command::new("xcrun")
        .arg(name)
        .args(arguments)
        .arg(file)
        .output()
        .map_err(|error| format!("xcrun {name}: {error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

fn files(folder: &Path, start: &Path, all: &mut BTreeSet<PathBuf>) -> Result<(), String> {
    let failed = |error| format!("{}: {error}", folder.display());
    for entry in std::fs::read_dir(folder).map_err(failed)? {
        let path = entry.map_err(failed)?.path();
        if path.is_dir() {
            files(&path, start, all)?;
        } else {
            all.extend(path.strip_prefix(start).map(Path::to_path_buf));
        }
    }
    Ok(())
}

/// Every difference between the files of two apps.
fn bundles(theirs: &Path, ours: &Path) -> Result<Vec<Difference>, String> {
    let list = |app: &Path| {
        let mut all = BTreeSet::new();
        files(app, app, &mut all).map(|()| all)
    };
    let (their_files, our_files) = (list(theirs)?, list(ours)?);
    let mut differences = Vec::new();
    for file in their_files.union(&our_files) {
        let texts = if !our_files.contains(file) {
            vec!["only Xcode has this file".to_string()]
        } else if !their_files.contains(file) {
            vec!["only Paron has this file".to_string()]
        } else {
            contents(&theirs.join(file), &ours.join(file))?
        };
        let file = file.display().to_string();
        differences.extend(texts.into_iter().map(|text| Difference {
            file: file.clone(),
            text,
        }));
    }
    Ok(differences)
}

/// The differences between two files with the same name.
fn contents(theirs: &Path, ours: &Path) -> Result<Vec<String>, String> {
    let (one, two) = (read(theirs)?, read(ours)?);
    if one == two {
        return Ok(Vec::new());
    }
    let name = ours.file_name().unwrap_or_default().to_string_lossy();
    let kind = ours.extension().unwrap_or_default().to_string_lossy();
    let property_list = |data: &[u8]| parse_any(data).map_err(|error| format!("{name}: {error}"));
    let facts = match (name.as_ref(), kind.as_ref()) {
        ("CodeResources", _) => [sealed(property_list(&one)?), sealed(property_list(&two)?)],
        (_, "appexpt" | "plist" | "strings" | "stringsdict" | "intentdefinition") => [
            values(&property_list(&one)?, ""),
            values(&property_list(&two)?, ""),
        ],
        (_, "actionsdata" | "packagedata" | "json") => [json(&one)?, json(&two)?],
        (_, "mom" | "cdm") => [archive(&one)?, archive(&two)?],
        (_, "nib") => [objects(&one)?, objects(&two)?],
        (_, "car") => [
            catalogue(&tool("assetutil", &["--info"], theirs)?)?,
            catalogue(&tool("assetutil", &["--info"], ours)?)?,
        ],
        // The other pictures are copies of files in the project.
        (name, "png") if name.contains("60x60@2x") || name.contains("76x76@2x~ipad") => {
            return Ok(compare_icons(&one, &two)?.into_iter().collect());
        }
        _ if is_program(&one) && is_program(&two) => [program(theirs)?, program(ours)?],
        _ => return Ok(vec!["the bytes are different".to_string()]),
    };
    Ok(compare_facts(&facts[0], &facts[1]))
}

/// The difference between two icons for the home screen that is not from rounding. A tool draws them.
fn compare_icons(theirs: &[u8], ours: &[u8]) -> Result<Option<String>, String> {
    const ROUNDING: u8 = 1;
    // The size, the depth and the kind of colours.
    if theirs.get(16..26) != ours.get(16..26) {
        return Ok(Some("the form of the picture is different".to_string()));
    }
    let (one, two) = (png::decode(theirs)?, png::decode(ours)?);
    if one.srgb != two.srgb {
        return Ok(Some("the colour space is different".to_string()));
    }
    // An almost transparent pixel has only a few levels, which are far apart in the file.
    let drawn = |[red, green, blue, alpha]: [u8; 4]| {
        let part = |it| ((u16::from(it) * u16::from(alpha) + 127) / 255) as u8;
        [part(red), part(green), part(blue), alpha]
    };
    let pixels = one.pixels.into_iter().zip(two.pixels);
    let most = pixels
        .flat_map(|(one, two)| std::iter::zip(drawn(one), drawn(two)))
        .map(|(one, two)| one.abs_diff(two))
        .max();
    let most = most.filter(|most| *most > ROUNDING);
    Ok(most.map(|most| format!("a pixel differs by {most} of 255")))
}

/// What is true about a file: a name, and its value.
type Facts = BTreeMap<String, String>;

fn compare_facts(theirs: &Facts, ours: &Facts) -> Vec<String> {
    let names: BTreeSet<&String> = theirs.keys().chain(ours.keys()).collect();
    let mut all = Vec::new();
    for name in names {
        all.extend(match (theirs.get(name), ours.get(name)) {
            (Some(one), None) => Some(format!("only Xcode: {name}{one}")),
            (None, Some(two)) => Some(format!("only Paron: {name}{two}")),
            (Some(one), Some(two)) if one != two => {
                let (one, two) = without_common(one, two);
                Some(format!("{name}: Xcode{one}, Paron{two}"))
            }
            _ => None,
        });
    }
    all
}

/// Two values without the parts that both have. An entry of a catalogue has many, in brackets.
fn without_common(one: &str, two: &str) -> (String, String) {
    let parts = |text: &str| -> Option<Vec<String>> {
        let list = text.strip_prefix(" (")?.strip_suffix(')')?;
        Some(list.split(", ").map(str::to_string).collect())
    };
    let (Some(ones), Some(twos)) = (parts(one), parts(two)) else {
        return (one.to_string(), two.to_string());
    };
    let rest = |all: &[String], others: &[String]| {
        let rest = all.iter().filter(|it| !others.contains(it));
        format!(" ({})", rest.cloned().collect::<Vec<_>>().join(", "))
    };
    (rest(&ones, &twos), rest(&twos, &ones))
}

/// The values of a property list, each with the keys that lead to it. The order of the keys has no
/// meaning, and a file for the simulator is binary or text.
fn values(value: &Plist, at: &str) -> Facts {
    let below = |key: &str| match at {
        "" => key.to_string(),
        _ => format!("{at} / {key}"),
    };
    match value {
        Plist::Dict(dict) if !dict.is_empty() => dict
            .entries()
            .iter()
            .flat_map(|(key, value)| values(value, &below(key)))
            .collect(),
        Plist::Array(items) if !items.is_empty() => items
            .iter()
            .enumerate()
            .flat_map(|(index, value)| values(value, &below(&index.to_string())))
            .collect(),
        Plist::Dict(_) => Facts::from([(at.to_string(), " = {}".to_string())]),
        Plist::Array(_) => Facts::from([(at.to_string(), " = ()".to_string())]),
        Plist::Bool(value) => Facts::from([(at.to_string(), format!(" = {value}"))]),
        Plist::String(text) => Facts::from([(at.to_string(), format!(" = {text:?}"))]),
        Plist::Scalar(_, text) => Facts::from([(at.to_string(), format!(" = {text}"))]),
    }
}

/// `appintentsmetadataprocessor` writes some lists in another order each time. This is how many values
/// of such a list belong together: in some, a key and its value follow each other.
fn size_without_order(at: &str) -> Option<usize> {
    match at.rsplit(" / ").next()? {
        "resolvableInputTypes" | "systemProtocols" => Some(1),
        "systemProtocolMetadata" | "systemProtocolMetadataV2" | "typeSpecificMetadata" => Some(2),
        _ => None,
    }
}

/// The values of JSON, each with the keys that lead to it.
fn json(data: &[u8]) -> Result<Facts, String> {
    fn add(value: &serde_json::Value, at: &str, facts: &mut Facts) {
        let below = |key: &str| match at {
            "" => key.to_string(),
            _ => format!("{at} / {key}"),
        };
        match value {
            serde_json::Value::Object(all) if !all.is_empty() => {
                for (key, value) in all {
                    add(value, &below(key), facts);
                }
            }
            serde_json::Value::Array(all) if let Some(size) = size_without_order(at) => {
                let all = all.chunks(size).map(|it| {
                    let it: Vec<_> = it.iter().map(ToString::to_string).collect();
                    it.join(": ")
                });
                let mut all: Vec<String> = all.collect();
                all.sort();
                facts.insert(at.to_string(), format!(" = {}", all.join(", ")));
            }
            serde_json::Value::Array(all) if !all.is_empty() => {
                for (index, value) in all.iter().enumerate() {
                    add(value, &below(&index.to_string()), facts);
                }
            }
            value => {
                facts.insert(at.to_string(), format!(" = {value}"));
            }
        }
    }
    let value = serde_json::from_slice(data).map_err(|error| error.to_string())?;
    let mut facts = Facts::new();
    add(&value, "", &mut facts);
    Ok(facts)
}

/// The objects of a Core Data model or a mapping model with their values.
fn archive(data: &[u8]) -> Result<Facts, String> {
    let archive = parse_any(data).map_err(|error| error.to_string())?;
    let values = keyed_archive::values(&archive)?.into_iter();
    Ok(values.map(|(way, it)| (way, format!(" = {it}"))).collect())
}

/// The files that a signature seals, and its rules. The hashes are the ones of other bytes.
fn sealed(resources: Plist) -> Facts {
    let mut facts = values(&resources, "");
    facts.retain(|name, _| {
        let last = name.rsplit(" / ").next().unwrap_or_default();
        !["hash", "hash2", "cdhash", "requirement"].contains(&last)
    });
    // Without its hash, a file in the first list has no value.
    if let Plist::Dict(resources) = &resources {
        for list in ["files", "files2"] {
            if let Some(Plist::Dict(files)) = resources.get(list) {
                facts.retain(|name, _| {
                    let file = name.strip_prefix(&format!("{list} / "));
                    file.is_none_or(|it| files.get(it).is_none())
                });
                let names = files.keys().into_iter();
                facts.extend(names.map(|it| (format!("{list} / {it}"), String::new())));
            }
        }
    }
    facts
}

/// The objects of a nib with their values. The order of the tables of names has no meaning.
fn objects(data: &[u8]) -> Result<Facts, String> {
    let nib = Nib::parse(data)?;
    let mut facts = Facts::new();
    for (index, object) in nib.objects.iter().enumerate() {
        let class = nib.class_of(object).unwrap_or("?");
        facts.insert(format!("object {index}"), format!(" is {class}"));
        for (place, attribute) in nib.attributes_of(object).iter().enumerate() {
            let key = nib.keys.get(attribute.key as usize);
            let key = key.map_or("?", String::as_str);
            let value = match &attribute.value {
                Value::Bytes(bytes) => String::from_utf8(bytes.clone())
                    .map_or_else(|_| format!("{bytes:02x?}"), |text| format!("{text:?}")),
                value => format!("{value:?}"),
            };
            // An array has the same key for each of its items.
            facts.insert(
                format!("object {index} {class}, value {place} {key}"),
                format!(" = {value}"),
            );
        }
    }
    Ok(facts)
}

/// What `assetutil --info` says about each image, colour and icon.
fn catalogue(info: &str) -> Result<Facts, String> {
    /// How the file was made, and how small it is. `docs/CAR.md` says what they mean.
    const MADE: [&str; 11] = [
        "AssetStorageVersion",
        "Authoring Tool",
        // The pictures of a symbol, which have entries of their own.
        "Available Sizes",
        "Compression",
        "CoreUIVersion",
        "DumpToolVersion",
        "Key Format",
        "NameIdentifier",
        "SHA1Digest",
        "SizeOnDisk",
        "Timestamp",
    ];
    const NAMES: [&str; 13] = [
        "AssetType",
        "Name",
        "RenditionName",
        "Idiom",
        "Scale",
        "Subtype",
        "Appearance",
        "Display Gamut",
        "Localization",
        "Glyph Weight",
        "Glyph Size",
        "SizeClass Horizontal",
        "SizeClass Vertical",
    ];
    let info: serde_json::Value =
        serde_json::from_str(info).map_err(|error| format!("the answer of assetutil: {error}"))?;
    let text = |value: &serde_json::Value| match value {
        serde_json::Value::String(text) => text.clone(),
        value => value.to_string(),
    };
    let mut facts = Facts::new();
    for entry in info.as_array().into_iter().flatten() {
        let Some(entry) = entry.as_object() else {
            continue;
        };
        let words = NAMES
            .iter()
            .filter_map(|name| match (*name, entry.get(*name)?) {
                ("Scale", scale) => Some(format!("{scale}x")),
                ("Subtype", subtype) => Some(format!("subtype {subtype}")),
                (_, value) => Some(text(value)),
            });
        let words: Vec<String> = words.collect();
        let mut name = match words.as_slice() {
            [] => "the catalogue".to_string(),
            words => words.join(" "),
        };
        // One image can be there in more than one form.
        while facts.contains_key(&name) {
            name += " again";
        }
        let values = entry
            .iter()
            .filter(|(key, _)| !MADE.contains(&key.as_str()) && !NAMES.contains(&key.as_str()));
        let values: Vec<String> = values
            .map(|(key, value)| format!("{key} {}", text(value)))
            .collect();
        facts.insert(name, format!(" ({})", values.join(", ")));
    }
    Ok(facts)
}

fn is_program(data: &[u8]) -> bool {
    // One for more than one processor starts with a list of them.
    data.starts_with(&0xfeed_facf_u32.to_le_bytes())
        || data.starts_with(&0xcafe_babe_u32.to_be_bytes())
}

/// What the system reads in a program before it runs, and the names that other programs see. The
/// code itself is not compared: another linker puts it in other places.
fn program(file: &Path) -> Result<Facts, String> {
    let mut facts = Facts::new();
    let header = tool("otool", &["-hv"], file)?;
    let words: Vec<&str> = header
        .lines()
        .last()
        .unwrap_or_default()
        .split_whitespace()
        .collect();
    // The magic number, the processor, its kind and "caps". Then the type, two sizes and the flags.
    if let [_, processor, _, _, kind, _, _, flags @ ..] = words.as_slice() {
        facts.insert("processor".to_string(), format!(" {processor}"));
        facts.insert("type".to_string(), format!(" {kind}"));
        facts.extend(flags.iter().map(|it| (format!("flag {it}"), String::new())));
    }
    for line in tool("vtool", &["-show-build"], file)?.lines() {
        if let Some((name @ ("platform" | "minos" | "sdk"), value)) = line.trim().split_once(' ') {
            facts.insert(name.to_string(), format!(" {}", value.trim()));
        }
    }
    // The other lines have the path of the file, one for each processor.
    let libraries = tool("otool", &["-L"], file)?;
    for line in libraries.lines().filter(|it| it.starts_with('\t')) {
        // `<path> (compatibility version 1.0.0, current version 2.0.0, weak)`
        let (path, versions) = line.trim().split_once(" (").unwrap_or((line.trim(), ""));
        facts.insert(format!("loads {path}"), format!(" ({versions}"));
    }
    for line in tool("otool", &["-l"], file)?.lines() {
        if let Some(folder) = line.trim().strip_prefix("path ") {
            let folder = folder.split(" (offset").next().unwrap_or_default();
            facts.insert(format!("looks for libraries in {folder}"), String::new());
        }
    }
    for (option, what) in [("-gUj", "exports"), ("-uj", "needs")] {
        for name in tool("nm", &[option], file)?.lines() {
            facts.insert(format!("{what} {name}"), String::new());
        }
    }
    let data = read(file)?;
    for entitlements in property_lists(&data) {
        facts.extend(values(&entitlements, "entitlements"));
    }
    Ok(facts)
}

/// The property lists in a program. For the simulator, the entitlements are in one of its sections.
fn property_lists(data: &[u8]) -> Vec<Plist> {
    const END: &[u8] = b"</plist>";
    let mut all = Vec::new();
    let mut rest = data;
    while let Some(end) = rest.windows(END.len()).position(|it| it == END) {
        let (list, after) = rest.split_at(end + END.len());
        // The last start before the end, because a program can have the same text for another use.
        let start = list.windows(5).rposition(|it| it == b"<?xml");
        all.extend(start.and_then(|start| parse_any(&list[start..]).ok()));
        rest = after;
    }
    all
}

/// Nobody sees such a step. The panels of glass in Bark have some, and the shadows in Fresh have
/// steps of 3 in some runs.
const NOISE: u8 = 4;

fn is_same(one: [u8; 4], two: [u8; 4]) -> bool {
    std::iter::zip(one, two).all(|(a, b)| a.abs_diff(b) <= NOISE)
}

/// `None` when two screens look the same, without the bar with the clock. The system draws that, and
/// the simulator sometimes draws a black area around the camera too.
fn compare_screens(theirs: &Png, ours: &Png) -> Option<String> {
    if (theirs.width, theirs.height) != (ours.width, ours.height) {
        return Some("the screens have another size".to_string());
    }
    let all = ours.pixels.len();
    let pairs = theirs.pixels.iter().zip(&ours.pixels).skip(bar(ours));
    let count = pairs.filter(|(one, two)| !is_same(**one, **two)).count();
    (count > 0).then(|| format!("{count} of {all} pixels of the screen are different"))
}

/// Whether an app of `paron` shows the same as the one of Xcode, from pictures of several starts of
/// each.
pub fn screens(theirs: &[&str], ours: &[&str]) -> Result<String, String> {
    let pictures = |files: &[&str]| -> Result<Vec<Png>, String> {
        files
            .iter()
            .map(|file| png::decode(&read(Path::new(file))?))
            .collect()
    };
    Ok(compare_starts(pictures(theirs)?, pictures(ours)?))
}

/// A part of the screen that is not the same each time that the app of Xcode starts, such as an
/// animation or the time, says nothing about `paron`. It is counted by itself, for a person to look at.
/// An empty picture says nothing either: the app was not ready.
fn compare_starts(mut theirs: Vec<Png>, mut ours: Vec<Png>) -> String {
    theirs.retain(|it| !is_empty(it));
    ours.retain(|it| !is_empty(it));
    let (Some(first), false) = (theirs.first(), ours.is_empty()) else {
        let tool = if theirs.is_empty() { "Xcode" } else { "Paron" };
        return format!("not compared: the app of {tool} shows nothing");
    };
    let is_other_size = |it: &Png| (it.width, it.height) != (first.width, first.height);
    if theirs.iter().chain(&ours).any(is_other_size) {
        return "different: the screens have another size".to_string();
    }
    let is_pair = |one| ours.iter().any(|two| compare_screens(one, two).is_none());
    if theirs.iter().any(is_pair) {
        return "same".to_string();
    }
    let (mut different, mut changing) = (0, 0);
    let mut rows = None;
    for at in bar(first)..first.pixels.len() {
        let is_found = |one: &Png| {
            ours.iter()
                .any(|two| is_same(one.pixels[at], two.pixels[at]))
        };
        if theirs.iter().any(is_found) {
            continue;
        }
        let is_steady = |one: &Png| {
            theirs
                .iter()
                .all(|two| is_same(one.pixels[at], two.pixels[at]))
        };
        if theirs.iter().all(is_steady) {
            different += 1;
            let row = at / first.width as usize;
            rows = Some((rows.map_or(row, |(top, _)| top), row));
        } else {
            changing += 1;
        }
    }
    let changes =
        format!("{changing} pixels not compared: they change between the starts of Xcode's app");
    match rows {
        Some((top, bottom)) => {
            format!("different: {different} pixels, in the rows {top} to {bottom}; {changes}")
        }
        None => format!("no steady difference; {changes}"),
    }
}

#[cfg(test)]
mod tests;
