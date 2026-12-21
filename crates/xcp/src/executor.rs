//! The build executor: resolves a target, compiles its sources in parallel,
//! links them into an executable, and optionally runs it.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::command::{BuildTarget, Lang, Toolchain, compile_arguments, language_of};
use crate::pbxproj::{PbxProject, ResolveError, SettingValue};

/// Errors that can occur during a build.
/// The files a script phase reads and writes, from its paths and its
/// `.xcfilelist` files.
///
/// Paths are relative to the project unless they say otherwise, and build
/// settings in them are expanded the way a script's environment would be.
pub fn script_paths(
    phase: &crate::pbxproj::ScriptPhase,
    project_dir: &Path,
    products_dir: &Path,
    target: &str,
    configuration: &str,
) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let expand = |text: &str| -> PathBuf {
        let text = text
            .replace("$(SRCROOT)", &project_dir.to_string_lossy())
            .replace("${SRCROOT}", &project_dir.to_string_lossy())
            .replace("$(PROJECT_DIR)", &project_dir.to_string_lossy())
            .replace("${PROJECT_DIR}", &project_dir.to_string_lossy())
            .replace("$(BUILT_PRODUCTS_DIR)", &products_dir.to_string_lossy())
            .replace("${BUILT_PRODUCTS_DIR}", &products_dir.to_string_lossy())
            .replace("$(TARGET_BUILD_DIR)", &products_dir.to_string_lossy())
            .replace("${TARGET_BUILD_DIR}", &products_dir.to_string_lossy())
            .replace("$(TARGET_NAME)", target)
            .replace("${TARGET_NAME}", target)
            .replace("$(CONFIGURATION)", configuration)
            .replace("${CONFIGURATION}", configuration);
        let path = PathBuf::from(text);
        if path.is_absolute() {
            path
        } else {
            project_dir.join(path)
        }
    };

    let collect = |paths: &[String], lists: &[String]| -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = paths.iter().map(|path| expand(path)).collect();
        for list in lists {
            let list_path = expand(list);
            let Ok(contents) = std::fs::read_to_string(&list_path) else {
                continue;
            };
            for line in contents.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                out.push(expand(line));
            }
        }
        out
    };

    (
        collect(&phase.input_paths, &phase.input_file_lists),
        collect(&phase.output_paths, &phase.output_file_lists),
    )
}

/// Whether a phase can be skipped: it declared outputs, they all exist, and none
/// of its inputs is newer than them.
///
/// A phase that declares no outputs is never skipped — it may produce something
/// the build cannot see, and running it is the safe answer.
pub fn script_is_up_to_date(inputs: &[PathBuf], outputs: &[PathBuf]) -> bool {
    if outputs.is_empty() {
        return false;
    }
    let mut newest_output = None;
    for output in outputs {
        let Ok(modified) = std::fs::metadata(output).and_then(|meta| meta.modified()) else {
            return false;
        };
        newest_output = Some(
            newest_output.map_or(modified, |newest: std::time::SystemTime| {
                newest.max(modified)
            }),
        );
    }
    let Some(newest_output) = newest_output else {
        return false;
    };
    for input in inputs {
        let Ok(modified) = std::fs::metadata(input).and_then(|meta| meta.modified()) else {
            // A missing input means the phase cannot be judged stale.
            return false;
        };
        if modified > newest_output {
            return false;
        }
    }
    true
}

/// An iOS device target, as opposed to the simulator or the host.
fn is_ios_device(target: &BuildTarget) -> bool {
    target.triple.contains("-apple-ios") && !target.triple.ends_with("-simulator")
}

#[derive(Debug)]
pub enum BuildError {
    /// Settings resolution failed.
    Resolve(ResolveError),
    /// The target has no source files.
    NoSources(String),
    /// Sources that need a compiler this tool does not have.
    UncompiledSources(Vec<(String, &'static str)>),
    /// One or more compile commands failed.
    Compile(Vec<String>),
    /// The link step failed.
    Link(String),
    /// Assembling the `.app` bundle failed.
    Package(String),
    /// The Swift toolchain cannot read the SDK's Swift modules.
    SwiftToolchain(String),
    /// A shell script phase failed.
    Script(String),
    /// Running the produced binary failed.
    Run(String),
    /// Filesystem or process error.
    Io(std::io::Error),
}

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BuildError::Resolve(e) => write!(f, "resolve settings: {e}"),
            BuildError::NoSources(t) => write!(f, "target '{t}' has no compilable sources"),
            BuildError::UncompiledSources(files) => {
                write!(f, "these sources need a compiler that is not implemented:")?;
                for (path, what) in files {
                    write!(f, "\n  {path} — needs {what}")?;
                }
                write!(
                    f,
                    "\n\nset XCP_IGNORE_UNCOMPILED_SOURCES=1 to build without them"
                )
            }
            BuildError::Compile(errors) => {
                write!(f, "compilation failed:\n{}", errors.join("\n"))
            }
            BuildError::Link(msg) => write!(f, "link failed: {msg}"),
            BuildError::Package(msg) => write!(f, "packaging failed: {msg}"),
            BuildError::SwiftToolchain(msg) => write!(f, "swift toolchain: {msg}"),
            BuildError::Script(msg) => write!(f, "script phase failed: {msg}"),
            BuildError::Run(msg) => write!(f, "run failed: {msg}"),
            BuildError::Io(e) => write!(f, "i/o error: {e}"),
        }
    }
}

impl std::error::Error for BuildError {}

impl From<ResolveError> for BuildError {
    fn from(e: ResolveError) -> Self {
        BuildError::Resolve(e)
    }
}

impl From<std::io::Error> for BuildError {
    fn from(e: std::io::Error) -> Self {
        BuildError::Io(e)
    }
}

/// The result of a successful build.
#[derive(Debug)]
pub struct BuildOutput {
    /// Path to the produced executable.
    pub exe_path: PathBuf,
    /// The `.app` bundle, when the target is an application.
    pub app_bundle: Option<crate::package::AppBundle>,
    /// The executable's stdout, if it was run (`--run`).
    pub run_stdout: Option<String>,
}

/// Runs builds for a target.
#[derive(Debug, Clone, Default)]
pub struct Executor {
    pub toolchain: Toolchain,
    /// How to sign what is packaged: ad-hoc by default.
    pub sign_options: crate::sign::SignOptions,
    /// Extra flags appended to the link command (library paths, `-l` flags,
    /// `-Wl,--whole-archive`, ...). Populated by the CLI's `--link-arg`.
    pub extra_link_args: Vec<String>,
    /// Extra `-I` directories for compilation: where a local package's modules
    /// were built.
    pub extra_include_dirs: Vec<PathBuf>,
}

impl Executor {
    /// Build `target_name` **and everything it depends on**, dependencies first.
    ///
    /// A static-library dependency is compiled and archived, and its archive is
    /// handed to the dependent target's link line; an application dependency is
    /// built for its side effects (resources, bundles) but not linked.
    #[expect(
        clippy::too_many_arguments,
        reason = "a build needs its project, directories, target and configuration"
    )]
    pub fn build_with_dependencies(
        &self,
        project: &crate::pbxproj::PbxProject,
        base_dir: &Path,
        build_dir: &Path,
        target_name: &str,
        config_name: &str,
        build_target: &BuildTarget,
        run: bool,
    ) -> Result<BuildOutput, BuildError> {
        let order = project.build_order(target_name);
        let mut libraries: Vec<PathBuf> = Vec::new();
        let mut library_dirs: Vec<PathBuf> = Vec::new();

        for name in &order {
            if name == target_name {
                continue;
            }
            let archive = self.build_library(
                project,
                base_dir,
                build_dir,
                name,
                config_name,
                build_target,
            )?;
            if let Some(path) = archive {
                if let Some(dir) = path.parent() {
                    library_dirs.push(dir.to_path_buf());
                }
                libraries.push(path);
            }
        }

        let mut executor = self.clone();
        // A local package is part of the project: its targets become modules to
        // import and libraries to link.
        let swiftc = std::path::Path::new(&self.toolchain.swiftc[0]);
        let packages = crate::swiftpm::build_local_packages(
            project,
            base_dir,
            build_dir,
            &build_target.triple,
            build_target.sdk_path.as_deref(),
            swiftc,
        )
        .map_err(BuildError::SwiftToolchain)?;
        executor
            .extra_include_dirs
            .extend(packages.module_dirs.iter().cloned());
        for library in &packages.libraries {
            executor.extra_link_args.push(library.display().to_string());
        }
        for dir in &library_dirs {
            executor
                .extra_link_args
                .push(format!("-L{}", dir.display()));
        }
        for library in &libraries {
            // `libName.a` is what the linker wants as `-lName`.
            if let Some(stem) = library.file_name().and_then(|n| n.to_str()) {
                let stem = stem.strip_prefix("lib").unwrap_or(stem);
                let stem = stem.strip_suffix(".a").unwrap_or(stem);
                executor.extra_link_args.push(format!("-l{stem}"));
            }
        }

        executor.build(
            project,
            base_dir,
            build_dir,
            target_name,
            config_name,
            build_target,
            run,
        )
    }

    /// Build `name` as a static library and return its archive, or build it for
    /// its side effects and return nothing.
    pub fn build_library(
        &self,
        project: &crate::pbxproj::PbxProject,
        base_dir: &Path,
        build_dir: &Path,
        name: &str,
        config_name: &str,
        build_target: &BuildTarget,
    ) -> Result<Option<PathBuf>, BuildError> {
        let settings = project.resolve_settings_in(name, config_name, base_dir)?;
        let sources = project.resolve_sources(base_dir, name);
        if sources.is_empty() {
            return Ok(None); // nothing to compile: an aggregate or resource target
        }
        let target_dir = build_dir.join(name);
        std::fs::create_dir_all(&target_dir)?;
        Self::check_swift_toolchain(&sources, build_target, &self.toolchain)?;
        let objects = self.compile(&sources, &settings, build_target, &target_dir, base_dir)?;

        if !project.is_static_library(name) {
            return Ok(None);
        }

        // Archive the objects where the dependent target can find them.
        let product = settings
            .settings
            .get("PRODUCT_NAME")
            .and_then(|v| match v {
                SettingValue::Str(s) => Some(s.as_str()),
                _ => None,
            })
            .unwrap_or(name);
        let archive = target_dir.join(format!("lib{product}.a"));
        let status = Command::new("ar")
            .arg("rcs")
            .arg(&archive)
            .args(&objects)
            .status()
            .map_err(|e| BuildError::Link(format!("ar: {e}")))?;
        if !status.success() {
            return Err(BuildError::Link(
                "archiving a static library failed".to_string(),
            ));
        }
        Ok(Some(archive))
    }

    /// Build `target_name` under `config_name`, compiling sources in parallel
    /// and linking them. If `run` is true, execute the binary and capture its
    /// stdout.
    #[expect(
        clippy::too_many_arguments,
        reason = "a build needs its project, directories, target and configuration"
    )]
    pub fn build(
        &self,
        project: &PbxProject,
        base_dir: &Path,
        build_dir: &Path,
        target_name: &str,
        config_name: &str,
        build_target: &BuildTarget,
        run: bool,
    ) -> Result<BuildOutput, BuildError> {
        let settings = project.resolve_settings_in(target_name, config_name, base_dir)?;

        let sources = project.resolve_sources(base_dir, target_name);
        if sources.is_empty() {
            return Err(BuildError::NoSources(target_name.to_string()));
        }

        let target_dir = build_dir.join(target_name);
        std::fs::create_dir_all(&target_dir)?;

        // Script phases that come before the sources phase generate code; the
        // ones after it work on the bundle and run once it exists.
        self.run_script_phases(
            project,
            base_dir,
            &target_dir,
            target_name,
            config_name,
            build_target,
            true,
        )?;

        // Swift for a device needs a toolchain that matches the SDK's Swift
        // version: the interfaces Apple ships cannot be read by an older or
        // unrelated compiler, and the failure is otherwise a wall of module
        // errors.
        Self::check_swift_toolchain(&sources, build_target, &self.toolchain)?;

        let objects = self.compile(&sources, &settings, build_target, &target_dir, base_dir)?;

        // The executable is named after PRODUCT_NAME (falling back to target).
        let exe_name = settings
            .settings
            .get("PRODUCT_NAME")
            .and_then(|v| match v {
                SettingValue::Str(s) => Some(s.as_str()),
                _ => None,
            })
            .unwrap_or(target_name);
        let exe_path = target_dir.join(exe_name);

        // A target with Swift sources must link through swiftc (for the Swift
        // runtime); a pure C/Objective-C target links through clang.
        let use_clang = !sources.iter().any(|s| language_of(&s.path) == Lang::Swift);
        // What the target's frameworks phase asks for, then the project's own
        // linker flags, then anything from the command line.
        // Linking for a device needs an LLVM Mach-O linker; without one the
        // compiler would fall back to the host `ld` and complain about Mach-O
        // flags, which says nothing about the real problem.
        if is_ios_device(build_target)
            && !cfg!(target_os = "macos")
            && crate::ios::find_macho_linker().is_none()
        {
            return Err(BuildError::Link(
                "no Mach-O linker (ld64.lld) found: install lld, put it on PATH, or \
                 set XCP_LD64_LLD to the directory that holds it"
                    .to_string(),
            ));
        }

        // An `.xcframework` needs its slice chosen for what is being built.
        let platform_arch = build_target.triple.split('-').next().map(|arch| {
            (
                "ios".to_string(),
                if arch == "aarch64" {
                    "arm64".to_string()
                } else {
                    arch.to_string()
                },
                build_target.triple.contains("-simulator"),
            )
        });
        let slice = platform_arch
            .as_ref()
            .map(|(platform, arch, simulator)| (platform.as_str(), arch.as_str(), *simulator));
        let mut link_args = project.resolve_frameworks_for(base_dir, target_name, slice);
        link_args.extend(self.extra_link_args.iter().cloned());
        let link_argv = crate::command::link_arguments_for(
            &settings,
            build_target,
            &self.toolchain,
            &objects,
            &exe_path,
            base_dir,
            use_clang,
            &link_args,
            Self::is_test_bundle(project, target_name),
        );
        let status = Command::new(&link_argv[0])
            .args(&link_argv[1..])
            .status()
            .map_err(|e| BuildError::Link(e.to_string()))?;
        if !status.success() {
            return Err(BuildError::Link(format!("exit status {:?}", status.code())));
        }

        // An application product is more than its executable: assemble the
        // bundle a device expects.
        let app_bundle = if Self::is_application(project, target_name)
            || Self::is_test_bundle(project, target_name)
        {
            let info_plist =
                settings
                    .settings
                    .get("INFOPLIST_FILE")
                    .and_then(|value| match value {
                        SettingValue::Str(path) => Some(base_dir.join(path)),
                        _ => None,
                    });
            let resources = project.resolve_resources(base_dir, target_name);
            // Resource kinds that need a compiler of their own are reported by
            // the packager, which is where they are copied.
            let mut settings_pairs = settings
                .settings
                .iter()
                .filter_map(|(key, value)| match value {
                    SettingValue::Str(text) => Some((key.clone(), text.clone())),
                    _ => None,
                })
                .collect::<Vec<_>>();
            // `$(PRODUCT_MODULE_NAME)` reaches `Info.plist` — Swift's
            // `NSPrincipalClass` is written that way — and Xcode derives it from
            // the product name rather than storing it.
            if !settings_pairs
                .iter()
                .any(|(key, _)| key == "PRODUCT_MODULE_NAME")
            {
                let module = crate::package::product_module_name(exe_name);
                settings_pairs.push(("PRODUCT_MODULE_NAME".to_string(), module));
            }

            // The platform and deployment target, which the bundle's Info.plist
            // has to record for the system to launch it.
            let platform = if build_target.triple.contains("-simulator") {
                "iPhoneSimulator"
            } else {
                "iPhoneOS"
            };
            let minimum_os = settings
                .settings
                .get("IPHONEOS_DEPLOYMENT_TARGET")
                .and_then(|value| match value {
                    SettingValue::Str(text) => Some(text.clone()),
                    _ => None,
                })
                .unwrap_or_else(|| {
                    build_target
                        .triple
                        .split("-ios")
                        .nth(1)
                        .map(|rest| {
                            rest.chars()
                                .take_while(|c| c.is_ascii_digit() || *c == '.')
                                .collect::<String>()
                        })
                        .unwrap_or_default()
                });
            let families: Vec<u32> = settings
                .settings
                .get("TARGETED_DEVICE_FAMILY")
                .and_then(|value| match value {
                    SettingValue::Str(text) => Some(text.clone()),
                    _ => None,
                })
                .map(|text| {
                    text.split(',')
                        .filter_map(|part| part.trim().parse::<u32>().ok())
                        .collect()
                })
                .unwrap_or_else(|| vec![1]);

            let spec = crate::package::BundleSpec {
                name: exe_name,
                executable: &exe_path,
                info_plist: info_plist.as_deref(),
                resources: &resources,
                settings: &settings_pairs,
                destination: &target_dir,
                platform: Some(platform),
                minimum_os: Some(&minimum_os),
                device_families: &families,
                copy_files: &project.resolve_copy_files_for(base_dir, target_name, slice),
                bundle_extension: if Self::is_test_bundle(project, target_name) {
                    "xctest"
                } else {
                    "app"
                },
                package_type: if Self::is_test_bundle(project, target_name) {
                    "BNDL"
                } else {
                    "APPL"
                },
            };
            let bundle =
                crate::package::assemble(&spec).map_err(|e| BuildError::Package(e.to_string()))?;
            // Scripts that come after the sources phase work on the bundle, so
            // they run once it exists and before it is sealed.
            self.run_script_phases(
                project,
                base_dir,
                &target_dir,
                target_name,
                config_name,
                build_target,
                false,
            )?;
            crate::package::sign_bundle(&bundle, &self.sign_options)
                .map_err(|e| BuildError::Package(format!("signing: {e}")))?;
            Some(bundle)
        } else {
            None
        };

        let run_stdout = if run {
            let output = Command::new(&exe_path)
                .current_dir(&target_dir)
                .output()
                .map_err(|e| BuildError::Run(e.to_string()))?;
            Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
        } else {
            None
        };

        Ok(BuildOutput {
            exe_path,
            app_bundle,
            run_stdout,
        })
    }

    /// Whether `target_name` produces a test bundle.
    fn is_test_bundle(project: &crate::pbxproj::PbxProject, target_name: &str) -> bool {
        project
            .target(target_name)
            .and_then(|t| t.string("productType"))
            .map(|product_type| product_type.ends_with(".bundle.unit-test"))
            .unwrap_or(false)
    }

    /// Whether `target_name` produces an application (a bundle) rather than a
    /// plain executable.
    fn is_application(project: &crate::pbxproj::PbxProject, target_name: &str) -> bool {
        project
            .target(target_name)
            .and_then(|t| t.string("productType"))
            .map(|product_type| product_type.ends_with(".application"))
            .unwrap_or(false)
    }

    /// Run a target's shell script phases.
    ///
    /// A project's scripts are part of its build, so they run by default — the
    /// same trust model as Xcode. `XCP_SKIP_SCRIPTS=1` skips them, which is what
    /// a sandboxed or auditing build wants.
    #[expect(
        clippy::too_many_arguments,
        reason = "a script phase is run with the target's build context"
    )]
    fn run_script_phases(
        &self,
        project: &crate::pbxproj::PbxProject,
        base_dir: &Path,
        target_dir: &Path,
        target_name: &str,
        config_name: &str,
        build_target: &BuildTarget,
        before_sources: bool,
    ) -> Result<(), BuildError> {
        if std::env::var_os("XCP_SKIP_SCRIPTS").is_some() {
            return Ok(());
        }
        // A script runs from the project directory, so the paths it is given
        // must be absolute: a relative BUILT_PRODUCTS_DIR would resolve against
        // the project and write the output somewhere else entirely.
        let absolute = |path: &Path| -> PathBuf {
            path.canonicalize().unwrap_or_else(|_| {
                std::env::current_dir()
                    .map(|cwd| cwd.join(path))
                    .unwrap_or_else(|_| path.to_path_buf())
            })
        };
        let project_dir = absolute(base_dir);
        let products_dir = absolute(target_dir);

        for phase in project.script_phase_details(target_name) {
            if phase.before_sources != before_sources {
                continue;
            }
            let name = phase.name.clone();
            let script = phase.script.clone();
            // A phase that declares its inputs and outputs is only run when
            // something it reads has changed — the same rule Xcode applies.
            let (inputs, outputs) = script_paths(
                &phase,
                &project_dir,
                &products_dir,
                target_name,
                config_name,
            );
            if script_is_up_to_date(&inputs, &outputs) {
                eprintln!("xcp: skipping script phase '{name}' (up to date)");
                continue;
            }
            eprintln!("xcp: running script phase '{name}'");
            let status = Command::new("/bin/sh")
                .arg("-c")
                .arg(&script)
                .current_dir(&project_dir)
                .env("ACTION", "build")
                .env("CONFIGURATION", config_name)
                .env("TARGET_NAME", target_name)
                .env("SRCROOT", &project_dir)
                .env("PROJECT_DIR", &project_dir)
                .env("BUILT_PRODUCTS_DIR", &products_dir)
                .env("TARGET_BUILD_DIR", &products_dir)
                .env(
                    "PLATFORM_NAME",
                    if build_target.triple.contains("-simulator") {
                        "iphonesimulator"
                    } else {
                        "iphoneos"
                    },
                )
                .status()
                .map_err(|e| BuildError::Script(format!("{name}: {e}")))?;
            if !status.success() {
                return Err(BuildError::Script(format!(
                    "'{name}' exited with {:?}",
                    status.code()
                )));
            }
        }
        Ok(())
    }

    /// Refuse to start a Swift-for-iOS build with a toolchain that cannot read
    /// the SDK's Swift modules: the alternative is a wall of module errors.
    fn check_swift_toolchain(
        sources: &[crate::pbxproj::SourceFile],
        target: &BuildTarget,
        toolchain: &Toolchain,
    ) -> Result<(), BuildError> {
        if !sources.iter().any(|s| language_of(&s.path) == Lang::Swift) {
            return Ok(());
        }
        let Some(sdk_path) = &target.sdk_path else {
            return Ok(());
        };
        if !crate::command::is_ios_triple(&target.triple) {
            return Ok(());
        }
        let Some(sdk) = crate::ios::IosSdk::open(sdk_path) else {
            return Ok(());
        };
        let Some(swift) = crate::ios::SwiftToolchain::for_sdk(&sdk) else {
            return Err(BuildError::SwiftToolchain(format!(
                "no Swift modules found for the SDK at {} — set SWIFT_RESOURCE_DIR to the \
             toolchain's usr/lib/swift directory",
                sdk.root.display()
            )));
        };
        let swiftc = std::path::Path::new(&toolchain.swiftc[0]);
        if let Some(false) = swift.version_matches(swiftc) {
            let expected = swift.expected_version.as_deref().unwrap_or("(unknown)");
            // The version is not the whole story: an SDK's interfaces name the
            // compiler that built them, and a toolchain with the same number but a
            // different build identity cannot read them.
            let identity = match &swift.expected_tag {
                Some(tag) => format!("built by {tag}"),
                None => "of a matching version".to_string(),
            };
            return Err(BuildError::SwiftToolchain(format!(
                "{} cannot read the SDK's Swift {} modules ({}); install the toolchain \
             that built the SDK and put its swiftc on PATH",
                toolchain.swiftc[0], expected, identity
            )));
        }
        Ok(())
    }

    /// Compile each source to its own object file, running the compile
    /// commands in parallel. Returns the object paths in source order.
    fn compile(
        &self,
        sources: &[crate::pbxproj::SourceFile],
        settings: &crate::pbxproj::ResolvedSettings,
        target: &BuildTarget,
        obj_dir: &Path,
        base_dir: &Path,
    ) -> Result<Vec<PathBuf>, BuildError> {
        // A source nothing here can compile is a broken app rather than a
        // smaller build, so it stops the build unless it is explicitly ignored.
        if std::env::var_os("XCP_IGNORE_UNCOMPILED_SOURCES").is_none() {
            let offenders = crate::command::uncompiled_sources(sources);
            if !offenders.is_empty() {
                return Err(BuildError::UncompiledSources(offenders));
            }
        }

        let mut jobs: Vec<(PathBuf, Vec<String>)> = Vec::with_capacity(sources.len());
        for source in sources {
            let stem = source
                .path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("out");
            let obj_path = obj_dir.join(format!("{stem}.o"));
            if let Some(mut argv) = compile_arguments(
                source,
                settings,
                target,
                &self.toolchain,
                &obj_path,
                base_dir,
            ) {
                for dir in &self.extra_include_dirs {
                    argv.push(format!("-I{}", dir.display()));
                }
                jobs.push((obj_path, argv));
            }
        }
        if jobs.is_empty() {
            return Err(BuildError::NoSources("no compilable sources".to_string()));
        }

        // Incremental: an object is reusable when the source has not changed and
        // the command that produced it is the same. The command is recorded next
        // to the object, so a settings change (a flag, a header path, the target
        // triple) rebuilds without needing to understand what changed.
        //
        // Every object still goes on the link line — only the stale ones are
        // compiled.
        let all_objects: Vec<PathBuf> = jobs.iter().map(|(path, _)| path.clone()).collect();
        let mut reused = 0usize;
        jobs.retain(|(obj_path, argv)| {
            if is_up_to_date(obj_path, argv) {
                reused += 1;
                false
            } else {
                true
            }
        });
        if reused > 0 {
            eprintln!("xcp: {reused} object(s) up to date");
        }

        let mut objects = Vec::with_capacity(jobs.len());
        let mut errors = Vec::new();

        std::thread::scope(|s| {
            let handles: Vec<_> = jobs
                .iter()
                .map(|(obj_path, argv)| {
                    s.spawn(|| {
                        let output = Command::new(&argv[0]).args(&argv[1..]).output();
                        match output {
                            Ok(o) if o.status.success() => {
                                record_command(obj_path, argv);
                                Ok(obj_path.clone())
                            }
                            Ok(o) => Err(String::from_utf8_lossy(&o.stderr).trim().to_string()),
                            Err(e) => Err(e.to_string()),
                        }
                    })
                })
                .collect();

            for h in handles {
                match h.join() {
                    Ok(Ok(obj)) => objects.push(obj),
                    Ok(Err(msg)) => errors.push(msg),
                    Err(_) => errors.push("compile thread panicked".to_string()),
                }
            }
        });

        if !errors.is_empty() {
            return Err(BuildError::Compile(errors));
        }
        // Objects in source order, whether they were compiled now or reused.
        Ok(all_objects)
    }
}

/// The file that records how an object was produced.
fn command_record(obj_path: &Path) -> PathBuf {
    obj_path.with_extension("cmd")
}

/// Whether `obj_path` can be reused: it exists, its recorded command matches,
/// and it is newer than every input the command names.
fn is_up_to_date(obj_path: &Path, argv: &[String]) -> bool {
    let record = command_record(obj_path);
    let Ok(previous) = std::fs::read_to_string(&record) else {
        return false;
    };
    if previous.trim() != argv.join(" ") {
        return false;
    }
    let Ok(object_time) = std::fs::metadata(obj_path).and_then(|m| m.modified()) else {
        return false;
    };
    // Inputs: every argument that names an existing file. Headers are not
    // tracked — a header change rebuilds only when the command changes, which is
    // the honest limit of this scheme.
    for argument in argv {
        let path = Path::new(argument);
        if !path.is_file() {
            continue;
        }
        if let Ok(input_time) = std::fs::metadata(path).and_then(|m| m.modified()) {
            if input_time > object_time {
                return false;
            }
        }
    }
    true
}

/// Record how an object was produced, for the next build.
fn record_command(obj_path: &Path, argv: &[String]) {
    let _ = std::fs::write(command_record(obj_path), argv.join(" "));
}

#[cfg(test)]
mod script_phase_tests {
    use super::*;
    use crate::pbxproj::ScriptPhase;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("xcp_scripts_{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn phase() -> ScriptPhase {
        ScriptPhase {
            name: "Generate".to_string(),
            script: "true".to_string(),
            before_sources: true,
            input_paths: Vec::new(),
            output_paths: Vec::new(),
            input_file_lists: Vec::new(),
            output_file_lists: Vec::new(),
        }
    }

    #[test]
    fn paths_are_expanded_and_file_lists_are_read() {
        let dir = temp_dir("paths");
        let products = dir.join(".build");
        std::fs::create_dir_all(&products).unwrap();
        // A file list names one input per line, with comments ignored.
        std::fs::write(
            dir.join("inputs.xcfilelist"),
            "# what this phase reads\n$(SRCROOT)/one.txt\n\n${PROJECT_DIR}/two.txt\n",
        )
        .unwrap();

        let mut phase = phase();
        phase.input_paths = vec!["$(SRCROOT)/literal.txt".to_string()];
        phase.input_file_lists = vec!["$(SRCROOT)/inputs.xcfilelist".to_string()];
        phase.output_paths = vec!["$(BUILT_PRODUCTS_DIR)/$(TARGET_NAME)/out.txt".to_string()];

        let (inputs, outputs) = script_paths(&phase, &dir, &products, "App", "Debug");
        assert_eq!(
            inputs,
            vec![
                dir.join("literal.txt"),
                dir.join("one.txt"),
                dir.join("two.txt")
            ]
        );
        assert_eq!(outputs, vec![products.join("App/out.txt")]);
    }

    #[test]
    fn a_phase_without_outputs_always_runs() {
        let dir = temp_dir("no_outputs");
        let input = dir.join("in.txt");
        std::fs::write(&input, b"x").unwrap();
        assert!(!script_is_up_to_date(&[input], &[]));
    }

    #[test]
    fn a_phase_whose_outputs_are_newer_is_skipped() {
        let dir = temp_dir("up_to_date");
        let input = dir.join("in.txt");
        let output = dir.join("out.txt");
        std::fs::write(&input, b"x").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&output, b"y").unwrap();
        assert!(script_is_up_to_date(
            std::slice::from_ref(&input),
            std::slice::from_ref(&output)
        ));

        // Touch the input: now the phase has work to do.
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&input, b"x2").unwrap();
        assert!(!script_is_up_to_date(&[input], &[output]));
    }

    #[test]
    fn a_missing_output_or_input_means_run() {
        let dir = temp_dir("missing");
        let input = dir.join("in.txt");
        std::fs::write(&input, b"x").unwrap();
        assert!(
            !script_is_up_to_date(std::slice::from_ref(&input), &[dir.join("absent.txt")]),
            "a missing output cannot be up to date"
        );
        let output = dir.join("out.txt");
        std::fs::write(&output, b"y").unwrap();
        assert!(
            !script_is_up_to_date(&[dir.join("absent-input.txt")], &[output]),
            "a missing input cannot be judged stale"
        );
    }
}
