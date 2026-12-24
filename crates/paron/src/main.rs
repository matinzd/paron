//! The `paron` command line: argument parsing and the subcommands that are thin
//! wrappers over the library.
//!
//! Each subcommand parses its own flags, so a command that fails says what it
//! expected rather than what the whole tool accepts.

use paron::command::{BuildTarget, Toolchain};
use paron::pbxproj;
use std::path::PathBuf;
use std::process::Command;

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
    let (project, base_dir) = match paron::xcproj::open(&path) {
        Ok(opened) => opened,
        Err(e) => {
            eprintln!("paron resources: {e}");
            return 1;
        }
    };
    paron::resources::run_cli(&project, &base_dir, &target)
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
    match paron::pif::read(path.as_ref(), packages) {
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
    let mut engine = "paron".to_string();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--project" | "-project" => project = Some(value(&mut iter, arg).into()),
            "--target" | "-target" => target = Some(value(&mut iter, arg)),
            "--engine" => engine = value(&mut iter, arg),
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
        "--engine".into(),
        engine.clone(),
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

    // Find the bundle the build produced.
    let base_dir = paron::xcproj::base_dir(&paron::xcproj::document(&project_path));
    let build = base_dir.join(".build");
    let platform = if sdk.starts_with("iphonesimulator") {
        "iPhoneSimulator"
    } else {
        "iPhoneOS"
    };
    let is_swift_build = engine == "swift-build";
    let products = if is_swift_build {
        let platform = platform.to_ascii_lowercase();
        build.join(format!("Build/Products/Debug-{platform}"))
    } else {
        build.join(&target_name)
    };
    let project = match paron::xcproj::open(&project_path) {
        Ok((project, _)) => project,
        Err(error) => {
            eprintln!("paron test: {error}");
            return 1;
        }
    };
    let bundle = match project.resolve_settings(&target_name, "Debug") {
        Ok(settings) => products.join(settings.text("FULL_PRODUCT_NAME")),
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
    let Some(agent) = paron::test_runner::agent_path(&developer_dir, platform) else {
        eprintln!(
            "paron test: no xctest agent for {platform} under {}",
            developer_dir.display()
        );
        return 1;
    };

    let folders = if is_swift_build {
        // All products are in one folder.
        std::path::absolute(&products).map(|folder| vec![folder])
    } else {
        paron::test_runner::product_folders(&project, &build, &target_name)
    };
    let folders = match folders {
        Ok(folders) => folders,
        Err(e) => {
            eprintln!("paron test: {e}");
            return 1;
        }
    };
    match paron::test_runner::run_bundle(&agent, &device, &folders, &bundle) {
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
    text.push_str("paron — build iOS apps from Xcode projects, on Linux and macOS\n\n");
    text.push_str("usage: paron [options] <project>\n\noptions:\n");
    for line in [
        "  --project <path>    the project to read (an .xcodeproj, .pbxproj or .xcproj)",
        "  --dump              print the parsed object model",
        "  --target <name>     resolve settings for this target",
        "  --config <name>     configuration (default: Debug)",
        "  --compile-db <out>  write compile_commands.json for the target",
        "  --build             compile + link the target",
        "  --run               build, then run the produced binary",
        "  --triple <triple>   LLVM target triple (default: derived)",
        "  --sdk <path>        SDK path (passed via -sdk)",
        "  --build-dir <path>  object/binary output directory (default: .build)",
        "  --swiftc <cmd>      Swift compiler command (e.g. \"xcrun swiftc\")",
        "  --clang <cmd>       C/ObjC compiler command",
        "  --link-arg <arg>    extra link flag (repeatable; e.g. -L, -l)",
        "  --objc-runtime <n>  Objective-C ABI; only apple is supported",
    ] {
        text.push_str(line);
        text.push('\n');
    }
    text.push_str("\nsubcommands:\n");
    for line in [
        "  xcodebuild <args>   the xcodebuild-compatible front end (build, clean,",
        "                      archive, -list, -showBuildSettings)",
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

    // `paron pif` writes a project as the input of Swift Build, for the trial of that engine.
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

    let mut project_path: Option<PathBuf> = None;
    let mut target: Option<String> = None;
    let mut config: Option<String> = None;
    let mut compile_db: Option<PathBuf> = None;
    let mut build = false;
    let mut run = false;
    let mut triple: Option<String> = None;
    let mut sdk: Option<PathBuf> = None;
    let mut build_dir: Option<PathBuf> = None;
    let mut swiftc_cmd: Option<String> = None;
    let mut clang_cmd: Option<String> = None;
    let mut link_args: Vec<String> = Vec::new();
    let mut objc_runtime = paron::command::ObjcRuntime::default();
    let mut dump = false;

    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                // To stdout, and tolerant of a closed pipe: `paron --help | head`
                // is how people read it, so neither stderr nor a panic will do.
                use std::io::Write;
                let mut out = std::io::stdout().lock();
                let _ = out.write_all(help_text().as_bytes());
                let _ = out.flush();
                std::process::exit(0);
            }
            "--dump" => dump = true,
            "--target" => target = Some(value(&mut iter, arg)),
            "--config" => config = Some(value(&mut iter, arg)),
            "--compile-db" => compile_db = Some(value(&mut iter, arg).into()),
            "--build" => build = true,
            // There is nothing to run without a build.
            "--run" => {
                build = true;
                run = true;
            }
            "--triple" => triple = Some(value(&mut iter, arg)),
            "--sdk" => sdk = Some(value(&mut iter, arg).into()),
            "--build-dir" => build_dir = Some(value(&mut iter, arg).into()),
            "--swiftc" => swiftc_cmd = Some(value(&mut iter, arg)),
            "--clang" => clang_cmd = Some(value(&mut iter, arg)),
            "--objc-runtime" => {
                let name = value(&mut iter, arg);
                match paron::command::ObjcRuntime::parse(&name) {
                    Some(runtime) => objc_runtime = runtime,
                    None => {
                        eprintln!(
                            "error: unknown Objective-C runtime '{name}' (only 'apple' is supported)"
                        );
                        std::process::exit(2);
                    }
                }
            }
            "--link-arg" => link_args.push(value(&mut iter, arg)),
            // Also accept the `--link-arg=<value>` spelling.
            a if a.starts_with("--link-arg=") => {
                link_args.push(a["--link-arg=".len()..].to_string());
            }
            "--project" => project_path = Some(value(&mut iter, arg).into()),
            path if project_path.is_none() && !path.starts_with('-') => {
                project_path = Some(PathBuf::from(path));
            }
            other => {
                eprintln!("error: unexpected argument '{other}' (try --help)");
                std::process::exit(2);
            }
        }
    }

    let project_path = match project_path {
        Some(p) => p,
        None => {
            eprintln!("error: no project given (try --help)");
            std::process::exit(2);
        }
    };

    let (project, base_dir) = paron::xcproj::open(&project_path).unwrap_or_else(|e| {
        eprintln!("error: {e}");
        std::process::exit(1);
    });

    if dump {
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
        return;
    }

    let target_name = target.unwrap_or_else(|| {
        project
            .targets()
            .first()
            .and_then(|t| t.string("name"))
            .unwrap_or_else(|| "main".to_string())
    });
    let config_name = config.unwrap_or_else(|| "Debug".to_string());

    let resolve = |scope: &paron::Scope| {
        project
            .resolve_settings_in(&target_name, &config_name, scope)
            .unwrap_or_else(|e| {
                eprintln!("error: {e}");
                std::process::exit(1);
            })
    };
    // What to build for can come from the settings, and they in turn depend on it.
    let resolved = resolve(&paron::Scope {
        project_dir: base_dir.clone(),
        ..paron::Scope::default()
    });

    // Compile commands run in the project's directory, so nothing they name may be
    // relative to this one.
    let absolute = |path: PathBuf| std::path::absolute(&path).unwrap_or(path);
    let build_target = make_build_target(&resolved, triple, sdk.map(absolute), objc_runtime);
    let out_build_dir = absolute(build_dir.unwrap_or_else(|| base_dir.join(".build")));
    let products_dir = out_build_dir.join(&target_name);
    let resolved = resolve(&paron::Scope::new(&base_dir, &products_dir, &build_target));
    let toolchain = Toolchain {
        swiftc: swiftc_cmd
            .as_deref()
            .map(split_command)
            .unwrap_or_else(|| vec!["swiftc".to_string()]),
        clang: clang_cmd
            .as_deref()
            .map(split_command)
            .unwrap_or_else(|| vec!["clang".to_string()]),
    };

    if let Some(out_path) = compile_db {
        std::fs::create_dir_all(out_build_dir.join(&target_name)).unwrap_or_else(|e| {
            eprintln!("error: cannot create build dir: {e}");
            std::process::exit(1);
        });
        let entries = paron::command::build_compile_db(
            &project.sources_to_build(&base_dir, &resolved),
            &base_dir,
            &out_build_dir,
            &target_name,
            &resolved,
            &build_target,
            &toolchain,
            &paron::command::ExtraArguments::default(),
        )
        .unwrap_or_else(|e| {
            eprintln!("error: write the compile database: {e}");
            std::process::exit(1);
        });
        let json = serde_json::to_string_pretty(&entries).unwrap_or_else(|e| {
            eprintln!("error: serialize compile db: {e}");
            std::process::exit(1);
        });
        std::fs::write(&out_path, json).unwrap_or_else(|e| {
            eprintln!("error: write {}: {e}", out_path.display());
            std::process::exit(1);
        });
        println!(
            "wrote {} compile entries to {}",
            entries.len(),
            out_path.display()
        );
        return;
    }

    if build {
        let executor = paron::executor::Executor {
            sign_options: paron::sign::SignOptions::default(),
            toolchain: toolchain.clone(),
            extra_link_args: link_args.clone(),
            ..paron::executor::Executor::default()
        };
        let output = executor
            .build_with_dependencies(
                &project,
                &base_dir,
                &out_build_dir,
                &target_name,
                &config_name,
                &build_target,
                run,
            )
            .unwrap_or_else(|e| {
                eprintln!("error: {e}");
                std::process::exit(1);
            });

        match &output.app_bundle {
            Some(bundle) if bundle.path.extension().is_some_and(|it| it != "framework") => {
                println!("app bundle: {}", bundle.path.display());
            }
            Some(bundle) => println!("built: {}", bundle.path.display()),
            None => println!("built: {}", output.exe_path.display()),
        }
        if let Some(stdout) = &output.run_stdout {
            println!("--- program output ---");
            println!("{stdout}");
        }
        return;
    }

    println!("target: {}", resolved.target);
    println!("configuration: {}", resolved.configuration);
    println!("settings ({}):", resolved.settings.len());
    for (key, value) in &resolved.settings {
        println!("  {key} = {value}");
    }
}

/// Construct a `BuildTarget`, deriving the triple and SDK path when not given.
fn make_build_target(
    settings: &paron::ResolvedSettings,
    triple: Option<String>,
    sdk: Option<PathBuf>,
    objc_runtime: paron::command::ObjcRuntime,
) -> BuildTarget {
    let triple = triple
        .or_else(|| derive_triple(settings))
        .unwrap_or_else(|| {
            eprintln!("error: no --triple given and could not derive one from settings");
            std::process::exit(1);
        });
    let sdk_path = sdk.or_else(|| resolve_sdk_from_settings(settings));
    BuildTarget {
        triple,
        sdk_path,
        objc_runtime,
    }
}

/// The host architecture as it appears in an LLVM triple (aarch64 -> arm64).
fn host_arch() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "arm64",
        other => other,
    }
}

/// Derive an LLVM triple from the resolved settings (iOS or macOS).
fn derive_triple(settings: &paron::ResolvedSettings) -> Option<String> {
    let sdkroot = settings.non_empty("SDKROOT")?;
    let arch = host_arch();
    match sdkroot {
        "iphoneos" => {
            // A device runs arm64 whatever the build host is.
            let v = settings.non_empty("IPHONEOS_DEPLOYMENT_TARGET")?;
            Some(format!("arm64-apple-ios{v}"))
        }
        "iphonesimulator" => {
            let v = settings.non_empty("IPHONEOS_DEPLOYMENT_TARGET")?;
            Some(format!("{arch}-apple-ios{v}-simulator"))
        }
        "macosx" => {
            let v = settings.non_empty("MACOSX_DEPLOYMENT_TARGET")?;
            Some(format!("{arch}-apple-macosx{v}"))
        }
        _ => None,
    }
}

/// Resolve the SDK path for the settings' SDKROOT via `xcrun` (macOS only).
fn resolve_sdk_from_settings(settings: &paron::ResolvedSettings) -> Option<PathBuf> {
    let sdkroot = settings.non_empty("SDKROOT")?;
    let flag = match sdkroot {
        "iphoneos" | "iphonesimulator" | "macosx" => sdkroot,
        _ => return None,
    };
    let out = Command::new("xcrun")
        .args(["--sdk", flag, "--show-sdk-path"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()))
}

/// Split a command string into an argv on whitespace, so `"xcrun swiftc"`
/// becomes `["xcrun", "swiftc"]`. Paths with spaces are not supported.
fn split_command(cmd: &str) -> Vec<String> {
    let mut argv: Vec<String> = cmd.split_whitespace().map(|s| s.to_string()).collect();
    // A bare name is looked up on `PATH`; a path has to survive the change of
    // directory a compile command runs in.
    if let Some(program) = argv.first_mut().filter(|program| program.contains('/'))
        && let Ok(path) = std::path::absolute(&*program)
    {
        *program = path.to_string_lossy().into_owned();
    }
    argv
}

fn unique_isas(project: &pbxproj::PbxProject) -> Vec<&str> {
    let mut isas: Vec<&str> = project.objects.values().map(|o| o.isa.as_str()).collect();
    isas.sort();
    isas.dedup();
    isas
}
