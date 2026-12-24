//! `paron nib`: look at a compiled nib, or change one and write it back.
//!
//! Reading is what the decode gave; writing is only useful if what comes out
//! still loads, so the command exists to do both against a real file.

use std::path::Path;

use crate::ib::nib::{Nib, Value};

pub fn run_cli(args: &[String]) -> i32 {
    let mut path: Option<String> = None;
    let mut out: Option<String> = None;
    let mut replace: Option<(String, String)> = None;
    let mut dump = false;

    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "dump" => dump = true,
            "edit" => {}
            "-in" | "--in" => path = iter.next().cloned(),
            "-out" | "--out" => out = iter.next().cloned(),
            "--text" => {
                let value = iter.next().cloned().unwrap_or_default();
                match value.split_once('=') {
                    Some((old, new)) => replace = Some((old.to_string(), new.to_string())),
                    None => {
                        eprintln!("nib: --text takes old=new");
                        return 2;
                    }
                }
            }
            "-h" | "--help" => {
                println!("paron nib dump -in <file.nib>");
                println!("paron nib edit -in <file.nib> -out <file.nib> --text <old>=<new>");
                return 0;
            }
            other => {
                eprintln!("nib: unknown argument '{other}'");
                return 2;
            }
        }
    }

    let Some(path) = path else {
        eprintln!("nib: no -in given");
        return 2;
    };
    let data = match std::fs::read(Path::new(&path)) {
        Ok(data) => data,
        Err(e) => {
            eprintln!("nib: {path}: {e}");
            return 1;
        }
    };
    let mut nib = match Nib::parse(&data) {
        Ok(nib) => nib,
        Err(e) => {
            eprintln!("nib: {path}: {e}");
            return 1;
        }
    };

    if dump {
        print_dump(&path, &nib);
    }

    if let Some((old, new)) = replace {
        let mut replaced = 0;
        for attribute in &mut nib.values {
            if let Value::Bytes(bytes) = &attribute.value {
                if bytes == old.as_bytes() {
                    attribute.value = Value::Bytes(new.as_bytes().to_vec());
                    replaced += 1;
                }
            }
        }
        if replaced == 0 {
            eprintln!("nib: no value is exactly {old:?}");
            return 1;
        }
        let Some(out) = out else {
            eprintln!("nib: edit needs -out");
            return 2;
        };
        if let Err(e) = std::fs::write(&out, nib.write()) {
            eprintln!("nib: {out}: {e}");
            return 1;
        }
        println!("{replaced} value(s) replaced; wrote {out}");
    }
    0
}

fn print_dump(path: &str, nib: &Nib) {
    println!(
        "{path}: {} objects, {} keys, {} values, {} classes",
        nib.objects.len(),
        nib.keys.len(),
        nib.values.len(),
        nib.classes.len()
    );
    println!(
        "classes: {:?}",
        nib.classes
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>()
    );
    for (index, object) in nib.objects.iter().enumerate() {
        let attributes = nib.attributes_of(object);
        println!(
            "  object {index:2} {} ({} values)",
            nib.class_of(object).unwrap_or("?"),
            attributes.len()
        );
        for attribute in attributes {
            let key = nib
                .keys
                .get(attribute.key as usize)
                .map(|k| k.as_str())
                .unwrap_or("?");
            println!("    {key:34} {}", describe(&attribute.value));
        }
    }
}

fn describe(value: &Value) -> String {
    match value {
        Value::Small(value) => format!("{value}"),
        Value::Short(value) => format!("{value}"),
        Value::Long(value) => format!("{value}"),
        Value::Flag => "false".to_string(),
        Value::Empty => "true".to_string(),
        Value::Nil => "nil".to_string(),
        Value::Number(number) => format!("{number}"),
        Value::Double(number) => format!("{number}"),
        Value::Integer(number) => format!("{number}"),
        Value::Eight(bytes) => format!("8 bytes {}", hex(bytes)),
        Value::Bytes(bytes) => match std::str::from_utf8(bytes) {
            Ok(text) if text.chars().all(|c| !c.is_control()) => format!("{text:?}"),
            _ => format!("{} bytes {}", bytes.len(), hex(bytes)),
        },
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compiled(name: &str) -> String {
        crate::test_fixtures::fixture("StoryboardSample/compiled")
            .join(name)
            .display()
            .to_string()
    }

    #[test]
    fn dumping_a_nib_names_its_classes_and_values() {
        // The command is a way to ask what a nib holds without a compiler; the
        // check is that it reports the same structure the reader parsed.
        let path = compiled("VC-1-view-V-1.nib");
        let nib = Nib::parse(&std::fs::read(&path).unwrap()).unwrap();
        print_dump(&path, &nib);
        assert_eq!(nib.objects.len(), 29);
        assert!(
            nib.values
                .iter()
                .any(|a| matches!(&a.value, Value::Bytes(b) if b == b"From a storyboard"))
        );
    }

    #[test]
    fn editing_replaces_a_value_and_writes_a_readable_file() {
        let source = compiled("VC-1-view-V-1.nib");
        let out = std::env::temp_dir().join("paron_nib_edit.nib");
        let code = run_cli(&[
            "edit".into(),
            "-in".into(),
            source.clone(),
            "-out".into(),
            out.display().to_string(),
            "--text".into(),
            "From a storyboard=Edited".into(),
        ]);
        assert_eq!(code, 0, "edit failed");

        let written = std::fs::read(&out).unwrap();
        let nib = Nib::parse(&written).expect("the edited nib parses");
        assert!(
            nib.values
                .iter()
                .any(|a| matches!(&a.value, Value::Bytes(b) if b == b"Edited"))
        );
        // And it still round-trips: what we wrote is what a reader sees.
        assert_eq!(nib.write(), written);
    }

    #[test]
    fn editing_something_that_is_not_there_fails() {
        let source = compiled("UIViewController-VC-1.nib");
        let code = run_cli(&[
            "edit".into(),
            "-in".into(),
            source,
            "-out".into(),
            std::env::temp_dir()
                .join("paron_nib_missing.nib")
                .display()
                .to_string(),
            "--text".into(),
            "not present=whatever".into(),
        ]);
        assert_eq!(code, 1, "editing an absent value should fail");
    }
}
