//! The build executor: resolves a target, compiles its sources in parallel,
//! links them into an executable, and optionally runs it.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::command::{BuildTarget, CompileEntry, Driver, Toolchain};
use crate::filetype::Lang;
use crate::pbxproj::{PbxProject, ResolveError, SourceFile};
use crate::settings::{ResolvedSettings, Scope};

/// The files a script phase reads and writes, from its paths and its
/// `.xcfilelist` files.
///
/// Paths are relative to the project unless they say otherwise, and build
/// settings in them are expanded the way a script's environment would be.
pub fn script_paths(
    phase: &crate::pbxproj::ScriptPhase,
    project_dir: &Path,
    settings: &ResolvedSettings,
) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let expand = |text: &str| -> PathBuf { project_dir.join(settings.expand(text)) };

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

/// Errors that can occur during a build.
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
        let order = project.build_order(target_name);
        let mut libraries: Vec<PathBuf> = Vec::new();
        let mut library_dirs: Vec<PathBuf> = Vec::new();

        for name in &order {
            if name == target_name {
                continue;
            }
            let archive = executor.build_library(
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
            // Where `import` finds the module of the target.
            executor.extra_include_dirs.push(build_dir.join(name));
        }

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
        let scope = Scope::new(base_dir, &build_dir.join(name), build_target);
        let settings = project.resolve_settings_in(name, config_name, &scope)?;
        let sources = project.sources_to_build(base_dir, &settings);
        if sources.is_empty() {
            return Ok(None); // nothing to compile: an aggregate or resource target
        }
        let target_dir = build_dir.join(name);
        std::fs::create_dir_all(&target_dir)?;
        Self::check_swift_toolchain(&sources, build_target, &self.toolchain)?;
        let objects = self.compile(&sources, &settings, build_target, base_dir, build_dir, name)?;

        if !project.is_static_library(name) {
            return Ok(None);
        }

        // Archive the objects where the dependent target can find them.
        let product = settings.text("PRODUCT_NAME");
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
        let scope = Scope::new(base_dir, &build_dir.join(target_name), build_target);
        let settings = project.resolve_settings_in(target_name, config_name, &scope)?;

        let sources = project.sources_to_build(base_dir, &settings);
        if sources.is_empty() {
            return Err(BuildError::NoSources(target_name.to_string()));
        }

        let target_dir = build_dir.join(target_name);
        std::fs::create_dir_all(&target_dir)?;

        // Script phases that come before the sources phase generate code; the
        // ones after it work on the bundle and run once it exists.
        self.run_script_phases(project, base_dir, &settings, target_name, true)?;

        // Swift for a device needs a toolchain that matches the SDK's Swift
        // version: the interfaces Apple ships cannot be read by an older or
        // unrelated compiler, and the failure is otherwise a wall of module
        // errors.
        Self::check_swift_toolchain(&sources, build_target, &self.toolchain)?;

        let objects = self.compile(
            &sources,
            &settings,
            build_target,
            base_dir,
            build_dir,
            target_name,
        )?;

        let exe_name = settings.text("PRODUCT_NAME");
        let exe_path = target_dir.join(exe_name);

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
            Driver::for_sources(&sources),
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
            let info_plist = settings
                .non_empty("INFOPLIST_FILE")
                .map(|path| base_dir.join(path));
            let mut resources = project.resolve_resources(base_dir, target_name);
            resources.retain(|resource| !settings.leaves_out(&resource.source));
            // Resource kinds that need a compiler of their own are reported by
            // the packager, which is where they are copied.
            // The platform and deployment target, which the bundle's Info.plist
            // has to record for the system to launch it.
            let platform = if build_target.triple.contains("-simulator") {
                "iPhoneSimulator"
            } else {
                "iPhoneOS"
            };
            let minimum_os = crate::command::deployment_target(&settings, &build_target.triple);
            let families: Vec<u32> = match settings.non_empty("TARGETED_DEVICE_FAMILY") {
                Some(text) => text
                    .split(',')
                    .filter_map(|part| part.trim().parse().ok())
                    .collect(),
                None => vec![1],
            };

            let spec = crate::package::BundleSpec {
                name: exe_name,
                executable: &exe_path,
                info_plist: info_plist.as_deref(),
                resources: &resources,
                settings: &settings,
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
            self.run_script_phases(project, base_dir, &settings, target_name, false)?;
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

    /// Run a target's shell script phases. A script has every build setting in its
    /// environment, as in Xcode.
    ///
    /// A project's scripts are part of its build, so they run by default — the
    /// same trust model as Xcode. `XCP_SKIP_SCRIPTS=1` skips them, which is what
    /// a sandboxed or auditing build wants.
    fn run_script_phases(
        &self,
        project: &crate::pbxproj::PbxProject,
        base_dir: &Path,
        settings: &ResolvedSettings,
        target_name: &str,
        before_sources: bool,
    ) -> Result<(), BuildError> {
        if std::env::var_os("XCP_SKIP_SCRIPTS").is_some() {
            return Ok(());
        }
        for phase in project.script_phase_details(target_name) {
            if phase.before_sources != before_sources {
                continue;
            }
            let name = phase.name.clone();
            let script = phase.script.clone();
            // A phase that declares its inputs and outputs is only run when
            // something it reads has changed — the same rule Xcode applies.
            let (inputs, outputs) = script_paths(&phase, base_dir, settings);
            if script_is_up_to_date(&inputs, &outputs) {
                eprintln!("xcp: skipping script phase '{name}' (up to date)");
                continue;
            }
            eprintln!("xcp: running script phase '{name}'");
            let status = Command::new("/bin/sh")
                .arg("-c")
                .arg(&script)
                .current_dir(base_dir)
                .envs(&settings.settings)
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
        sources: &[SourceFile],
        target: &BuildTarget,
        toolchain: &Toolchain,
    ) -> Result<(), BuildError> {
        if !sources.iter().any(|s| s.language() == Some(Lang::Swift)) {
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
                "the SDK at {} has no Swift modules (usr/lib/swift); use a complete SDK \
             from an Xcode installation",
                sdk.root.display()
            )));
        };
        let swiftc = std::path::Path::new(&toolchain.swiftc[0]);
        if let Some(false) = swift.version_matches(swiftc) {
            let expected = swift.expected_version.as_deref().unwrap_or("(unknown)");
            // Only the version has to match; the build tag is printed because it
            // names the toolchain Apple used.
            let identity = match &swift.expected_tag {
                Some(tag) => format!("built by {tag}"),
                None => "of a matching version".to_string(),
            };
            return Err(BuildError::SwiftToolchain(format!(
                "{} cannot read the SDK's Swift {} modules ({}); install a Swift \
             toolchain of that version and put its swiftc on PATH",
                toolchain.swiftc[0], expected, identity
            )));
        }
        Ok(())
    }

    /// Write the target's compile database and run it, in parallel. Returns the
    /// object paths in source order.
    fn compile(
        &self,
        sources: &[SourceFile],
        settings: &ResolvedSettings,
        target: &BuildTarget,
        base_dir: &Path,
        build_dir: &Path,
        target_name: &str,
    ) -> Result<Vec<PathBuf>, BuildError> {
        for warning in crate::command::sources_without_a_rule(sources, target_name) {
            eprintln!("xcp: warning: {warning}");
        }
        for (name, value) in crate::flags::not_applied(settings) {
            eprintln!(
                "xcp: warning: the build setting {name} = {value} of target '{target_name}' \
                 is not applied"
            );
        }
        // A source nothing here can compile is a broken app rather than a
        // smaller build, so it stops the build unless it is explicitly ignored.
        if std::env::var_os("XCP_IGNORE_UNCOMPILED_SOURCES").is_none() {
            let offenders = crate::command::uncompiled_sources(sources);
            if !offenders.is_empty() {
                return Err(BuildError::UncompiledSources(offenders));
            }
        }

        let database = crate::command::build_compile_db(
            sources,
            base_dir,
            build_dir,
            target_name,
            settings,
            target,
            &self.toolchain,
            &self.extra_include_dirs,
        )?;
        if database.is_empty() {
            return Err(BuildError::NoSources("no compilable sources".to_string()));
        }
        let json = serde_json::to_string_pretty(&database).map_err(std::io::Error::from)?;
        std::fs::write(
            build_dir.join(target_name).join("compile_commands.json"),
            json,
        )?;

        // Incremental: an object is reusable when the source has not changed and
        // the command that produced it is the same. The command is recorded next
        // to the object, so a settings change (a flag, a header path, the target
        // triple) rebuilds without needing to understand what changed.
        //
        // Every object still goes on the link line — only the stale ones are
        // compiled.
        let all_objects: Vec<PathBuf> = database
            .iter()
            .map(|entry| PathBuf::from(&entry.output))
            .collect();
        // The Swift files of a target share one command.
        let mut jobs: Vec<(&CompileEntry, Vec<&Path>)> = Vec::new();
        for entry in &database {
            let output = Path::new(&entry.output);
            match jobs
                .iter_mut()
                .find(|(it, _)| it.arguments == entry.arguments)
            {
                Some((_, outputs)) => outputs.push(output),
                None => jobs.push((entry, vec![output])),
            }
        }
        // It also writes the header that the Objective-C files import, so it is first.
        let is_swift = |entry: &CompileEntry| entry.file.ends_with(".swift");
        let (swift, others): (Vec<_>, Vec<_>) =
            jobs.into_iter().partition(|(entry, _)| is_swift(entry));
        let mut reused = 0;
        for mut jobs in [swift, others] {
            jobs.retain(|(entry, outputs)| {
                let is_done = outputs
                    .iter()
                    .all(|output| is_up_to_date(output, &entry.arguments, base_dir));
                reused += if is_done { outputs.len() } else { 0 };
                !is_done
            });
            Self::run_compilers(&jobs)?;
        }
        if reused > 0 {
            eprintln!("xcp: {reused} object(s) up to date");
        }
        // Objects in source order, whether they were compiled now or reused.
        Ok(all_objects)
    }

    /// Run compilers, as many at a time as there are processors.
    fn run_compilers(jobs: &[(&CompileEntry, Vec<&Path>)]) -> Result<(), BuildError> {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let errors = std::sync::Mutex::new(Vec::new());
        let work = || {
            while let Some((entry, outputs)) =
                jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
            {
                let argv = &entry.arguments;
                let output = Command::new(&argv[0])
                    .args(&argv[1..])
                    .current_dir(&entry.directory)
                    .output();
                let error = match output {
                    Ok(output) => {
                        let messages = String::from_utf8_lossy(&output.stderr);
                        if output.status.success() {
                            for output in outputs {
                                record_command(output, argv);
                            }
                            // The warnings of the compiler.
                            eprint!("{messages}");
                            continue;
                        }
                        messages.trim().to_string()
                    }
                    Err(error) => format!("{}: {error}", argv[0]),
                };
                if let Ok(mut errors) = errors.lock() {
                    errors.push(error);
                }
            }
        };
        let processors = std::thread::available_parallelism().map_or(1, usize::from);
        std::thread::scope(|scope| {
            for _ in 0..processors.min(jobs.len()) {
                scope.spawn(work);
            }
        });
        let errors = errors.into_inner().unwrap_or_default();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(BuildError::Compile(errors))
        }
    }
}

/// The file that records how an object was produced.
fn command_record(obj_path: &Path) -> PathBuf {
    obj_path.with_extension("cmd")
}

/// Whether `obj_path` can be reused: it exists, its recorded command matches, and
/// that command ran after the last change of every file it read. `folder` is where the
/// command runs.
fn is_up_to_date(obj_path: &Path, argv: &[String], folder: &Path) -> bool {
    let record = command_record(obj_path);
    let Ok(previous) = std::fs::read_to_string(&record) else {
        return false;
    };
    if previous.trim() != argv.join(" ") || !obj_path.is_file() {
        return false;
    }
    let changed = |path: &Path| std::fs::metadata(path).and_then(|it| it.modified()).ok();
    // The time of the record and not of the object: `swiftc` keeps the object of a file
    // that did not change.
    let Some(built) = changed(&record) else {
        return false;
    };
    // The files that the command names, and those that the compiler found from there.
    // One of these that is gone needs a new build; an argument can be any text.
    let is_older = |path: &Path| changed(path).is_none_or(|time| time <= built);
    let dependencies = std::fs::read_to_string(obj_path.with_extension("d")).unwrap_or_default();
    let mut inputs = argv.iter().map(|it| folder.join(it));
    inputs.all(|path| !path.is_file() || is_older(&path))
        && dependencies_of(&dependencies)
            .iter()
            .map(|it| folder.join(it))
            .all(|path| path.exists() && is_older(&path))
}

/// The files that a compiler lists as `object: file file`, where a backslash is before
/// a space in a name and before the end of a line that goes on.
fn dependencies_of(text: &str) -> Vec<String> {
    let mut all = Vec::new();
    for rule in text.replace("\\\n", " ").lines() {
        let Some((_, files)) = rule.split_once(" : ").or_else(|| rule.split_once(": ")) else {
            continue;
        };
        let files = files.replace("\\ ", "\0");
        let files = files.split_whitespace();
        all.extend(files.map(|file| file.replace('\0', " ").replace("$$", "$")));
    }
    all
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
    fn the_files_that_a_compiler_read_are_listed() {
        // As clang writes them, and as swiftc does.
        let clang = "/b/a.o: /p/a.c \\\n  /p/with\\ space.h /p/$$.h\n";
        assert_eq!(
            dependencies_of(clang),
            ["/p/a.c", "/p/with space.h", "/p/$.h"]
        );
        let swiftc = "/b/A.o : /p/A.swift /p/B.swift\n/b/A.d : /p/C.h\n";
        assert_eq!(
            dependencies_of(swiftc),
            ["/p/A.swift", "/p/B.swift", "/p/C.h"]
        );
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

        let settings = ResolvedSettings {
            settings: [
                ("SRCROOT", dir.to_string_lossy()),
                ("PROJECT_DIR", dir.to_string_lossy()),
                ("BUILT_PRODUCTS_DIR", products.to_string_lossy()),
                ("TARGET_NAME", "App".into()),
            ]
            .map(|(name, value)| (name.to_string(), value.into_owned()))
            .into(),
            ..ResolvedSettings::default()
        };
        let (inputs, outputs) = script_paths(&phase, &dir, &settings);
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
