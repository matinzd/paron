//! `xcp storyboard`: compile a `.storyboard` into a `.storyboardc`.

use std::path::{Path, PathBuf};

use crate::formats::xml;
use crate::ib::storyboard;

pub fn run_cli(args: &[String]) -> i32 {
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut module: Option<&str> = None;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "compile" => {}
            "-in" | "--in" => input = iter.next().map(PathBuf::from),
            "-out" | "--out" => output = iter.next().map(PathBuf::from),
            "-module" | "--module" => module = iter.next().map(String::as_str),
            "-h" | "--help" => {
                println!(
                    "xcp storyboard compile -in <File.storyboard> -out <File.storyboardc> \
                     [-module <Swift module>]"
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
    let compiled = match storyboard::compile_texts(&document, &stem, module, is_base) {
        Ok(compiled) => compiled,
        Err(e) => {
            eprintln!("storyboard: {}: {e}", input.display());
            return 1;
        }
    };

    for warning in storyboard::warnings(&document, is_base) {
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
        let out = std::env::temp_dir().join("xcp_storyboard_out/Main.storyboardc");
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
}
