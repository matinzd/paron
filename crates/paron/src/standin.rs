//! The tools of Xcode that Swift Build calls.
//!
//! paron takes the place of a tool when it is started by its name: `paron tools <folder>` makes
//! a folder of them. It knows the calls that Swift Build makes, and stops at any other option.

mod binaries;
mod duplicates;
mod extensions;
mod genstrings;
mod intents;
mod loading;
mod plist_buddy;
pub mod signing;

pub(crate) use binaries::{LLVM_TOOLS, llvm_folders};
pub(crate) use intents::{APP_INTENTS, imports_app_intents};

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::fs;
use std::io::{Error, ErrorKind, Result};
use std::path::{Path, PathBuf};

use crate::assets::catalog::{self, AppIcon, Compiled};
use crate::assets::launch;
use crate::assets::stickers;
use crate::assets::symbols;
use crate::assets::texture_atlas;
use crate::core_data;
use crate::formats::plist::{self, Plist, PlistDict};
use crate::formats::xmlplist::to_xml;
use crate::ib::storyboard;
use crate::intent_definition;
use crate::ios::IosSdk;
use crate::package::{
    EMPTY_LAUNCH_SCREEN, compile_storyboard, compiled_counterpart, copy_tree, custom_fonts,
    is_launch_storyboard, kind_of, write_empty_launch_screen,
};

/// The version of the tools in Xcode 27.2, whose output paron is compared with. Swift Build
/// chooses some options by it.
const VERSION: (&str, &str) = ("25408", "27.2");

/// The option of `ibtool` that names the fonts of a document in the `Info.plist` of the app.
const AUTO_FONTS: &str = "--auto-activate-custom-fonts";

/// Options without a value.
const FLAGS: &[&str] = &[
    "--errors",
    "--warnings",
    "--notices",
    AUTO_FONTS,
    "--compress-pngs",
    "--link",
    "--version",
    "--print-asset-tag-combinations",
    "--dry-run",
    "--reference-external-strings-file",
    "--include-sticker-content",
    "--include-all-app-icons",
];

/// Options with a value.
const VALUES: &[&str] = &[
    "--accent-color",
    "--alternate-app-icon",
    "--app-icon",
    "--bundle-identifier",
    "--companion-strings-file",
    "--compilation-directory",
    "--compile",
    "--development-region",
    "--enable-on-demand-resources",
    "--export-dependency-info",
    // The device that runs the app. The files are then for all of them.
    "--filter-for-device-model",
    "--filter-for-device-os-version",
    "--minimum-deployment-target",
    "--module",
    "--format",
    "--generate-asset-symbol-backwards-deployment-support",
    "--generate-asset-symbol-errors",
    "--generate-asset-symbol-framework-support",
    "--generate-asset-symbol-index",
    "--generate-asset-symbol-warnings",
    "--generate-objc-asset-symbols",
    "--generate-swift-asset-symbol-extensions",
    "--generate-swift-asset-symbols",
    "-l",
    "--language",
    "--launch-image",
    "--output-directory",
    "--output-format",
    "--output-partial-info-plist",
    "--platform",
    "--product-type",
    // It is the one that the app is built with, whose values are in this program.
    "--sdk",
    // Text or binary: the system reads both.
    "--serialization-format",
    "--standalone-icon-behavior",
    "--sticker-pack-identifier-prefix",
    "--sticker-pack-strings-file",
    "--stickers-icon-role",
    "--target-device",
    "--widget-background-color",
];

/// What the setting `TOOLCHAINS` calls the toolchain that [`install`] writes. Swift Build has
/// other settings for one whose name starts with `org.swift`.
pub const TOOLCHAIN: &str = "paron.tools";

/// The version of that toolchain, without a part such as `-alpha.1`. Swift Build reads only
/// numbers, and does not use a toolchain with another version.
const TOOLCHAIN_VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION_MAJOR"),
    ".",
    env!("CARGO_PKG_VERSION_MINOR"),
    ".",
    env!("CARGO_PKG_VERSION_PATCH")
);

/// The name of the tool that a program name stands for.
pub fn tool(program: &str) -> Option<&'static str> {
    let name = Path::new(program).file_name()?;
    all_tools().find(|tool| name == *tool)
}

fn all_tools() -> impl Iterator<Item = &'static str> {
    let resources = [
        "ibtool",
        "actool",
        "momc",
        "mapc",
        "intentbuilderc",
        "xcstringstool",
        "TextureAtlas",
        "xcodebuild",
        "PlistBuddy",
        "genstrings",
    ];
    let binaries = binaries::TOOLS.iter().chain(binaries::COMPILERS);
    resources.into_iter().chain(binaries.copied())
}

/// The tools that a script can call by their names.
pub(crate) fn tools_for_scripts() -> impl Iterator<Item = &'static str> {
    all_tools().filter(|it| !binaries::COMPILERS.contains(it))
}

/// `paron tools <folder>`: write `Paron.xctoolchain` into `folder`, where this program has the
/// name of every tool.
///
/// Swift Build reads the toolchains in the folder that `EXTERNAL_TOOLCHAINS_DIR` names, and the
/// setting `TOOLCHAINS` puts one before the others. On the `PATH` the tools would come after
/// the ones of Linux in `/usr/bin`, such as `strip`.
pub fn install(folder: &Path) -> Result<()> {
    let program = std::env::current_exe()?;
    let toolchain = folder.join("Paron.xctoolchain");
    // Swift Build must not take these for the compilers of the build. It also looks in
    // `usr/libexec`. It calls `cc` for an `Info.plist` and not to compile, so that one is in both
    // folders.
    let compilers = binaries::COMPILERS.iter().map(|it| ("usr/compilers", *it));
    let others = tools_for_scripts().chain(["cc"]).map(|it| ("usr/bin", it));
    for (folder, tool) in compilers.chain(others) {
        let folder = toolchain.join(folder);
        fs::create_dir_all(&folder)?;
        let target = folder.join(tool);
        match fs::remove_file(&target) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        // Swift Build follows a symbolic link before it starts a tool, which loses the name.
        // A hard link keeps it, but can't go to another disk.
        fs::hard_link(&program, &target).or_else(|_| fs::copy(&program, &target).map(|_| ()))?;
    }
    // Here `xcodebuild` finds it without a variable. A script of Expo starts it without any. It is
    // not in `usr/lib`: with that folder, Swift Build looks there for the libraries of Swift.
    let engine = toolchain.join("usr").join(crate::swift_build::LINK);
    match fs::remove_file(&engine) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    if let Ok(found) = crate::swift_build::find() {
        crate::package::symlink(&fs::canonicalize(found)?, &engine)?;
    }
    let text = |key: &str, value: &str| (key.to_string(), Plist::String(value.to_string()));
    let info = PlistDict::from_entries(vec![
        text("DisplayName", "Paron"),
        text("Identifier", TOOLCHAIN),
        text("Version", TOOLCHAIN_VERSION),
    ]);
    fs::write(toolchain.join("Info.plist"), to_xml(&Plist::Dict(info)))
}

/// Do what the tool does, and return the exit status.
pub fn run_cli(tool: &str, args: &[String]) -> i32 {
    let done = if binaries::TOOLS.contains(&tool) {
        binaries::run(tool, args)
    } else if binaries::COMPILERS.contains(&tool) {
        binaries::compile(tool, args)
    } else if tool == "xcodebuild" {
        Ok(xcodebuild(args))
    } else if tool == "PlistBuddy" {
        plist_buddy::run(args)
    } else if tool == "genstrings" {
        genstrings::run(args)
    } else if tool == "momc" {
        data_model(args).map(|()| 0)
    } else if tool == "mapc" {
        mapping_model(args).map(|()| 0)
    } else if tool == "intentbuilderc" {
        intent_definition(args).map(|()| 0)
    } else if tool == "TextureAtlas" {
        texture_atlas(args).map(|()| 0)
    } else {
        let done = Call::parse(args).and_then(|call| match tool {
            "ibtool" => interface(&call),
            "xcstringstool" => strings(&call),
            _ => assets(&call),
        });
        done.map(|()| 0)
    };
    match done {
        Ok(status) => status,
        Err(error) => {
            // The form in which Swift Build finds an error in the output.
            eprintln!("error: {tool}: {error}");
            1
        }
    }
}

/// `xcodebuild` as a script calls it. Scripts read the version of Xcode from it, so the answer is the
/// one where the SDK comes from.
fn xcodebuild(args: &[String]) -> i32 {
    if args == ["-version"] {
        let sdk = match IosSdk::discover(None) {
            Ok(None) => IosSdk::discover_simulator(None),
            found => found,
        };
        let sdk = match sdk {
            Ok(sdk) => sdk,
            Err(error) => {
                eprintln!("xcodebuild: error: {error}");
                return 70;
            }
        };
        let Some(xcode) = sdk.and_then(|it| it.xcode) else {
            eprintln!(
                "xcodebuild: error: there is no SDK that says from which Xcode it is. An SDK from \
                 an older version of paron does not: make it again with `paron sdk pack` on a Mac"
            );
            return 70;
        };
        println!("Xcode {}\nBuild version {}", xcode.version, xcode.build);
        return 0;
    }
    crate::xcodebuild::run(args)
}

#[derive(Default)]
struct Call<'a> {
    flags: Vec<&'a str>,
    values: BTreeMap<&'a str, Vec<&'a str>>,
    inputs: Vec<&'a Path>,
}

impl<'a> Call<'a> {
    fn parse(args: &'a [String]) -> Result<Self> {
        let mut call = Self::default();
        let mut args = args.iter().map(String::as_str);
        while let Some(arg) = args.next() {
            if FLAGS.contains(&arg) {
                call.flags.push(arg);
            } else if VALUES.contains(&arg) {
                let value = args
                    .next()
                    .ok_or_else(|| refused(format!("{arg} has no value")))?;
                call.values.entry(arg).or_default().push(value);
            } else if arg.starts_with(COMPILED_OPTION) {
                // Only there to make the command another one.
            } else if arg.starts_with('-') {
                return Err(refused(format!("the option {arg} is not supported")));
            } else {
                call.inputs.push(Path::new(arg));
            }
        }
        Ok(call)
    }

    fn has(&self, flag: &str) -> bool {
        self.flags.contains(&flag)
    }

    fn value(&self, name: &str) -> Option<&'a str> {
        self.values.get(name)?.last().copied()
    }

    /// An option that is `YES` or `NO`.
    fn switch(&self, name: &str) -> Result<Option<bool>> {
        match self.value(name) {
            None => Ok(None),
            Some("YES") => Ok(Some(true)),
            Some("NO") => Ok(Some(false)),
            Some(other) => Err(refused(format!("{name} {other} is not supported"))),
        }
    }

    fn write_dependencies(&self, inputs: &[&Path], outputs: &[PathBuf]) -> Result<()> {
        match self.value("--export-dependency-info") {
            Some(path) => fs::write(
                path,
                dependencies(&format!("actool-{}", VERSION.0), inputs, outputs),
            ),
            None => Ok(()),
        }
    }

    fn write_info(&self, info: PlistDict) -> Result<()> {
        match self.value("--output-partial-info-plist") {
            Some(path) => fs::write(path, to_xml(&Plist::Dict(info))),
            None => Ok(()),
        }
    }
}

/// An option that only these `ibtool` and `actool` have. Swift Build calls the tool again when the command
/// changes, and does not know the files that a Mac compiled.
const COMPILED_OPTION: &str = "--paron-compiled=";

/// The option that changes with the files or folders in `compiled`.
pub fn compiled_option(compiled: &BTreeSet<PathBuf>) -> Result<String> {
    let mut all = Vec::new();
    let mut waiting: Vec<PathBuf> = compiled.iter().rev().cloned().collect();
    while let Some(path) = waiting.pop() {
        all.extend(path.to_string_lossy().bytes());
        all.extend([0, u8::from(path.is_dir())]);
        if path.is_dir() {
            let entries = fs::read_dir(&path)?.map(|it| Ok(it?.path()));
            let mut entries = entries.collect::<Result<Vec<_>>>()?;
            entries.sort();
            waiting.extend(entries);
        } else {
            all.extend(crate::sign::sha256(&fs::read(&path)?));
        }
    }
    let hash = crate::sign::sha256(&all);
    let hash: String = hash[..8].iter().map(|it| format!("{it:02x}")).collect();
    Ok(format!("{COMPILED_OPTION}{hash}"))
}

fn refused(message: String) -> Error {
    Error::new(ErrorKind::Unsupported, message)
}

fn print_answer(key: &str, value: Plist) {
    let answer = PlistDict::from_entries(vec![(key.to_string(), value)]);
    print!("{}", to_xml(&Plist::Dict(answer)));
}

fn print_version(tool: &str) {
    let text = |key: &str, value: &str| (key.to_string(), Plist::String(value.to_string()));
    let version = PlistDict::from_entries(vec![
        text("bundle-version", VERSION.0),
        text("short-bundle-version", VERSION.1),
    ]);
    print_answer(&format!("com.apple.{tool}.version"), Plist::Dict(version));
}

/// `ibtool`: compile an interface file, or put compiled storyboards into the app.
fn interface(call: &Call<'_>) -> Result<()> {
    if call.has("--version") {
        print_version("ibtool");
        return Ok(());
    }
    if call.has("--link") {
        let [app, storyboards @ ..] = call.inputs.as_slice() else {
            return Err(refused("--link has no folder".to_string()));
        };
        for storyboard in storyboards {
            link(storyboard, app)?;
        }
        return Ok(());
    }
    let minimum_os = call.value("--minimum-deployment-target");
    if let Some(warning) = storyboard::target_warning(minimum_os) {
        eprintln!("warning: {warning}");
    }
    if call.inputs.is_empty() {
        return Err(refused("there is nothing to compile".to_string()));
    }
    let texts = translations(call)?;
    let mut fonts: Vec<String> = Vec::new();
    for input in &call.inputs {
        let output = match (
            call.value("--compile"),
            call.value("--compilation-directory"),
        ) {
            (Some(file), _) => PathBuf::from(file),
            (None, Some(folder)) => {
                let name = input.with_extension("storyboardc");
                Path::new(folder).join(name.file_name().unwrap_or_default())
            }
            (None, None) => return Err(refused("there is no place for the output".to_string())),
        };
        // A Mac made this one from the same document, with everything in it.
        let real = fs::read_link(input).unwrap_or_else(|_| input.to_path_buf());
        let compiled = compiled_counterpart(input).or_else(|| compiled_counterpart(&real));
        if call.has(AUTO_FONTS) {
            let named = match custom_fonts(input) {
                Err(error) if compiled.is_some() => {
                    let input = input.display();
                    eprintln!("{input}: warning: the app does not get its list of fonts: {error}");
                    Vec::new()
                }
                named => named?,
            };
            for font in named {
                if !fonts.contains(&font) {
                    fonts.push(font);
                }
            }
        }
        if let Some(compiled) = compiled {
            if output.is_dir() {
                fs::remove_dir_all(&output)?;
            }
            if compiled.is_dir() {
                copy_tree(&compiled, &output)?;
            } else {
                fs::copy(&compiled, &output)?;
            }
            write_translations(&texts, &output)?;
            continue;
        }
        let options = storyboard::Options {
            module: call.value("--module"),
            is_base: call.has("--reference-external-strings-file"),
            minimum_os,
        };
        match compile_storyboard(input, &output, options) {
            Err(error) if error.kind() == ErrorKind::Unsupported && is_launch_storyboard(input) => {
                eprintln!("warning: {error}: {EMPTY_LAUNCH_SCREEN}");
                write_empty_launch_screen(&output, minimum_os)?;
            }
            done => done?,
        }
        write_translations(&texts, &output)?;
    }
    // The launch storyboard and the like are named by settings, not by the document.
    let mut info = PlistDict::from_entries(Vec::new());
    if !fonts.is_empty() {
        let fonts = fonts.into_iter().map(Plist::String).collect();
        info.insert("UIAppFonts", Plist::Array(fonts));
    }
    call.write_info(info)
}

/// The `.strings` files with the texts of a document, by language. The last one counts.
fn translations<'a>(call: &Call<'a>) -> Result<BTreeMap<&'a str, &'a str>> {
    let texts = call.values.get("--companion-strings-file");
    let texts = texts.into_iter().flatten().map(|it| {
        it.split_once(':')
            .filter(|(language, path)| !language.is_empty() && !path.is_empty())
            .ok_or_else(|| {
                refused(format!(
                    "--companion-strings-file needs language:path, not {it}"
                ))
            })
    });
    texts.collect()
}

/// The file in a compiled storyboard that says where its translations are. It is not for the app.
const TRANSLATIONS: &str = "StringsFiles.plist";

/// Put the translations of a document beside the folder `Base.lproj` that it is in. Those of a
/// storyboard have to wait for the folder of the app, which only [`link`] knows.
fn write_translations(texts: &BTreeMap<&str, &str>, output: &Path) -> Result<()> {
    if texts.is_empty() {
        return Ok(());
    }
    if output.extension().is_some_and(|it| it == "storyboardc") {
        let texts = texts.iter();
        let texts =
            texts.map(|(language, path)| (language.to_string(), Plist::String(path.to_string())));
        let texts = Plist::Dict(PlistDict::from_entries(texts.collect()));
        return fs::write(output.join(TRANSLATIONS), to_xml(&texts));
    }
    let base = output.parent().filter(|it| it.ends_with("Base.lproj"));
    let Some(folder) = base.and_then(Path::parent) else {
        return Err(refused(format!(
            "{}: only a document in Base.lproj can have texts in other files",
            output.display()
        )));
    };
    for (language, path) in texts {
        copy_translation(path, folder, language, &output.with_extension("strings"))?;
    }
    Ok(())
}

/// Copy a translation into the folder of its language, with the name of the file `named`.
fn copy_translation(path: &str, app: &Path, language: &str, named: &Path) -> Result<()> {
    let folder = app.join(format!("{language}.lproj"));
    fs::create_dir_all(&folder)?;
    let copy = folder.join(named.file_name().unwrap_or_default());
    // A copy of a file that is read-only is read-only too, and can't be written again.
    match fs::remove_file(&copy) {
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    fs::copy(path, copy).map_err(|error| Error::new(error.kind(), format!("{path}: {error}")))?;
    Ok(())
}

/// Copy a compiled storyboard into the app, below its language when it has one.
fn link(storyboard: &Path, app: &Path) -> Result<()> {
    // Its name is the folder that is replaced.
    if storyboard.extension().is_none_or(|it| it != "storyboardc") {
        let message = format!("{} is not a compiled storyboard", storyboard.display());
        return Err(refused(message));
    }
    let files = fs::read_dir(storyboard)?;
    let mut target = app.to_path_buf();
    let language = storyboard
        .parent()
        .filter(|it| it.extension().is_some_and(|it| it == "lproj"));
    target.extend(language.and_then(Path::file_name));
    target.extend(storyboard.file_name());
    if target.exists() {
        fs::remove_dir_all(&target)?;
    }
    fs::create_dir_all(&target)?;
    for file in files {
        let file = file?;
        if file.file_name() != TRANSLATIONS {
            fs::copy(file.path(), target.join(file.file_name()))?;
            continue;
        }
        let Plist::Dict(texts) = plist::parse_any(&fs::read(file.path())?).map_err(refused)? else {
            return Err(refused(format!(
                "{} is no dictionary",
                file.path().display()
            )));
        };
        for (language, path) in texts.entries() {
            let path = path.as_str_value().unwrap_or_default();
            copy_translation(path, app, language, Path::new(path))?;
        }
    }
    Ok(())
}

/// `intentbuilderc compile` puts a definition into the app, and `generate` writes its code.
fn intent_definition(args: &[String]) -> Result<()> {
    let [action, args @ ..] = args else {
        return Err(refused("it needs compile or generate".to_string()));
    };
    let mut is_dry_run = false;
    let (mut source, mut output, mut language) = (None, None, None);
    let mut options = intent_definition::Options::default();
    let mut args = args.iter().map(String::as_str);
    while let Some(arg) = args.next() {
        if arg == "-dryRun" {
            is_dry_run = true;
            continue;
        }
        let missing = || refused(format!("{arg} has no value"));
        let value = args.next().ok_or_else(missing)?;
        match arg {
            "-input" => source = Some(Path::new(value)),
            "-output" => output = Some(Path::new(value)),
            "-language" => language = Some(value),
            "-classPrefix" => options.class_prefix = value,
            // Xcode's tool also writes public code for `private`.
            "-visibility" => options.is_internal = value == "project",
            // The code is the same for each.
            "-swiftVersion" | "-moduleName" => {}
            _ => return Err(refused(format!("the option {arg} is not supported"))),
        }
    }
    let (Some(source), Some(output)) = (source, output) else {
        return Err(refused("it needs -input and -output".to_string()));
    };
    match (action.as_str(), language) {
        ("compile", _) => intent_definition::compile(source, output, options.class_prefix),
        ("generate", Some("Swift")) => {
            let files = intent_definition::generate(source, options)?;
            if !is_dry_run {
                fs::create_dir_all(output)?;
            }
            for (name, code) in files {
                let file = output.join(name);
                if is_dry_run {
                    println!("{}", file.display());
                } else {
                    fs::write(file, code)?;
                }
            }
            Ok(())
        }
        ("generate", Some(other)) => Err(refused(format!(
            "{}: the classes of an intent definition can only be written in Swift, not in {other}. \
             The build setting INTENTS_CODEGEN_LANGUAGE chooses the language",
            source.display()
        ))),
        ("generate", None) => Err(refused("it needs -language".to_string())),
        (other, _) => Err(refused(format!("{other} is not supported"))),
    }
}

/// `momc <options> <model> <output>`: compile a data model, or with `--action generate` write the
/// code of its classes into the folder.
fn data_model(args: &[String]) -> Result<()> {
    let mut quiet = core_data::Quiet::default();
    let (mut module, mut action, mut is_dry_run) = ("", "compile", false);
    let mut targets = Vec::new();
    let mut paths = Vec::new();
    let mut args = args.iter().map(String::as_str);
    while let Some(arg) = args.next() {
        let mut value = || {
            let missing = || refused(format!("{arg} has no value"));
            args.next().ok_or_else(missing)
        };
        match arg {
            "--no-warnings" => quiet.all = true,
            "--no-inverse-relationship-warnings" => quiet.inverse_relationships = true,
            "--no-delete-rule-warnings" => quiet.delete_rules = true,
            // There are no such messages here, and none has the number of a category.
            "--no-max-property-count-warnings"
            | "--suppress-inverse-transient-error"
            | "--print-diagnostic-categories" => {}
            "--dry-run" => is_dry_run = true,
            "--module" => module = value()?,
            "--action" => action = value()?,
            // Neither the archive nor the code depends on these.
            "--sdkroot" | "--swift-version" => {
                value()?;
            }
            _ if arg.starts_with("--sdkroot=") || arg.starts_with("--swift-version=") => {}
            _ if arg.starts_with("--") && arg.contains('=') => {
                return Err(refused(format!(
                    "Xcode's tool ignores the value of {arg}, so write it after a space"
                )));
            }
            _ if arg.starts_with("--") && arg.ends_with("-deployment-target") => {
                targets.push((arg, value()?));
            }
            _ if arg.starts_with('-') => {
                return Err(refused(format!("the option {arg} is not supported")));
            }
            _ => paths.push(Path::new(arg)),
        }
    }
    let [source, output] = paths[..] else {
        return Err(refused(
            "it needs a model and a place for the output".to_string(),
        ));
    };
    match action {
        // Xcode's tool has a dry run only for the code.
        "compile" => {
            for warning in core_data::compile(source, output, module, quiet)? {
                eprintln!("{warning}");
            }
            Ok(())
        }
        "generate" => {
            let has_identifiable =
                !targets.is_empty() && targets.iter().all(|it| has_identifiable(it.0, it.1));
            for (name, code) in core_data::generate(source, module, has_identifiable)? {
                let file = output.join(name);
                if is_dry_run {
                    println!("{}", file.display());
                    continue;
                }
                fs::create_dir_all(output)?;
                fs::write(file, code)?;
            }
            Ok(())
        }
        _ => Err(refused(format!("the action {action} is not supported"))),
    }
}

/// `mapc <options> <mapping model> <output>`: compile a mapping model of Core Data.
fn mapping_model(args: &[String]) -> Result<()> {
    let mut paths = Vec::new();
    let mut args = args.iter().map(String::as_str);
    while let Some(arg) = args.next() {
        match arg {
            // There are no warnings.
            "--mapc-no-warnings" => {}
            // The result does not depend on these.
            _ if arg == "--sdkroot"
                || arg == "--module"
                || (arg.starts_with("--") && arg.ends_with("-deployment-target")) =>
            {
                let missing = || refused(format!("{arg} has no value"));
                args.next().ok_or_else(missing)?;
            }
            _ if arg.starts_with('-') => {
                return Err(refused(format!("the option {arg} is not supported")));
            }
            _ => paths.push(Path::new(arg)),
        }
    }
    let [source, output] = paths[..] else {
        return Err(refused(
            "it needs a mapping model and a place for the output".to_string(),
        ));
    };
    core_data::compile_mapping(source, output)
}

/// Whether the first system of an option such as `--iphoneos-deployment-target` has the protocol
/// `Identifiable`.
fn has_identifiable(option: &str, version: &str) -> bool {
    let least = match option.trim_start_matches('-').split('-').next() {
        Some("macosx") => [10, 15],
        Some("watchos" | "watchsimulator") => [6, 0],
        Some("iphoneos" | "iphonesimulator" | "appletvos" | "appletvsimulator") => [13, 0],
        _ => return true,
    };
    let mut numbers = version.split('.').map(|it| it.parse().unwrap_or(0));
    let mut next = || numbers.next().unwrap_or(0);
    [next(), next()] >= least
}

/// `TextureAtlas <options> <atlas> <folder>`: compile a `.atlas` into the folder.
fn texture_atlas(args: &[String]) -> Result<()> {
    let is_option = |arg: &&String| arg.starts_with('-');
    let (options, files): (Vec<&String>, Vec<&String>) = args.iter().partition(is_option);
    let [source, folder] = files.as_slice() else {
        return Err(refused(format!("this call is not supported: {args:?}")));
    };
    let mut shows_warnings = true;
    let [mut longest, largest] = texture_atlas::SIZES;
    for option in options {
        match option.as_str() {
            "-g" => shows_warnings = false,
            // Swift Build gives an option and its value in one argument.
            "-s 2" => longest = largest,
            format if format.starts_with("-f ") => {
                return Err(refused(
                    "only the TEXTURE_ATLAS_FORMAT RGBA8888_PNG is supported".to_string(),
                ));
            }
            _ => return Err(refused(format!("the option {option} is not supported"))),
        }
    }
    let atlas = texture_atlas::compile(Path::new(source), longest)
        .map_err(|error| Error::new(ErrorKind::InvalidData, format!("{source}: {error}")))?;
    for warning in atlas.warnings.iter().filter(|_| shows_warnings) {
        eprintln!("{source}: warning: {warning}");
    }
    let folder = Path::new(folder).join(atlas.folder);
    // It can have more pictures from the last time.
    if folder.is_dir() {
        fs::remove_dir_all(&folder)?;
    }
    fs::create_dir_all(&folder)?;
    for (name, contents) in atlas.files {
        fs::write(folder.join(name), contents)?;
    }
    Ok(())
}

/// `xcstringstool compile`: make the `.strings` files of a string catalogue, or say which
/// ones there would be.
fn strings(call: &Call<'_>) -> Result<()> {
    let ([command, input], Some(folder)) =
        (call.inputs.as_slice(), call.value("--output-directory"))
    else {
        return Err(refused("this call is not supported".to_string()));
    };
    match command.to_str() {
        Some("compile") => {}
        Some("generate-symbols") => return text_symbols(call, input, Path::new(folder)),
        _ => return Err(refused(format!("{} is not supported", command.display()))),
    }
    if let Some(format) = call
        .value("--format")
        .filter(|it| *it != "stringsAndStringsdict")
    {
        return Err(refused(format!("the format {format} is not supported")));
    }
    // Swift Build has the short name.
    let languages = ["-l", "--language"].map(|name| call.values.get(name));
    let languages: Vec<&str> = languages.into_iter().flatten().flatten().copied().collect();
    let text = fs::read_to_string(input)?;
    let table = input.file_stem().unwrap_or_default().to_string_lossy();
    let compiled = crate::xcstrings::compile(&text, &table, &languages)
        .map_err(|error| Error::new(ErrorKind::InvalidData, error))?;
    // The dry run comes first, and would say them twice.
    if !call.has("--dry-run") {
        for warning in &compiled.warnings {
            eprintln!("{}: warning: {warning}", input.display());
        }
    }
    for file in compiled.files {
        let target = Path::new(folder).join(&file.path);
        if call.has("--dry-run") {
            println!("{}", target.display());
            continue;
        }
        fs::create_dir_all(target.parent().unwrap_or(Path::new(folder)))?;
        fs::write(&target, file.contents)?;
    }
    Ok(())
}

/// `xcstringstool generate-symbols`: write the names that code uses for the texts.
fn text_symbols(call: &Call<'_>, input: &Path, folder: &Path) -> Result<()> {
    if let Some(language) = call.value("--language").filter(|it| *it != "swift") {
        return Err(refused(format!("the language {language} is not supported")));
    }
    let text = fs::read_to_string(input)?;
    let table = input.file_stem().unwrap_or_default().to_string_lossy();
    let generated = crate::xcstrings::symbols::generate(&text, &table)
        .map_err(|error| Error::new(ErrorKind::InvalidData, error))?;
    let file = folder.join(format!("GeneratedStringSymbols_{table}.swift"));
    fs::write(file, generated.code)?;
    for (kind, messages) in [
        ("warning", &generated.warnings),
        ("error", &generated.errors),
    ] {
        for message in messages {
            eprintln!("{}: {kind}: {message}", input.display());
        }
    }
    match generated.errors.len() {
        0 => Ok(()),
        count => Err(Error::new(
            ErrorKind::InvalidData,
            format!("{}: texts without a name: {count}", input.display()),
        )),
    }
}

/// `actool`: compile the asset catalogues of a target.
fn assets(call: &Call<'_>) -> Result<()> {
    if call.has("--version") {
        print_version("actool");
        return Ok(());
    }
    if call.has("--print-asset-tag-combinations") {
        // The compiler warns about tags, and puts what has them in the app itself.
        print_answer(
            "com.apple.actool.asset-tag-combinations",
            Plist::Array(Vec::new()),
        );
        return Ok(());
    }
    if SYMBOL_FILES.iter().any(|name| call.value(name).is_some()) {
        return asset_symbols(call);
    }
    let folder = call
        .value("--compile")
        .map(Path::new)
        .ok_or_else(|| refused("there is no place for the output".to_string()))?;
    let behavior = call.value("--standalone-icon-behavior");
    let icon_files = catalog::IconFiles::read(behavior)
        .ok_or_else(|| refused(unknown_icon_behavior(behavior)))?;
    let role = call.value("--stickers-icon-role");
    if let Some(other) = role.filter(|it| *it != "extension") {
        return Err(refused(format!(
            "--stickers-icon-role {other} is not supported"
        )));
    }
    let strings = call.values.get("--sticker-pack-strings-file");
    let messages = stickers::Options {
        has_icon: role.is_some(),
        pack_prefix: call.has("--include-sticker-content").then(|| {
            let prefix = call.value("--sticker-pack-identifier-prefix");
            prefix.unwrap_or_default()
        }),
        strings: strings.map_or(&[][..], Vec::as_slice),
    };
    let alternates = call.values.get("--alternate-app-icon");
    let devices = call.values.get("--target-device");
    let devices = devices.map_or(&[][..], Vec::as_slice);
    let options = catalog::Options {
        app_icon: call.value("--app-icon"),
        alternate_icons: alternates.map_or(&[][..], Vec::as_slice),
        has_all_icons: call.has("--include-all-app-icons"),
        launch_image: call.value("--launch-image").map(|name| launch::Options {
            name,
            is_for_phone: devices.contains(&"iphone"),
            is_for_pad: devices.contains(&"ipad"),
        }),
        accent_color: call.value("--accent-color"),
        widget_background_color: call.value("--widget-background-color"),
        icon_files,
        minimum_os: call.value("--minimum-deployment-target"),
        in_car: &[],
        messages,
    };
    let Catalogs {
        mut inputs,
        cars,
        compiled,
    } = compile_catalogs(&call.inputs, options)?;
    for warning in &compiled.warnings {
        eprintln!("warning: {warning}");
    }
    let mut outputs = Vec::new();
    fs::create_dir_all(folder)?;
    if let Some(bytes) = &compiled.car {
        outputs.push(folder.join("Assets.car"));
        fs::write(folder.join("Assets.car"), bytes)?;
    }
    for car in &cars {
        outputs.push(folder.join("Assets.car"));
        fs::copy(car, folder.join("Assets.car"))?;
    }
    for (name, source) in &compiled.loose {
        let target = folder.join(name);
        fs::create_dir_all(target.parent().unwrap_or(folder))?;
        fs::copy(source, &target)?;
        outputs.push(target);
    }
    for (name, bytes) in &compiled.drawn {
        let target = folder.join(name);
        fs::create_dir_all(target.parent().unwrap_or(folder))?;
        fs::write(&target, bytes)?;
        outputs.push(target);
    }
    let mut info = PlistDict::from_entries(Vec::new());
    set_assets(&mut info, &compiled, devices);
    call.write_info(info)?;
    inputs.extend(cars.iter().map(PathBuf::as_path));
    call.write_dependencies(&inputs, &outputs)
}

pub(crate) fn unknown_icon_behavior(behavior: Option<&str>) -> String {
    let behavior = behavior.unwrap_or_default();
    format!("--standalone-icon-behavior {behavior} is not supported")
}

/// The catalogues of a target, compiled.
pub(crate) struct Catalogs<'a> {
    /// Each of them once.
    inputs: Vec<&'a Path>,
    /// The `Assets.car` that a Mac compiled.
    cars: Vec<PathBuf>,
    pub(crate) compiled: Compiled,
}

/// Compile the catalogues of a target, and find what a Mac compiled of them. This writes nothing.
pub(crate) fn compile_catalogs<'a>(
    inputs: &[&'a Path],
    options: catalog::Options,
) -> Result<Catalogs<'a>> {
    // A script of CocoaPods names a catalogue twice, by two paths. `actool` takes it once.
    let mut known = BTreeSet::new();
    let mut inputs = inputs.to_vec();
    inputs.retain(|it| known.insert(fs::canonicalize(it).unwrap_or_else(|_| it.to_path_buf())));
    // The ones that a Mac compiled. An app reads only one `Assets.car`.
    let (mut in_car, mut cars) = (Vec::new(), Vec::new());
    for input in &inputs {
        if let Some(car) = compiled_counterpart(input) {
            in_car.push(input.to_path_buf());
            cars.push(car);
        }
    }
    cars.dedup();
    if let [one, other, ..] = cars.as_slice() {
        return Err(refused(format!(
            "an app has one Assets.car, and there are {} and {}",
            one.display(),
            other.display()
        )));
    }
    let options = catalog::Options {
        in_car: &in_car,
        ..options
    };
    let is_old = |it: &&Path| kind_of(it) == "imagecatalog";
    if let Some(old) = inputs.iter().copied().find(is_old) {
        let message = format!("{}: this kind of catalogue is not supported", old.display());
        return Err(refused(message));
    }
    let catalogs: Vec<PathBuf> = inputs.iter().map(|it| it.to_path_buf()).collect();
    let compiled = catalog::compile(&catalogs, options)
        .map_err(|error| Error::new(ErrorKind::InvalidData, error))?;
    Ok(Catalogs {
        inputs,
        cars,
        compiled,
    })
}

/// The files with the names of the assets, for Swift, for Objective-C and for Xcode.
const SYMBOL_FILES: [&str; 3] = [
    "--generate-swift-asset-symbols",
    "--generate-objc-asset-symbols",
    "--generate-asset-symbol-index",
];

/// Write the names that code uses for the assets, such as `.photo`. As with the `actool` of
/// Apple, this is all that such a call does, also when it names a folder for the rest. It writes no
/// list of files either: Swift Build names the one of the compiled catalogue, and copies that file at
/// the same time.
fn asset_symbols(call: &Call<'_>) -> Result<()> {
    let catalogs: Vec<PathBuf> = call
        .inputs
        .iter()
        .filter(|it| kind_of(it) == "xcassets")
        .map(|it| it.to_path_buf())
        .collect();
    let list = |name| call.values.get(name).map_or(&[][..], Vec::as_slice);
    let minimum_os = call.value("--minimum-deployment-target");
    // iOS 17 has the types of the resources.
    let is_old = minimum_os
        .and_then(|it| it.split('.').next()?.parse::<u32>().ok())
        .is_some_and(|it| it < 17);
    let support = call.switch("--generate-asset-symbol-backwards-deployment-support")?;
    let options = symbols::Options {
        devices: list("--target-device"),
        extensions: call
            .switch("--generate-swift-asset-symbol-extensions")?
            .unwrap_or(true),
        frameworks: list("--generate-asset-symbol-framework-support"),
        is_for_old_systems: support.unwrap_or(is_old),
        warnings: call
            .switch("--generate-asset-symbol-warnings")?
            .unwrap_or(true),
        bundle_identifier: call.value("--bundle-identifier").unwrap_or_default(),
    };
    let mut symbols = symbols::generate(&catalogs, options)
        .map_err(|error| Error::new(ErrorKind::InvalidData, error))?;
    if is_old && support == Some(false) {
        // Without them there is no code that works.
        symbols.swift.clear();
    }
    let files = [symbols.swift, symbols.header, to_xml(&symbols.index)];
    for (name, text) in SYMBOL_FILES.into_iter().zip(files) {
        if let Some(path) = call.value(name) {
            if let Some(folder) = Path::new(path).parent() {
                fs::create_dir_all(folder)?;
            }
            fs::write(path, text)?;
        }
    }
    Ok(())
}

/// The list of files that Swift Build reads to know when to call the tool again: the
/// tool, what it read and what it wrote, each with a byte for its kind and a zero at the end.
fn dependencies(tool: &str, inputs: &[&Path], outputs: &[PathBuf]) -> Vec<u8> {
    let mut list = format!("\0{tool}\0").into_bytes();
    let inputs = inputs.iter().map(|path| (0x10, *path));
    let outputs = outputs.iter().map(|path| (0x40, path.as_path()));
    for (kind, path) in inputs.chain(outputs) {
        list.push(kind);
        list.extend(path.as_os_str().as_encoded_bytes());
        list.push(0);
    }
    list
}

/// Name the app's icon and its colours. `devices` are the ones that the app is for.
fn set_assets(dict: &mut PlistDict, assets: &Compiled, devices: &[&str]) {
    set_icons(dict, assets.icon.as_ref(), &assets.alternate_icons, devices);
    for (key, value) in &assets.launch_info {
        dict.insert(key, value.clone());
    }
    if let Some(icon) = &assets.messages_icon {
        set_messages_icon(dict, icon);
    }
    if let Some(folder) = &assets.sticker_pack {
        dict.insert("IMStickerPackPath", Plist::String(folder.clone()));
    }
    for (key, color) in [
        ("NSAccentColorName", &assets.accent_color),
        (
            "NSWidgetBackgroundColorName",
            &assets.widget_background_color,
        ),
    ] {
        if let Some(color) = color {
            dict.insert(key, Plist::String(color.clone()));
        }
    }
}

/// Name the icon of an extension for Messages. The keys are the same for all devices.
fn set_messages_icon(dict: &mut PlistDict, icon: &stickers::Icon) {
    if !icon.files.is_empty() {
        let files = icon.files.iter().cloned().map(Plist::String).collect();
        let files = ("CFBundleIconFiles".to_string(), Plist::Array(files));
        let primary = Plist::Dict(PlistDict::from_entries(vec![files]));
        let primary = ("CFBundlePrimaryIcon".to_string(), primary);
        let icons = Plist::Dict(PlistDict::from_entries(vec![primary]));
        dict.insert("CFBundleIcons", icons);
    }
    if let Some(name) = &icon.store_name {
        dict.insert(
            "MSMessagesExtensionStoreIconName",
            Plist::String(name.clone()),
        );
    }
}

/// `CFBundleIconName` is the icon in `Assets.car`. `CFBundleIconFiles` are loose
/// files by the start of their names: `AppIcon60x60` finds `AppIcon60x60@2x.png`.
///
/// Measured with `actool`: a device that the app is not for has an entry when there are files for
/// it, and the name only with a picture for this device alone. The one for the shop counts as one for
/// the iPhone. With no device at all, the app is for both. A file of a picture for `universal`
/// is only named for a device that the app is for.
///
/// With alternate icons, a picture of any icon for one device alone counts, and each device with a
/// name has all alternate ones.
fn set_icons(
    dict: &mut PlistDict,
    main: Option<&AppIcon>,
    alternates: &BTreeMap<String, AppIcon>,
    devices: &[&str],
) {
    if main.is_none() && alternates.is_empty() {
        return;
    }
    let icons = || main.into_iter().chain(alternates.values());
    let mut phone_files = Vec::new();
    let mut pad_files = Vec::new();
    if let Some(icon) = main {
        phone_files.extend(&icon.files);
        pad_files.extend(&icon.pad_files);
        if !pad_files.is_empty() && icon.files_for_all.is_empty() {
            pad_files.extend(&icon.files);
        }
    }
    for (key, device, own_files, has_own) in [
        (
            "CFBundleIcons",
            "iphone",
            phone_files,
            icons().any(|it| it.is_for_phone),
        ),
        (
            "CFBundleIcons~ipad",
            "ipad",
            pad_files,
            icons().any(|it| it.is_for_pad),
        ),
    ] {
        let is_target = devices.is_empty() || devices.contains(&device);
        let mut files: BTreeSet<&String> = own_files.into_iter().collect();
        if is_target {
            files.extend(main.into_iter().flat_map(|it| &it.files_for_all));
        }
        let has_name = is_target || has_own;
        if files.is_empty() && !has_name {
            continue;
        }
        let mut entries = Vec::new();
        if has_name && !alternates.is_empty() {
            let alternates = alternates.iter().map(|(set, icon)| {
                let files = [&icon.files, &icon.pad_files, &icon.files_for_all];
                let files = files.into_iter().flatten().collect();
                (set.clone(), icon_entry(files, icon.name.as_ref()))
            });
            let alternates = PlistDict::from_entries(alternates.collect());
            entries.push((
                "CFBundleAlternateIcons".to_string(),
                Plist::Dict(alternates),
            ));
        }
        if let Some(icon) = main {
            let name = icon.name.as_ref().filter(|_| has_name);
            entries.push(("CFBundlePrimaryIcon".to_string(), icon_entry(files, name)));
        }
        dict.insert(key, Plist::Dict(PlistDict::from_entries(entries)));
    }
}

/// What the `Info.plist` says about one icon.
fn icon_entry(files: BTreeSet<&String>, name: Option<&String>) -> Plist {
    let mut entry = PlistDict::from_entries(Vec::new());
    if !files.is_empty() {
        let files = files.into_iter().cloned().map(Plist::String).collect();
        entry.insert("CFBundleIconFiles", Plist::Array(files));
    }
    if let Some(name) = name {
        entry.insert("CFBundleIconName", Plist::String(name.clone()));
    }
    Plist::Dict(entry)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats::plist::parse_any;
    use crate::test_fixtures::fixture;

    /// An empty folder for one test.
    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("paron_standin_{name}"));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn run(tool: &str, args: &[&str]) -> i32 {
        let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
        run_cli(tool, &args)
    }

    #[test]
    fn a_program_name_chooses_the_tool() {
        assert_eq!(tool("/tools/ibtool"), Some("ibtool"));
        assert_eq!(tool("actool"), Some("actool"));
        assert_eq!(tool("/tools/ld"), Some("ld"));
        assert_eq!(tool("/usr/bin/paron"), None);
    }

    #[test]
    fn a_folder_gets_every_tool() {
        let out = folder("tools");
        // The second time replaces the first ones.
        install(&out).unwrap();
        install(&out).unwrap();
        let out = out.join("Paron.xctoolchain");
        let info = fs::read_to_string(out.join("Info.plist")).unwrap();
        assert!(info.contains("<string>paron.tools</string>"), "{info}");
        let is_number = |part: &str| part.parse::<u32>().is_ok();
        assert!(TOOLCHAIN_VERSION.split('.').all(is_number));
        let version = format!("<string>{TOOLCHAIN_VERSION}</string>");
        assert!(info.contains(&version), "{info}");
        for tool in all_tools() {
            // Swift Build must not find the compilers for scripts.
            let is_compiler = binaries::COMPILERS.contains(&tool);
            let folder = if is_compiler {
                "usr/compilers"
            } else {
                "usr/bin"
            };
            assert!(out.join(folder).join(tool).is_file(), "{tool}");
        }
    }

    #[test]
    fn an_unknown_option_stops_the_build() {
        assert_eq!(run("actool", &["--include-all-icons"]), 1);
        assert_eq!(run("actool", &["--version", "-unknown"]), 1);
        assert_eq!(run("ibtool", &["--compile"]), 1);
        assert_eq!(run("ibtool", &["--compile", "out.nib"]), 1);
        assert_eq!(
            run("xcstringstool", &["generate-symbols", "a.xcstrings"]),
            1
        );
    }

    #[test]
    fn a_mapping_model_becomes_a_cdm() {
        let out = folder("mapping_model").join("App.app/Shop.cdm");
        let model = fixture("CoreData/MappingModels/Shop.xcmappingmodel");
        let (model, to) = (model.to_str().unwrap(), out.to_str().unwrap());
        // As Swift Build calls it.
        let options = [
            "--mapc-no-warnings",
            "--sdkroot",
            "/sdk",
            "--iphonesimulator-deployment-target",
            "17.0",
            "--module",
            "App",
        ];
        assert_eq!(run("mapc", &[&options, &[model, to][..]].concat()), 0);
        assert!(fs::read(&out).unwrap().starts_with(b"bplist00"));
        fs::remove_file(&out).unwrap();
        assert_eq!(run("mapc", &["--print-result", model, to]), 1);
        assert_eq!(run("mapc", &[model]), 1);
        assert_eq!(run("mapc", &[to, to]), 1);
        assert!(!out.exists());
    }

    #[test]
    fn a_data_model_becomes_a_momd_and_code() {
        let out = folder("data_model");
        let model = fixture("HelloCoreData/HelloCoreData/Journal.xcdatamodeld");
        let (model, to) = (model.to_str().unwrap(), out.to_str().unwrap());
        let options = ["--sdkroot", "/sdk", "--iphonesimulator-deployment-target"];
        let run = |arguments: &[&str]| {
            run(
                "momc",
                &[&options, &["17.0", "--module", "App"], arguments].concat(),
            )
        };
        // Xcode's tool has no dry run for this action.
        assert_eq!(run(&["--dry-run", "--no-warnings", model, to]), 0);
        assert!(out.join("Journal.momd/Journal 2.mom").is_file());
        // The script of a static pod names the result, and no more than that.
        let named = out.join("Other.momd");
        assert_eq!(
            super::run_cli("momc", &[model, named.to_str().unwrap()].map(String::from)),
            0
        );
        assert!(named.join("VersionInfo.plist").is_file());
        // One version alone.
        let version = Path::new(model).join("Journal.xcdatamodel");
        assert_eq!(run(&[version.to_str().unwrap(), to]), 0);
        assert!(out.join("Journal.mom").is_file());

        let code = out.join("code");
        let arguments = ["--action", "generate", "--swift-version", "5", model];
        let generate = [&arguments, &[code.to_str().unwrap()][..]].concat();
        assert_eq!(run(&[&["--dry-run"], &*generate].concat()), 0);
        assert!(!code.exists());
        assert_eq!(run(&generate), 0);
        assert!(code.join("Photo+CoreDataClass.swift").is_file());
        assert!(!code.join("Tag+CoreDataClass.swift").exists());
        // The protocol is as old as iOS 13.
        let has_identifiable = || {
            let file = code.join("Entry+CoreDataProperties.swift");
            let text = fs::read_to_string(file).unwrap();
            text.contains("Identifiable")
        };
        assert!(has_identifiable());
        let older = ["--macosx-deployment-target", "10.14"];
        assert_eq!(run(&[&older, &*generate].concat()), 0);
        assert!(!has_identifiable());

        let quiet = ["--print-diagnostic-categories", "--sdkroot=/sdk"];
        assert_eq!(run(&[&quiet[..], &[model, to]].concat()), 0);
        // Xcode's tool compiles with this one, and does not look at the value.
        assert_eq!(run(&["--action=generate", model, to]), 1);
        assert_eq!(run(&[model]), 1);
        assert_eq!(run(&["--unknown", model, to]), 1);
        assert_eq!(run(&["--action", "convert", model, to]), 1);
        assert_eq!(run(&["/nowhere/Model.xcdatamodeld", to]), 1);
        fs::remove_dir_all(out).unwrap();
    }

    #[test]
    fn a_texture_atlas_replaces_the_last_one() {
        let out = folder("texture_atlas");
        let source = fixture("HelloAssets/Resources/Coins.atlas");
        let (source, folder) = (source.to_str().unwrap(), out.to_str().unwrap());
        let old = out.join("Coins.atlasc/Coins.9.png");
        fs::create_dir_all(old.parent().unwrap()).unwrap();
        fs::write(&old, "").unwrap();
        assert_eq!(run("TextureAtlas", &["-s 2", "-g", source, folder]), 0);
        assert!(out.join("Coins.atlasc/Coins.plist").is_file());
        assert!(!old.exists());
        // The formats with fewer colours, and calls that Swift Build does not make.
        assert_eq!(run("TextureAtlas", &["-f 5", source, folder]), 1);
        assert_eq!(run("TextureAtlas", &["-p", source, folder]), 1);
        assert_eq!(run("TextureAtlas", &[source]), 1);
    }

    #[test]
    fn a_catalogue_of_texts_gives_swift_code() {
        let out = folder("text_symbols");
        let catalogue = fixture("ResourceNames/Texts.xcstrings");
        let run = |language: &str| {
            let arguments = [
                "generate-symbols",
                "--language",
                language,
                "--output-directory",
                out.to_str().unwrap(),
                catalogue.to_str().unwrap(),
            ];
            run("xcstringstool", &arguments)
        };

        // Some of them can't have a name, but the others are there.
        assert_eq!(run("swift"), 1);
        let made = fs::read_to_string(out.join("GeneratedStringSymbols_Texts.swift")).unwrap();
        let expected = fs::read_to_string(fixture("ResourceNames/Texts.swift")).unwrap();
        assert_eq!(made, expected);
        assert_eq!(run("objc"), 1);
        fs::remove_dir_all(&out).unwrap();
    }

    /// Swift Build starts `actool` for these files alone.
    #[test]
    fn a_catalogue_of_assets_gives_code_and_nothing_else() {
        let out = folder("asset_symbols");
        let catalogue = fixture("ResourceNames/Kinds.xcassets");
        let run = |target: &str, for_old_systems: &str| {
            let file = |name: &str| out.join(name).display().to_string();
            let arguments = [
                catalogue.to_str().unwrap(),
                "--compile",
                out.to_str().unwrap(),
                "--platform",
                "iphonesimulator",
                "--minimum-deployment-target",
                target,
                "--target-device",
                "iphone",
                "--bundle-identifier",
                "com.example.App",
                "--generate-swift-asset-symbol-extensions",
                "YES",
                "--generate-asset-symbol-backwards-deployment-support",
                for_old_systems,
                "--generate-swift-asset-symbols",
                &file("Symbols.swift"),
                "--generate-objc-asset-symbols",
                &file("Symbols.h"),
                "--generate-asset-symbol-index",
                &file("new/Index.plist"),
                "--export-dependency-info",
                &file("dependencies"),
                "--output-partial-info-plist",
                &file("info.plist"),
            ];
            assert_eq!(run("actool", &arguments), 0);
            fs::read_to_string(out.join("Symbols.swift")).unwrap()
        };

        let expected = fixture("ResourceNames/ios17/Symbols.swift");
        assert_eq!(run("17.0", "NO"), fs::read_to_string(expected).unwrap());
        assert_eq!(fs::read_dir(&out).unwrap().count(), 3);
        assert_eq!(run("16.0", "NO"), "");
        fs::remove_dir_all(&out).unwrap();
    }

    #[test]
    fn a_storyboard_is_compiled_and_linked_below_its_language() {
        let out = folder("ibtool");
        let path = |name: &str| out.join(name).to_str().unwrap().to_string();
        fs::create_dir_all(path("Base.lproj")).unwrap();
        let source = fixture("HelloStoryboard/App/Base.lproj/Main.storyboard");
        let compile = [
            "--module",
            "HelloStoryboard",
            "--output-partial-info-plist",
            &path("info.plist"),
            "--minimum-deployment-target",
            "17.0",
            source.to_str().unwrap(),
            "--compilation-directory",
            &path("Base.lproj"),
        ];
        let old = out.join("Base.lproj/Main.storyboardc/old.nib");
        fs::create_dir_all(old.parent().unwrap()).unwrap();
        fs::write(&old, "").unwrap();
        assert_eq!(run("ibtool", &compile), 0);
        assert!(!old.exists());
        let link = [
            "--link",
            &path("App.app"),
            &path("Base.lproj/Main.storyboardc"),
        ];
        assert_eq!(run("ibtool", &link), 0);
        assert_eq!(run("ibtool", &["--link", &path("App.app"), ".."]), 1);
        let gone = path("gone/Base.lproj/Main.storyboardc");
        assert_eq!(run("ibtool", &["--link", &path("App.app"), &gone]), 1);
        let app = out.join("App.app/Base.lproj/Main.storyboardc");
        for name in [
            "Info.plist",
            "UIViewController-VC-1.nib",
            "VC-1-view-V-1.nib",
        ] {
            assert!(app.join(name).is_file(), "{name}");
        }
        assert!(out.join("info.plist").is_file());
    }

    /// Measured with `ibtool`: a font that nothing uses is there too, and each one is there once. Its
    /// order is another one, which changes nothing for the app.
    #[test]
    fn the_fonts_of_a_document_are_in_the_info_plist() {
        let out = folder("fonts");
        let path = |name: &str| out.join(name).to_str().unwrap().to_string();
        let info = |option: &[&str], name: &str, fonts: &str, content: &str| {
            let text = format!(
                "<document><customFonts key=\"customFonts\">{fonts}</customFonts>{content}</document>"
            );
            fs::write(path(name), text).unwrap();
            let (source, plist) = (path(name), path("info.plist"));
            let made = path("made");
            let call = [
                &source,
                "--compile",
                &made,
                "--output-partial-info-plist",
                &plist,
            ];
            assert_eq!(run("ibtool", &[option, &call].concat()), 0);
            match parse_any(&fs::read(plist).unwrap()) {
                Ok(Plist::Dict(info)) => info,
                other => panic!("{other:?}"),
            }
        };
        let named = |files: &[&str]| {
            let files = files.iter().map(|it| Plist::String(it.to_string()));
            let fonts = Plist::Array(files.collect());
            PlistDict::from_entries(vec![("UIAppFonts".to_string(), fonts)])
        };
        let none = PlistDict::from_entries(Vec::new());
        let fonts = "<array key=\"Zeta.ttf\"><string>Zeta-Regular</string></array>\
                     <array key=\"Fonts/Alpha.otf\"><string>Alpha-Regular</string></array>\
                     <array key=\"Zeta.ttf\"><string>Zeta-Bold</string></array>";
        let (storyboard, xib) = (
            "<scenes/>",
            "<objects><placeholder placeholderIdentifier=\"IBFilesOwner\" id=\"-1\"/></objects>",
        );
        for (name, content) in [("A.storyboard", storyboard), ("A.xib", xib)] {
            let expected = named(&["Zeta.ttf", "Fonts/Alpha.otf"]);
            assert_eq!(
                info(&[AUTO_FONTS], name, fonts, content),
                expected,
                "{name}"
            );
            assert_eq!(info(&[AUTO_FONTS], name, "", content), none, "{name}");
            // The setting `IBSC_COMPILER_AUTO_ACTIVATE_CUSTOM_FONTS` is `NO`.
            assert_eq!(info(&[], name, fonts, content), none, "{name}");
            fs::remove_dir_all(path("made"))
                .or_else(|_| fs::remove_file(path("made")))
                .unwrap();
        }
    }

    /// What `ibtool` of Xcode 27.2 does: it copies the files as they are.
    #[test]
    fn the_translations_of_a_document_are_beside_its_folder() {
        let out = folder("translations");
        let path = |name: &str| out.join(name).to_str().unwrap().to_string();
        for name in ["Base.lproj", "texts"] {
            fs::create_dir(path(name)).unwrap();
        }
        for name in ["one", "two"] {
            let text = path(&format!("texts/{name}.strings"));
            fs::write(&text, name).unwrap();
            // The second compile and link replace the copies of such a file.
            let mut permissions = fs::metadata(&text).unwrap().permissions();
            permissions.set_readonly(true);
            fs::set_permissions(&text, permissions).unwrap();
        }
        let compile = |document: &str, output: &str, texts: &[&str]| {
            let texts = texts.iter().map(|it| it.replace("texts", &path("texts")));
            let texts = texts.flat_map(|it| ["--companion-strings-file".to_string(), it]);
            let mut arguments: Vec<String> = texts.collect();
            let document = fixture(document).to_str().unwrap().to_string();
            arguments.extend(["--compile".to_string(), path(output), document]);
            arguments.extend(["--minimum-deployment-target", "17.0"].map(String::from));
            let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
            run("ibtool", &arguments)
        };
        let read = |name: &str| fs::read_to_string(path(name)).unwrap_or_default();

        // They get the name of the document, and the last one of a language counts.
        let both = [
            "nl:texts/one.strings",
            "de:texts/one.strings",
            "nl:texts/two.strings",
        ];
        let menu = "StoryboardSample/Menu.xib";
        for _ in 0..2 {
            assert_eq!(compile(menu, "Base.lproj/Menu.nib", &both), 0);
        }
        assert_eq!(read("nl.lproj/Menu.strings"), "two");
        assert_eq!(read("de.lproj/Menu.strings"), "one");
        assert_eq!(compile(menu, "Menu.nib", &both), 1);
        for wrong in [
            "texts/one.strings",
            ":texts/one.strings",
            "nl:",
            "nl:texts/no.strings",
        ] {
            assert_eq!(compile(menu, "Base.lproj/Menu.nib", &[wrong]), 1, "{wrong}");
        }

        // Those of a storyboard come with the link step, and keep their own names.
        let screen = "HelloStoryboard/App/Base.lproj/Main.storyboard";
        let made = "Base.lproj/Main.storyboardc";
        assert_eq!(compile(screen, made, &both), 0);
        let link = ["--link", &path("App.app"), &path(made)];
        for _ in 0..2 {
            assert_eq!(run("ibtool", &link), 0);
        }
        assert_eq!(read("App.app/nl.lproj/two.strings"), "two");
        assert_eq!(read("App.app/de.lproj/one.strings"), "one");
        assert!(out.join("App.app").join(made).join("Info.plist").is_file());
        assert!(!out.join("App.app").join(made).join(TRANSLATIONS).exists());
        fs::remove_file(path("texts/one.strings")).unwrap();
        assert_eq!(run("ibtool", &link), 1);
        fs::remove_dir_all(&out).unwrap();
    }

    /// `ibtool` writes the same for such a document in any folder as for one in `Base.lproj`.
    #[test]
    fn a_script_of_cocoapods_compiles_a_xib_whose_texts_have_translations() {
        let out = folder("pods");
        let nib = out.join("Menu.nib");
        let source = fixture("StoryboardSample/Menu.xib");
        let arguments = [
            "--reference-external-strings-file",
            "--errors",
            "--warnings",
            "--notices",
            "--minimum-deployment-target",
            "17.0",
            "--output-format",
            "human-readable-text",
            "--compile",
            nib.to_str().unwrap(),
            source.to_str().unwrap(),
            "--sdk",
            "/SDKs/iPhoneSimulator.sdk",
            "--target-device",
            "ipad",
            "--target-device",
            "iphone",
        ];
        assert_eq!(run("ibtool", &arguments), 0);
        let with_translations = fs::read(&nib).unwrap();
        assert_eq!(run("ibtool", &arguments[1..]), 0);
        assert_ne!(fs::read(&nib).unwrap(), with_translations);
        let same = out.join("Base.lproj/Menu.nib");
        let same = same.to_str().unwrap();
        let arguments = arguments.map(|it| {
            if it == nib.to_str().unwrap() {
                same
            } else {
                it
            }
        });
        assert_eq!(run("ibtool", &arguments[1..]), 0);
        assert_eq!(fs::read(same).unwrap(), with_translations);
    }

    #[test]
    fn a_catalogue_with_two_paths_is_compiled_once() {
        let out = folder("twice");
        let pod = fixture("HelloPods/Greeting/Resources");
        let paths = ["Greeting.xcassets", "../Resources/Greeting.xcassets"];
        let paths = paths.map(|it| pod.join(it).to_str().unwrap().to_string());
        let list = out.join("list");
        let arguments = [
            "--export-dependency-info",
            list.to_str().unwrap(),
            "--compile",
            out.to_str().unwrap(),
            &paths[0],
            &paths[1],
        ];
        assert_eq!(run("actool", &arguments), 0);
        let list = fs::read(list).unwrap();
        let list = String::from_utf8_lossy(&list);
        assert!(
            list.contains(&paths[0]) && !list.contains(&paths[1]),
            "{list}"
        );
    }

    #[test]
    fn files_that_a_mac_compiled_are_used() {
        let out = folder("compiled");
        let path = |name: &str| out.join(name).to_str().unwrap().to_string();
        for made in [
            "Main.storyboardc",
            "Assets.xcassets",
            "Other.xcassets",
            "made",
        ] {
            fs::create_dir_all(path(made)).unwrap();
        }
        // Nothing here compiles these two.
        fs::write(path("Main.storyboard"), "<document><what/></document>").unwrap();
        fs::write(path("View.xib"), "<document><what/></document>").unwrap();
        fs::write(path("Main.storyboardc/Info.plist"), "from a Mac").unwrap();
        fs::write(path("View.nib"), "from a Mac").unwrap();
        fs::write(path("Assets.car"), "from a Mac").unwrap();

        let source = path("Main.storyboard");
        let old = path("made/Main.storyboardc");
        fs::create_dir_all(&old).unwrap();
        fs::write(out.join("made/Main.storyboardc/old.nib"), "").unwrap();
        let folder = ["--compilation-directory", &path("made")];
        assert_eq!(
            run("ibtool", &[&[source.as_str()], &folder[..]].concat()),
            0
        );
        assert_eq!(fs::read_dir(&old).unwrap().count(), 1);
        let nib = path("made/View.nib");
        assert_eq!(run("ibtool", &["--compile", &nib, &path("View.xib")]), 0);
        assert_eq!(fs::read_to_string(&nib).unwrap(), "from a Mac");

        // The compiled file does not list the fonts, but only a warning says that the source of it
        // cannot be read.
        let info = path("info.plist");
        for (source, fonts) in [
            (
                "<document><customFonts><array key=\"A.otf\"/></customFonts></document>",
                true,
            ),
            ("no document", false),
        ] {
            fs::write(path("View.xib"), source).unwrap();
            let files = ["--output-partial-info-plist", &info, &path("View.xib")];
            let call = [&[AUTO_FONTS, "--compile", &nib], &files[..]].concat();
            assert_eq!(run("ibtool", &call), 0, "{source}");
            let info = fs::read_to_string(&info).unwrap_or_default();
            assert_eq!(info.contains("A.otf"), fonts, "{source}: {info}");
        }

        let list = path("dependencies");
        let compile = [
            "--compile",
            &path("made"),
            "--export-dependency-info",
            &list,
        ];
        let source = path("Assets.xcassets");
        assert_eq!(
            run("actool", &[&[source.as_str()], &compile[..]].concat()),
            0
        );
        let car = fs::read_to_string(path("made/Assets.car")).unwrap();
        assert_eq!(car, "from a Mac");
        // A new file from the Mac starts the tool again.
        let list = String::from_utf8(fs::read(list).unwrap()).unwrap();
        assert!(
            list.contains(&format!("\x10{}\0", path("Assets.car"))),
            "{list}"
        );
    }

    #[test]
    fn a_launch_screen_that_does_not_compile_is_empty() {
        let out = folder("launch");
        let source = out.join("LaunchScreen.storyboard");
        let compile = |attribute: &str, content: &str| {
            let text = format!(
                "<document {attribute}><scenes><scene sceneID=\"a\">\
                 <objects><viewController id=\"b\">{content}</viewController></objects></scene>\
                 </scenes></document>"
            );
            fs::write(&source, text).unwrap();
            let folder = out.to_str().unwrap();
            let source = source.to_str().unwrap();
            run("ibtool", &[source, "--compilation-directory", folder])
        };
        let first = "initialViewController=\"b\"";
        let launch = &format!("launchScreen=\"YES\" {first}");
        assert_eq!(compile(launch, "<futureView/>"), 0);
        let nib = out.join("LaunchScreen.storyboardc/ELS-VC-001-view-ELS-VW-001.nib");
        assert!(nib.is_file());
        // Any other screen has to be right, and so does the file.
        assert_eq!(compile(first, "<futureView/>"), 1);
        assert_eq!(compile(launch, "<futureView>"), 1);
        let lost = "launchScreen=\"YES\" initialViewController=\"c\"";
        assert_eq!(compile(lost, "<futureView/>"), 1);
        assert_eq!(fs::read_dir(&out).unwrap().count(), 1);
        // One that compiles stays as it is.
        assert_eq!(compile(launch, ""), 0);
        assert!(!nib.exists());
    }

    /// The files and the `Info.plist` of `actool`, for a set with a picture in each place.
    #[test]
    fn launch_images_are_beside_the_catalogue() {
        let out = folder("launch_images");
        let path = |name: &str| out.join(name).to_str().unwrap().to_string();
        let set = out.join("A.xcassets/LaunchImage.launchimage");
        copy_tree(&fixture("LaunchImages/LaunchImage.launchimage"), &set).unwrap();
        let contents = fs::read(set.join("Contents.json")).unwrap();
        let contents: serde_json::Value = serde_json::from_slice(&contents).unwrap();
        for image in contents["images"].as_array().unwrap() {
            let name = image["filename"].as_str().unwrap();
            let (width, height) = name.trim_end_matches(".png").split_once('x').unwrap();
            let size = (width.parse().unwrap(), height.parse().unwrap());
            fs::write(set.join(name), launch::tests::picture(size)).unwrap();
        }
        let compile = |arguments: &[&str]| {
            let _ = fs::remove_dir_all(out.join("made"));
            let (catalog, made, info) = (path("A.xcassets"), path("made"), path("info.plist"));
            let mut call = vec![&*catalog, "--compile", &made];
            call.extend(["--output-partial-info-plist", &info]);
            call.extend(arguments);
            assert_eq!(run("actool", &call), 0);
            let names = fs::read_dir(out.join("made")).unwrap();
            let names = names.map(|it| it.unwrap().file_name().into_string().unwrap());
            let names: BTreeSet<String> = names.collect();
            (names, plist::parse_any(&fs::read(info).unwrap()).unwrap())
        };
        let devices = ["--target-device", "iphone", "--target-device", "ipad"];
        let (names, info) = compile(&[&["--launch-image", "LaunchImage"][..], &devices].concat());
        let expected = fs::read_to_string(fixture("LaunchImages/files.txt")).unwrap();
        assert!(names.iter().eq(expected.lines()), "{names:?}");
        let expected = fs::read(fixture("LaunchImages/Info.plist")).unwrap();
        assert_eq!(info, plist::parse_any(&expected).unwrap());
        for (name, size) in [
            // The one for the full screen, and not the one without the status bar.
            ("LaunchImage-Portrait~ipad.png", (768, 1024)),
            ("LaunchImage-Landscape@2x~ipad.png", (2048, 1496)),
            ("LaunchImage-1200-Landscape-1792h@2x.png", (1792, 828)),
        ] {
            let bytes = fs::read(out.join("made").join(name)).unwrap();
            assert_eq!(bytes, launch::tests::picture(size), "{name}");
        }
        // A set that the target does not name is not in the app.
        let (names, info) = compile(&devices);
        assert_eq!(names, BTreeSet::new());
        assert_eq!(info, Plist::Dict(PlistDict::from_entries(Vec::new())));
        let (catalog, made) = (path("A.xcassets"), path("made"));
        let unnamed = [&catalog, "--compile", &made, "--launch-image", ""];
        assert_eq!(run("actool", &unnamed), 1);
    }

    #[test]
    fn a_catalogue_that_a_mac_compiled_still_gives_the_icon() {
        let out = folder("compiled_icon");
        let path = |name: &str| out.join(name).to_str().unwrap().to_string();
        let source = fixture("HelloStoryboard/App/Assets.xcassets");
        copy_tree(&source, &out.join("Assets.xcassets")).unwrap();
        let compile = |made: &str| {
            let call = [
                &path("Assets.xcassets"),
                "--compile",
                &path(made),
                "--app-icon",
                "AppIcon",
                "--target-device",
                "iphone",
                "--minimum-deployment-target",
                "17.0",
                "--output-partial-info-plist",
                &path("info.plist"),
            ];
            assert_eq!(run("actool", &call), 0);
            assert!(out.join(made).join("AppIcon60x60@2x.png").is_file());
            fs::read_to_string(path("info.plist")).unwrap()
        };
        let info = compile("own");
        fs::write(path("Assets.car"), "from a Mac").unwrap();
        assert_eq!(compile("made"), info);
        assert!(info.contains("CFBundleIconName"), "{info}");
        let car = fs::read_to_string(path("made/Assets.car")).unwrap();
        assert_eq!(car, "from a Mac");
    }

    /// Measured with `actool`, for apps of one device and of both.
    /// Measured with `actool`, with an icon of 1024 and of 60 points for all devices.
    #[test]
    fn a_file_for_all_devices_is_named_for_the_ones_of_the_app() {
        let set = |device: &str| {
            let icon = AppIcon {
                name: Some("I".to_string()),
                files: vec!["I60x60".to_string()],
                pad_files: vec!["I76x76".to_string()],
                files_for_all: vec!["I60x60".to_string()],
                ..AppIcon::default()
            };
            let mut dict = PlistDict::from_entries(Vec::new());
            set_icons(&mut dict, Some(&icon), &BTreeMap::new(), &[device]);
            ["CFBundleIcons", "CFBundleIcons~ipad"].map(|key| {
                let text = format!("{:?}", dict.get(key));
                ["I60x60", "I76x76"].map(|file| text.contains(file))
            })
        };
        assert_eq!(set("iphone"), [[true, false], [false, true]]);
        assert_eq!(set("ipad"), [[true, false], [true, true]]);
    }

    /// The options are the ones of a build with Xcode, and so are the results.
    #[test]
    fn stickers_become_a_pack_beside_the_catalogue() {
        let out = folder("stickers");
        let catalogue = fixture("HelloStickers/Stickers/Stickers.xcassets");
        let info = out.join("info.plist");
        let args = |more: &[&'static str]| {
            let mut args = vec![catalogue.to_str().unwrap(), "--compile"];
            args.extend([out.to_str().unwrap(), "--output-partial-info-plist"]);
            args.extend([info.to_str().unwrap(), "--app-icon", "iMessage App Icon"]);
            args.extend(["--target-device", "iphone", "--platform", "iphonesimulator"]);
            args.extend(["--minimum-deployment-target", "17.0"]);
            args.extend(more);
            run("actool", &args)
        };
        let prefix = "com.example.hello-stickers.pack.sticker-pack.";
        let stickers = [
            "--include-sticker-content",
            "--stickers-icon-role",
            "extension",
        ];
        let stickers = [&stickers[..], &["--sticker-pack-identifier-prefix", prefix]].concat();
        assert_eq!(args(&stickers), 0);

        let read = |path: &Path| match parse_any(&fs::read(path).unwrap()) {
            Ok(Plist::Dict(dict)) => dict,
            other => panic!("{other:?}"),
        };
        let text = |it: &str| Plist::String(it.to_string());
        let info = read(&info);
        assert_eq!(
            info.get("IMStickerPackPath"),
            Some(&text("Fruit.stickerpack"))
        );
        let name = info.get("MSMessagesExtensionStoreIconName");
        assert_eq!(name, Some(&text("iMessage App Icon")));
        let icons = format!("{:?}", info.get("CFBundleIcons").unwrap());
        let places = ["60x45", "67x50", "74x55", "27x20", "32x24"]
            .map(|size| icons.find(&format!("iMessage App Icon{size}")).unwrap());
        assert!(places.is_sorted(), "{icons}");
        assert!(info.get("CFBundleIcons~ipad").is_none());

        let pack = read(&out.join("Fruit.stickerpack/Info.plist"));
        let identifier = text(&format!("{prefix}Fruit"));
        assert_eq!(pack.get("CFBundleIdentifier"), Some(&identifier));
        for file in ["Apple.png", "Lime.png", "Orange.png"] {
            assert!(out.join("Fruit.stickerpack").join(file).is_file(), "{file}");
        }
        let car = fs::read(out.join("Assets.car")).unwrap();
        let has = |name: &[u8]| car.windows(name.len()).any(|it| it == name);
        assert!(has(b"RENDITIONS") && !has(b"APPEARANCEKEYS"));

        // Another target leaves the pack out.
        let _ = fs::remove_dir_all(out.join("Fruit.stickerpack"));
        assert_eq!(args(&[]), 0);
        assert!(!out.join("Fruit.stickerpack").exists());
        assert_eq!(args(&["--stickers-icon-role", "host-app"]), 1);
    }

    #[test]
    fn the_app_names_its_icon_for_each_device() {
        let out = folder("icon_devices");
        let set = out.join("Assets.xcassets/AppIcon.appiconset");
        fs::create_dir_all(&set).unwrap();
        for side in [120, 152, 1024] {
            let picture = vector::png(&vector::Bitmap {
                width: side,
                height: side,
                pixels: vec![[200, 80, 20, 255]; (side * side) as usize],
            });
            fs::write(set.join(format!("{side}.png")), picture.unwrap()).unwrap();
        }
        let large =
            r#""filename":"1024.png","idiom":"universal","platform":"ios","size":"1024x1024""#;
        let shop =
            r#""filename":"1024.png","idiom":"ios-marketing","scale":"1x","size":"1024x1024""#;
        let phone = r#""filename":"120.png","idiom":"iphone","scale":"2x","size":"60x60""#;
        let pad = r#""filename":"152.png","idiom":"ipad","scale":"2x","size":"76x76""#;
        // The files, and whether the name of the icon in `Assets.car` is there too.
        type Entry = Option<(&'static [&'static str], bool)>;
        const SMALL: &[&str] = &["AppIcon60x60"];
        const LARGE: &[&str] = &["AppIcon76x76"];
        const BOTH: &[&str] = &["AppIcon60x60", "AppIcon76x76"];
        let cases: [(&[&str], &[&str], Entry, Entry); 14] = [
            (
                &[large],
                &["iphone", "ipad"],
                Some((SMALL, true)),
                Some((BOTH, true)),
            ),
            (
                &[large],
                &["iphone"],
                Some((SMALL, true)),
                Some((BOTH, false)),
            ),
            (
                &[large],
                &["ipad"],
                Some((SMALL, false)),
                Some((BOTH, true)),
            ),
            (
                &[phone],
                &["iphone", "ipad"],
                Some((SMALL, true)),
                Some((&[], true)),
            ),
            (&[phone], &["iphone"], Some((SMALL, true)), None),
            (&[phone], &["ipad"], Some((SMALL, true)), Some((&[], true))),
            (&[pad], &["iphone"], Some((&[], true)), Some((LARGE, true))),
            (&[pad], &["ipad"], None, Some((LARGE, true))),
            (
                &[phone, pad],
                &["iphone"],
                Some((SMALL, true)),
                Some((BOTH, true)),
            ),
            (&[large], &[], Some((SMALL, true)), Some((BOTH, true))),
            (&[phone], &[], Some((SMALL, true)), Some((&[], true))),
            (&[shop], &["iphone"], Some((&[], true)), None),
            (&[shop], &["ipad"], Some((&[], true)), Some((&[], true))),
            (
                &[large, shop],
                &["ipad"],
                Some((SMALL, true)),
                Some((BOTH, true)),
            ),
        ];
        for (images, devices, for_phone, for_pad) in cases {
            let list = images.iter().map(|it| format!("{{{it}}}"));
            let list = list.collect::<Vec<_>>().join(",");
            fs::write(
                set.join("Contents.json"),
                format!(r#"{{"images":[{list}]}}"#),
            )
            .unwrap();
            let path = |name: &str| out.join(name).to_str().unwrap().to_string();
            let (catalog, made, info) = (path("Assets.xcassets"), path("made"), path("info.plist"));
            let mut call = vec![&*catalog, "--compile", &made, "--app-icon", "AppIcon"];
            call.extend(["--output-partial-info-plist", &info]);
            call.extend(devices.iter().flat_map(|it| ["--target-device", it]));
            assert_eq!(run("actool", &call), 0);

            let info = parse_any(&fs::read(&info).unwrap()).unwrap();
            let get = |plist: &Plist, key: &str| match plist {
                Plist::Dict(dict) => dict.get(key).cloned(),
                _ => None,
            };
            for (key, expected) in [
                ("CFBundleIcons", for_phone),
                ("CFBundleIcons~ipad", for_pad),
            ] {
                let entry = get(&info, key).and_then(|it| get(&it, "CFBundlePrimaryIcon"));
                let entry = entry.map(|entry| {
                    let files = match get(&entry, "CFBundleIconFiles") {
                        Some(Plist::Array(files)) => files,
                        _ => Vec::new(),
                    };
                    let files = files.iter().filter_map(Plist::as_str_value);
                    let files: Vec<String> = files.map(str::to_string).collect();
                    (files, get(&entry, "CFBundleIconName").is_some())
                });
                let expected = expected.map(|(files, has_name)| {
                    let files: Vec<String> = files.iter().map(|it| it.to_string()).collect();
                    (files, has_name)
                });
                assert_eq!(entry, expected, "{images:?} {devices:?} {key}");
            }
        }
    }

    /// The dictionaries in the order of their keys, to compare them.
    fn sorted(value: Plist) -> Plist {
        let Plist::Dict(dict) = value else {
            return value;
        };
        let entries = dict
            .entries()
            .iter()
            .map(|(key, it)| (key.clone(), sorted(it.clone())));
        let entries: BTreeMap<String, Plist> = entries.collect();
        Plist::Dict(PlistDict::from_entries(entries.into_iter().collect()))
    }

    /// `cases.tsv` has the calls of `actool` from Xcode 27.2, without the options for the output and
    /// the catalogue, which this test adds too. It also has the files that `actool` wrote, and the
    /// names of the icons in `Assets.car`, which are the `MultiSized Image`s of `assetutil --info`.
    /// The other names there are parts of these icons.
    #[test]
    fn alternate_icons_are_as_with_actool() {
        let out = folder("alternate_icons");
        let source = fixture("AlternateIcons");
        let cases = fs::read_to_string(source.join("cases.tsv")).unwrap();
        for case in cases.lines().skip(1) {
            let [name, arguments, icons, files] = case.split('\t').collect::<Vec<_>>()[..] else {
                panic!("{case}");
            };
            let made = out.join(name);
            let info = out.join(format!("{name}.plist"));
            let mut call: Vec<String> = arguments.split(' ').map(str::to_string).collect();
            if let Some(input) = call.last_mut().filter(|it| it.starts_with("..")) {
                *input = source.join(&*input).to_str().unwrap().to_string();
            }
            let catalog = source.join("Assets.xcassets");
            for (option, path) in [("--compile", &made), ("--output-partial-info-plist", &info)] {
                call.extend([option.to_string(), path.to_str().unwrap().to_string()]);
            }
            call.push(catalog.to_str().unwrap().to_string());
            assert_eq!(run_cli("actool", &call), 0, "{name}");

            let read = |path: &Path| sorted(parse_any(&fs::read(path).unwrap()).unwrap());
            let expected = read(&source.join(format!("actool/{name}.plist")));
            assert_eq!(read(&info), expected, "{name}");
            let entries = fs::read_dir(&made).unwrap();
            let entries = entries.map(|it| it.unwrap().file_name().into_string().unwrap());
            let mut found: BTreeSet<String> = entries.collect();
            assert!(found.remove("Assets.car"), "{name}");
            let expected: BTreeSet<String> = files.split_whitespace().map(str::to_string).collect();
            assert_eq!(found, expected, "{name}");
            let car = fs::read(made.join("Assets.car")).unwrap();
            let names = crate::assets::car::names(&car);
            assert_eq!(names, icons.split(' ').collect::<Vec<_>>(), "{name}");
        }
    }

    #[test]
    fn the_option_changes_with_what_a_mac_compiled() {
        let out = folder("option");
        let screen = out.join("Main.storyboardc");
        fs::create_dir_all(&screen).unwrap();
        fs::write(screen.join("Info.plist"), "one").unwrap();
        let compiled = [screen.clone()].into();
        let first = compiled_option(&compiled).unwrap();
        assert_eq!(compiled_option(&compiled).unwrap(), first);
        fs::write(screen.join("Info.plist"), "two").unwrap();
        assert_ne!(compiled_option(&compiled).unwrap(), first);
    }

    #[test]
    fn a_catalogue_is_compiled_with_the_list_of_its_files() {
        let out = folder("actool");
        let path = |name: &str| out.join(name).to_str().unwrap().to_string();
        let source = fixture("HelloStoryboard/App/Assets.xcassets");
        let source = source.to_str().unwrap();
        let call = [
            source,
            "--compile",
            &path("thinned"),
            "--app-icon",
            "AppIcon",
            "--target-device",
            "iphone",
            "--minimum-deployment-target",
            "17.0",
            "--output-partial-info-plist",
            &path("info.plist"),
            "--export-dependency-info",
            &path("dependencies"),
        ];
        assert_eq!(run("actool", &call), 0);
        let info = fs::read_to_string(path("info.plist")).unwrap();
        assert!(
            info.contains("AppIcon60x60") && !info.contains("~ipad"),
            "{info}"
        );
        // The form of the list that `actool` wrote for the same app.
        let list = String::from_utf8(fs::read(path("dependencies")).unwrap()).unwrap();
        let car = path("thinned/Assets.car");
        let icon = path("thinned/AppIcon60x60@2x.png");
        let expected = format!("\0actool-25408\0\x10{source}\0@{car}\0@{icon}\0");
        assert_eq!(list, expected);

        // One of Icon Composer is left out.
        let composed = out.join("App.icon");
        fs::create_dir_all(&composed).unwrap();
        fs::write(composed.join("icon.json"), "{}").unwrap();
        let both = [&[composed.to_str().unwrap()], &call[..]].concat();
        assert_eq!(run("actool", &both), 0);

        // Every size of the icon, and then only the one in `Assets.car`.
        fs::remove_dir_all(path("thinned")).unwrap();
        let behavior = |value| [&call[..], &["--standalone-icon-behavior", value]].concat();
        assert_eq!(run("actool", &behavior("some")), 1);
        assert_eq!(run("actool", &behavior("all")), 0);
        assert!(out.join("thinned/AppIcon60x60@3x.png").is_file());
        fs::remove_dir_all(path("thinned")).unwrap();
        assert_eq!(run("actool", &behavior("none")), 0);
        let info = fs::read_to_string(path("info.plist")).unwrap();
        assert!(!info.contains("AppIcon60x60") && info.contains("CFBundleIconName"));
        let files = fs::read_dir(path("thinned")).unwrap();
        assert_eq!(files.count(), 1);
    }

    #[test]
    fn a_string_catalogue_is_compiled_for_the_languages_asked_for() {
        let out = folder("strings");
        let source = fixture("HelloAssets/Resources/Localizable.xcstrings");
        let call = [
            "compile",
            "-l",
            "de",
            "--output-directory",
            out.to_str().unwrap(),
            source.to_str().unwrap(),
        ];
        let table = out.join("de.lproj/Localizable.strings");
        assert_eq!(
            run("xcstringstool", &[&call[..], &["--dry-run"]].concat()),
            0
        );
        assert!(!table.exists());
        assert_eq!(run("xcstringstool", &call), 0);
        assert!(table.is_file() && !out.join("en.lproj").exists());
    }
}
