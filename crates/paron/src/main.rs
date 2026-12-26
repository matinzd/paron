//! The `paron` command line: argument parsing and the subcommands that are thin
//! wrappers over the library.
//!
//! Each subcommand parses its own flags, so a command that fails says what it
//! expected rather than what the whole tool accepts.

use paron::pbxproj;
use std::path::PathBuf;

/// The value that follows `flag`. A flag without one is an error, because to go on
/// is to do something other than what was asked.
fn value<'a>(arguments: &mut impl Iterator<Item = &'a String>, flag: &str) -> String {
    arguments.next().cloned().unwrap_or_else(|| {
        eprintln!("error: {flag} needs a value");
        std::process::exit(2);
    })
}

/// `paron resources --project <path> --target <name>`.
fn run_resources_command(args: &[String]) -> i32 {
    let mut project: Option<PathBuf> = None;
    let mut target: Option<String> = None;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--project" | "-project" => project = Some(value(&mut iter, arg).into()),
            "--target" | "-target" => target = Some(value(&mut iter, arg)),
            other => {
                eprintln!("paron resources: unexpected argument '{other}'");
                return 2;
            }
        }
    }
    let (Some(path), Some(target)) = (project, target) else {
        eprintln!("usage: paron resources --project <path> --target <name>");
        return 2;
    };
    match paron::swift_build::print_resources(&path, &target) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("paron resources: {error}");
            1
        }
    }
}

/// `paron tools <folder>`.
fn run_tools_command(args: &[String]) -> i32 {
    let [folder] = args else {
        eprintln!("usage: paron tools <folder>");
        return 2;
    };
    match paron::standin::install(folder.as_ref()) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("paron tools: {error}");
            1
        }
    }
}

/// `paron pif <project or workspace>`.
fn run_pif_command(args: &[String]) -> i32 {
    let (path, packages) = match args {
        [path] => (path, None),
        [path, option, folder] if option == "--packages" => (path, Some(folder.as_ref())),
        _ => {
            eprintln!("usage: paron pif <.xcodeproj or .xcworkspace> [--packages <folder>]");
            return 2;
        }
    };
    match paron::pif::read(path.as_ref(), packages, &paron::Scope::default()) {
        Ok(description) => {
            for warning in &description.warnings {
                eprintln!("warning: {warning}");
            }
            println!("{:#}", description.objects);
            0
        }
        Err(error) => {
            eprintln!("paron pif: {error}");
            1
        }
    }
}

/// `paron test --project <path> --target <name> [--device booted] [--sdk iphonesimulator]`.
fn run_test_command(args: &[String]) -> i32 {
    let mut project: Option<PathBuf> = None;
    let mut target: Option<String> = None;
    let mut device = "booted".to_string();
    let mut sdk = "iphonesimulator".to_string();
    let mut sdk_root: Option<PathBuf> = None;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--project" | "-project" => project = Some(value(&mut iter, arg).into()),
            "--target" | "-target" => target = Some(value(&mut iter, arg)),
            "--device" => device = value(&mut iter, arg),
            "--sdk" => sdk = value(&mut iter, arg),
            "--sdk-root" => sdk_root = Some(value(&mut iter, arg).into()),
            other => {
                eprintln!("paron test: unexpected argument '{other}'");
                return 2;
            }
        }
    }
    let Some(project_path) = project else {
        eprintln!("paron test: --project is required");
        return 2;
    };
    let Some(target_name) = target else {
        eprintln!("paron test: --target is required");
        return 2;
    };

    // Build the bundle through the same front end a normal build uses.
    let mut build_args: Vec<String> = vec![
        "-project".into(),
        project_path.to_string_lossy().into_owned(),
        "-target".into(),
        target_name.clone(),
        "-sdk".into(),
        sdk.clone(),
        // As the test action of a scheme does.
        "-configuration".into(),
        "Debug".into(),
        "build".into(),
    ];
    if let Some(root) = &sdk_root {
        build_args.push("--sdk-root".into());
        build_args.push(root.to_string_lossy().into_owned());
    }
    let build_status = paron::xcodebuild::run(&build_args);
    if build_status != 0 {
        return build_status;
    }

    let bundle = match paron::xcodebuild::test_bundle(&build_args) {
        Ok(bundle) => bundle,
        Err(error) => {
            eprintln!("paron test: {target_name}: {error}");
            return 1;
        }
    };
    if !bundle.exists() {
        eprintln!(
            "paron test: no test bundle at {} — is the target a unit-test bundle?",
            bundle.display()
        );
        return 1;
    }

    if !cfg!(target_os = "macos") {
        eprintln!(
            "paron test: the tests are in {}, and they run in the simulator, which needs a Mac \
             with Xcode",
            bundle.display()
        );
        return 1;
    }

    let developer_dir = std::env::var("DEVELOPER_DIR")
        .ok()
        .map(PathBuf::from)
        .or_else(|| {
            std::process::Command::new("xcode-select")
                .arg("-p")
                .output()
                .ok()
                .map(|out| PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()))
        });
    let Some(developer_dir) = developer_dir else {
        eprintln!("paron test: cannot find the developer directory (set DEVELOPER_DIR)");
        return 1;
    };
    let platform = if sdk.starts_with("iphonesimulator") {
        "iPhoneSimulator"
    } else {
        "iPhoneOS"
    };
    let Some(agent) = paron::test_runner::agent_path(&developer_dir, platform) else {
        eprintln!(
            "paron test: no xctest agent for {platform} under {}",
            developer_dir.display()
        );
        return 1;
    };

    match paron::test_runner::run_bundle(&agent, &device, &bundle) {
        Ok(summary) => {
            println!("{}", summary.output.trim_end());
            if summary.passed() {
                println!("\n{} test(s) passed.", summary.executed);
                0
            } else {
                println!(
                    "\n{} test(s) executed, {} failed.",
                    summary.executed, summary.failures
                );
                1
            }
        }
        Err(e) => {
            eprintln!("paron test: {e}");
            1
        }
    }
}

/// `paron project convert --project <path> [--out <file>]`.
fn run_project_command(args: &[String]) -> i32 {
    let Some(action) = args.first().map(String::as_str) else {
        eprintln!("usage: paron project convert --project <path> [--out <file>]");
        return 2;
    };
    if action != "convert" {
        eprintln!("paron project: unknown command '{action}'");
        return 2;
    }
    let mut project_path: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut iter = args.iter().skip(1);
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--project" | "-project" => project_path = Some(value(&mut iter, arg).into()),
            "--out" => out = Some(value(&mut iter, arg).into()),
            other => {
                eprintln!("paron project convert: unexpected argument '{other}'");
                return 2;
            }
        }
    }
    let Some(path) = project_path else {
        eprintln!("paron project convert: --project is required");
        return 2;
    };
    // A project directory holds `project.pbxproj`; a loose path is read as is.
    let source = if path.is_dir() {
        path.join("project.pbxproj")
    } else {
        path.clone()
    };
    let input = match std::fs::read(&source) {
        Ok(bytes) => bytes,
        Err(e) => {
            eprintln!(
                "paron project convert: cannot read {}: {e}",
                source.display()
            );
            return 1;
        }
    };
    let project = match pbxproj::PbxProject::parse(&input) {
        Ok(project) => project,
        Err(e) => {
            eprintln!(
                "paron project convert: cannot parse {}: {e}",
                source.display()
            );
            return 1;
        }
    };
    let destination = out.unwrap_or_else(|| {
        let dir = if path.is_dir() {
            path.clone()
        } else {
            source.parent().map(|p| p.to_path_buf()).unwrap_or_default()
        };
        dir.join(paron::xcproj::PROJECT_FILE)
    });
    let json = paron::xcproj::to_json(&project);
    if let Err(e) = std::fs::write(&destination, json) {
        eprintln!(
            "paron project convert: cannot write {}: {e}",
            destination.display()
        );
        return 1;
    }
    println!("wrote {}", destination.display());
    0
}

/// What `--help` prints.
fn help_text() -> String {
    let mut text = String::new();
    text.push_str("paron — a cross-platform, Xcode-compatible build tool\n\n");
    text.push_str(
        "usage: paron <subcommand>\n       paron --dump <project>\n       paron --version\n",
    );
    text.push_str("\nsubcommands:\n");
    for line in [
        "  xcodebuild <args>   the xcodebuild-compatible front end (build, clean,",
        "                      archive, -list, -showBuildSettings)",
        "  check               list what a build of a project does not support",
        "  test                build and run a test bundle",
        "  sdk <command>       SDK inventory, diff and stub preparation",
        "  storyboard compile  compile a .storyboard into a .storyboardc",
        "  nib <command>       dump a compiled nib, or edit one",
        "  project convert     write a project in the newer .xcproj format",
        "  resources           what a target ships, and what needs compiling",
        "  doctor              whether this machine can build",
    ] {
        text.push_str(line);
        text.push('\n');
    }
    text
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // A link with the name of one of Apple's tools makes paron take its place.
    let program = std::env::args().next().unwrap_or_default();
    if let Some(tool) = paron::standin::tool(&program) {
        std::process::exit(paron::standin::run_cli(tool, &args));
    }

    // `paron sdk ...` manages SDK/runtime inventories.
    if args.first().map(String::as_str) == Some("sdk") {
        std::process::exit(paron::sdk::run_cli(&args[1..]));
    }

    // `paron resources` lists what a target ships and what would need a compiler.
    if args.first().map(String::as_str) == Some("resources") {
        std::process::exit(run_resources_command(&args[1..]));
    }

    // `paron check` lists what a build does not support.
    if args.first().map(String::as_str) == Some("check") {
        std::process::exit(paron::xcodebuild::check(&args[1..]));
    }

    // `paron test` builds a test bundle and runs it in the simulator.
    if args.first().map(String::as_str) == Some("test") {
        std::process::exit(run_test_command(&args[1..]));
    }

    // `paron storyboard` compiles a storyboard into a .storyboardc.
    if args.first().map(String::as_str) == Some("storyboard") {
        std::process::exit(paron::ib::storyboardtool::run_cli(&args[1..]));
    }

    // `paron nib` reads a compiled nib, and can rewrite one.
    if args.first().map(String::as_str) == Some("nib") {
        std::process::exit(paron::ib::nibtool::run_cli(&args[1..]));
    }

    // `paron doctor` says whether this machine can build an iOS app.
    if args.first().map(String::as_str) == Some("doctor") {
        std::process::exit(paron::doctor::run_cli());
    }

    // `paron project convert --project X.xcodeproj` writes the project in the
    // newer `.xcproj` format.
    if args.first().map(String::as_str) == Some("project") {
        std::process::exit(run_project_command(&args[1..]));
    }

    // `paron pif` writes a project as the input of Swift Build.
    if args.first().map(String::as_str) == Some("pif") {
        std::process::exit(run_pif_command(&args[1..]));
    }

    // `paron tools` makes the folder of tools that Swift Build calls.
    if args.first().map(String::as_str) == Some("tools") {
        std::process::exit(run_tools_command(&args[1..]));
    }

    // `paron xcodebuild ...` speaks the familiar xcodebuild command line.
    if args.first().map(String::as_str) == Some("xcodebuild") {
        std::process::exit(paron::xcodebuild::run(&args[1..]));
    }

    let project_path = match args.as_slice() {
        [option] if option == "-h" || option == "--help" => {
            // To stdout, and tolerant of a closed pipe: `paron --help | head`
            // is how people read it, so neither stderr nor a panic will do.
            use std::io::Write;
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(help_text().as_bytes());
            let _ = out.flush();
            std::process::exit(0);
        }
        [option] if option == "--version" => {
            println!("paron {}", env!("CARGO_PKG_VERSION"));
            std::process::exit(0);
        }
        [option, project] if option == "--dump" => PathBuf::from(project),
        [option] if option == "--dump" => {
            eprintln!("error: {option} needs a value");
            std::process::exit(2);
        }
        [] => {
            eprintln!("error: no subcommand given (try --help)");
            std::process::exit(2);
        }
        [option, _, other, ..] if option == "--dump" => {
            eprintln!("error: unexpected argument '{other}' (try --help)");
            std::process::exit(2);
        }
        [other, ..] => {
            eprintln!("error: unexpected argument '{other}' (try --help)");
            std::process::exit(2);
        }
    };
    let (project, _) = paron::xcproj::open(&project_path).unwrap_or_else(|e| {
        eprintln!("error: {e}");
        std::process::exit(1);
    });
    println!("root object: {}", project.root_object_id);
    println!("objects: {}", project.objects.len());
    for isa in unique_isas(&project) {
        let count = project.objects_of_type(isa).len();
        println!("  {isa}: {count}");
    }
    println!("\ntargets:");
    for t in project.targets() {
        println!(
            "  {} (product type: {:?})",
            t.string("name").unwrap_or_default(),
            t.string("productType")
        );
    }
}

fn unique_isas(project: &pbxproj::PbxProject) -> Vec<&str> {
    let mut isas: Vec<&str> = project.objects.values().map(|o| o.isa.as_str()).collect();
    isas.sort();
    isas.dedup();
    isas
}
