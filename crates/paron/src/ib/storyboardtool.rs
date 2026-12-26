//! `paron storyboard`: compile a `.storyboard` into a `.storyboardc`.

use std::path::{Path, PathBuf};

use crate::formats::xml;
use crate::ib::storyboard;

pub fn run_cli(args: &[String]) -> i32 {
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut module: Option<&str> = None;
    let mut minimum_os: Option<&str> = None;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "compile" => {}
            "-in" | "--in" => input = iter.next().map(PathBuf::from),
            "-out" | "--out" => output = iter.next().map(PathBuf::from),
            "-module" | "--module" => module = iter.next().map(String::as_str),
            "-minimum-deployment-target" | "--minimum-deployment-target" => {
                let Some(version) = iter.next() else {
                    eprintln!("storyboard: give a version after {arg}");
                    return 2;
                };
                minimum_os = Some(version);
            }
            "-h" | "--help" => {
                println!(
                    "paron storyboard compile -in <File.storyboard> -out <File.storyboardc> \
                     [-module <Swift module>] [-minimum-deployment-target <version>]"
                );
                return 0;
            }
            other => {
                eprintln!("storyboard: unknown argument '{other}'");
                return 2;
            }
        }
    }
    let (Some(input), Some(output)) = (input, output) else {
        eprintln!("storyboard: give -in and -out");
        return 2;
    };

    let text = match std::fs::read_to_string(&input) {
        Ok(text) => text,
        Err(e) => {
            eprintln!("storyboard: {}: {e}", input.display());
            return 1;
        }
    };
    let document = match xml::parse(&text) {
        Ok(document) => document,
        Err(e) => {
            eprintln!("storyboard: {}: {e}", input.display());
            return 1;
        }
    };
    let stem = input
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("Main")
        .to_string();
    let is_base = storyboard::is_base(&input, &output);
    let options = storyboard::Options {
        module,
        is_base,
        minimum_os,
    };
    let compiled = match storyboard::compile_for(&document, &stem, options) {
        Ok(compiled) => compiled,
        Err(e) => {
            eprintln!("storyboard: {}: {e}", input.display());
            return 1;
        }
    };

    if let Some(warning) = storyboard::target_warning(minimum_os) {
        eprintln!("storyboard: warning: {warning}");
    }
    let unused = storyboard::unused_settings(&document);
    for warning in storyboard::warnings(&document, is_base)
        .iter()
        .chain(&unused)
    {
        eprintln!("storyboard: warning: {}: {warning}", input.display());
    }

    if let Err(e) = write_catalogue(&output, &compiled) {
        eprintln!("storyboard: {}: {e}", output.display());
        return 1;
    }
    println!(
        "compiled {} into {} ({} files)",
        input.display(),
        output.display(),
        compiled.files.len()
    );
    0
}

fn write_catalogue(
    output: &Path,
    compiled: &storyboard::CompiledStoryboard,
) -> std::io::Result<()> {
    if output.exists() {
        std::fs::remove_dir_all(output)?;
    }
    std::fs::create_dir_all(output)?;
    for file in &compiled.files {
        std::fs::write(output.join(&file.name), &file.bytes)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_writes_a_catalogue_directory() {
        let source = crate::test_fixtures::fixture("StoryboardSample/Main.storyboard");
        let out = std::env::temp_dir().join("paron_storyboard_out/Main.storyboardc");
        let code = run_cli(&[
            "compile".into(),
            "-in".into(),
            source.display().to_string(),
            "-out".into(),
            out.display().to_string(),
        ]);
        assert_eq!(code, 0);

        let mut names: Vec<String> = std::fs::read_dir(&out)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(
            names,
            vec![
                "Info.plist",
                "UIViewController-VC-1.nib",
                "VC-1-view-V-1.nib"
            ]
        );
    }

    #[test]
    fn the_command_takes_a_deployment_target() {
        let source = crate::test_fixtures::fixture("StoryboardSample/Sizes.storyboard");
        let folder = std::env::temp_dir().join("paron_storyboard_targets");
        let nib = |target: &str| {
            let out = folder.join(format!("{target}.storyboardc"));
            let code = run_cli(&[
                "compile".into(),
                "-in".into(),
                source.display().to_string(),
                "-out".into(),
                out.display().to_string(),
                "-minimum-deployment-target".into(),
                target.into(),
            ]);
            assert_eq!(code, 0);
            std::fs::read(out.join("Root-C-view-ROO-V.nib")).unwrap()
        };
        assert_eq!(nib("15.0"), nib("16.4"));
        assert_ne!(nib("16.4"), nib("17.0"));

        let without_version = [
            "compile".into(),
            "-in".into(),
            source.display().to_string(),
            "-out".into(),
            folder.join("none.storyboardc").display().to_string(),
            "-minimum-deployment-target".into(),
        ];
        assert_eq!(run_cli(&without_version), 2);
    }
}
