//! The build executor: resolves a target, compiles its sources in parallel,
//! links them into an executable, and optionally runs it.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::command::{
    BuildTarget, CompileEntry, Driver, ExtraArguments, Linked, Program, Toolchain,
};
use crate::filetype::Lang;
use crate::framework::{self, HeaderSource, Interface};
use crate::pbxproj::{CopyFile, PbxProject, ProductPaths, ResolveError, SourceFile};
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
) -> std::io::Result<(Vec<PathBuf>, Vec<PathBuf>)> {
    let expand = |text: &str| -> PathBuf { project_dir.join(settings.expand(text)) };

    let collect = |paths: &[String], lists: &[String]| -> std::io::Result<Vec<PathBuf>> {
        let mut out: Vec<PathBuf> = paths.iter().map(|path| expand(path)).collect();
        for list in lists {
            let list_path = expand(list);
            let contents = std::fs::read_to_string(&list_path).map_err(|error| {
                std::io::Error::new(
                    error.kind(),
                    format!(
                        "unable to load contents of file list '{}': {error}",
                        list_path.display()
                    ),
                )
            })?;
            for line in contents.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                out.push(expand(line));
            }
        }
        Ok(out)
    };

    Ok((
        collect(&phase.input_paths, &phase.input_file_lists)?,
        collect(&phase.output_paths, &phase.output_file_lists)?,
    ))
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

/// What to take from an `.xcframework`: the platform, the architecture, and whether it is
/// for the simulator.
fn framework_slice(target: &BuildTarget) -> Option<(&str, &str, bool)> {
    let arch = match target.triple.split('-').next()? {
        "aarch64" => "arm64",
        arch => arch,
    };
    let platform = if target.triple.contains("-apple-macos") {
        "macos"
    } else {
        "ios"
    };
    Some((platform, arch, target.triple.contains("-simulator")))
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
    /// Parts of the project that cannot be built yet, and that the product needs.
    NotSupported(Vec<String>),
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
                    "\n\nset PARON_IGNORE_UNCOMPILED_SOURCES=1 to build without them"
                )
            }
            BuildError::NotSupported(parts) => {
                write!(
                    f,
                    "paron cannot build this project yet:\n  {}",
                    parts.join("\n  ")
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
    /// The bundle, when the target makes one: an app, a framework or a test bundle.
    pub app_bundle: Option<crate::package::AppBundle>,
    /// What another target links or copies.
    pub product: Product,
    /// The executable's stdout, if it was run (`--run`).
    pub run_stdout: Option<String>,
}

/// A library or a framework that the build made for another target.
#[derive(Debug, Clone)]
pub struct Product {
    pub path: PathBuf,
    /// Whether its code goes into what links it.
    pub is_static: bool,
    /// The headers in it.
    pub headers: Vec<HeaderSource>,
}

impl Product {
    /// The folder where a compiler finds this product by its name, for a framework.
    fn framework_folder(&self) -> Option<&Path> {
        let is_framework = self.path.extension().is_some_and(|it| it == "framework");
        self.path.parent().filter(|_| is_framework)
    }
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
    /// Whether the build is for an archive. Phases that are for install builds only run
    /// then.
    pub is_install: bool,
    /// The settings of the command line ([`Scope::overrides`]).
    pub overrides: BTreeMap<String, String>,
    /// What the build made already, by the name of the target.
    pub products: BTreeMap<String, Product>,
}

impl Executor {
    /// Build `target_name` **and everything it depends on**, dependencies first.
    ///
    /// A static library goes into the targets that link it, and a framework or a dynamic
    /// library is a product of its own. What else the project has and a build leaves out is
    /// reported first ([`crate::left_out`]).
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
        self.report_left_out(
            project,
            base_dir,
            build_dir,
            &order,
            config_name,
            build_target,
        )?;
        let mut executor = self.clone();
        let packages = project.objects_of_type("XCSwiftPackageProductDependency");
        for name in self.overrides.keys() {
            let is_for_swift = name.starts_with("SWIFT_") || name == "OTHER_SWIFT_FLAGS";
            if is_for_swift && !packages.is_empty() {
                eprintln!(
                    "paron: warning: the setting {name} of the command line is not applied to \
                     Swift packages"
                );
            }
        }
        // A local package is part of the project: its targets become modules to
        // import and libraries to link.
        let packages = crate::swiftpm::build_local_packages(
            project,
            base_dir,
            build_dir,
            build_target,
            &self.toolchain,
        )
        .map_err(BuildError::SwiftToolchain)?;
        executor
            .extra_include_dirs
            .extend(packages.module_dirs.iter().cloned());
        let packages: Vec<String> = packages
            .libraries
            .iter()
            .map(|library| library.display().to_string())
            .collect();

        for name in &order {
            if name == target_name {
                continue;
            }
            if project.is_library(name) && !project.is_static_library(name) {
                let mut library = executor.clone();
                library.extra_link_args.clear();
                let inside = executor.static_dependencies(project, name);
                if [name]
                    .into_iter()
                    .chain(&inside)
                    .any(|it| project.uses_packages(it))
                {
                    library.extra_link_args.extend(packages.iter().cloned());
                }
                let statics = executor.static_libraries(project, &inside);
                library.extra_link_args.extend(statics);
                let output = library.build(
                    project,
                    base_dir,
                    build_dir,
                    name,
                    config_name,
                    build_target,
                    false,
                )?;
                executor.products.insert(name.clone(), output.product);
            } else {
                let archive = executor.build_library(
                    project,
                    base_dir,
                    build_dir,
                    name,
                    config_name,
                    build_target,
                )?;
                if let Some(path) = archive {
                    let product = Product {
                        path,
                        is_static: true,
                        headers: Vec::new(),
                    };
                    executor.products.insert(name.clone(), product);
                }
            }
            // Where `import` finds the module of the target. The one of a framework is in
            // the framework.
            if !project.is_framework(name) {
                executor.extra_include_dirs.push(build_dir.join(name));
            }
        }

        let inside = executor.static_dependencies(project, target_name);
        let statics = executor.static_libraries(project, &inside);
        executor.extra_link_args.extend(packages);
        executor.extra_link_args.extend(statics);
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

    /// Stop when another target made a product with the same name. Xcode has one folder for
    /// all of them, and here a link could take one and a copy the other.
    fn check_product_name(&self, settings: &ResolvedSettings) -> Result<(), BuildError> {
        let name = settings.text(match framework::is_framework(settings) {
            true => "WRAPPER_NAME",
            false => "EXECUTABLE_NAME",
        });
        let mut products = self.products.iter();
        match products.find(|(_, it)| it.path.file_name().is_some_and(|it| it == name)) {
            Some((other, _)) => Err(BuildError::Link(format!(
                "the targets '{other}' and '{}' both make '{name}'",
                settings.target
            ))),
            None => Ok(()),
        }
    }

    /// The targets whose static code goes into `name`, also those that only one of them
    /// needs. A dynamic library has the code that it needs in itself.
    fn static_dependencies(&self, project: &PbxProject, name: &str) -> Vec<String> {
        let mut found = Vec::new();
        let mut waiting = project.built_dependencies(name);
        while let Some(name) = waiting.pop() {
            let is_static = self.products.get(&name).is_none_or(|it| it.is_static);
            if is_static && !found.contains(&name) {
                waiting.extend(project.built_dependencies(&name));
                found.push(name);
            }
        }
        found
    }

    /// The arguments that link the static libraries of `targets`. The phase of a target
    /// names its frameworks, and what they import names the others, as with Xcode.
    fn static_libraries(&self, project: &PbxProject, targets: &[String]) -> Vec<String> {
        let mut folders = Vec::new();
        let mut libraries = Vec::new();
        for name in targets.iter().filter(|it| project.is_static_library(it)) {
            let Some(Product { path, .. }) = self.products.get(name) else {
                continue;
            };
            folders.extend(path.parent().map(|it| format!("-L{}", it.display())));
            // `libName.a` is what the linker wants as `-lName`.
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            libraries.push(format!("-l{}", stem.strip_prefix("lib").unwrap_or(&stem)));
        }
        folders.into_iter().chain(libraries).collect()
    }

    /// The paths of the products that are made already.
    fn product_paths(&self) -> ProductPaths {
        let products = self.products.iter();
        products
            .map(|(name, product)| (name.clone(), product.path.clone()))
            .collect()
    }

    /// The folders with the frameworks that are made already.
    fn framework_folders(&self) -> impl Iterator<Item = &Path> {
        self.products.values().filter_map(Product::framework_folder)
    }

    fn scope(&self, base_dir: &Path, products_dir: &Path, target: &BuildTarget) -> Scope {
        Scope {
            is_install: self.is_install,
            overrides: self.overrides.clone(),
            ..Scope::new(base_dir, products_dir, target)
        }
    }

    /// Print a warning for each part of the targets in `order` that is left out, or stop
    /// when the product needs one.
    fn report_left_out(
        &self,
        project: &PbxProject,
        base_dir: &Path,
        build_dir: &Path,
        order: &[String],
        config_name: &str,
        build_target: &BuildTarget,
    ) -> Result<(), BuildError> {
        // The last one is what the build makes.
        let refusal = order.last();
        let refusal = refusal.and_then(|name| crate::left_out::refusal(project, name));
        let mut errors = Vec::from_iter(refusal);
        let slice = framework_slice(build_target);
        let mut resources = Vec::new();
        for name in order {
            let scope = self.scope(base_dir, &build_dir.join(name), build_target);
            let settings = project.resolve_settings_in(name, config_name, &scope)?;
            let left_out = crate::left_out::of_target(project, base_dir, &settings, slice);
            for warning in left_out.warnings {
                eprintln!("paron: warning: {warning}");
            }
            errors.extend(left_out.errors);
            // Only a bundle has resources. The app of a test bundle is not packaged.
            let is_product = order.last() == Some(name);
            if project.is_framework(name)
                || is_product
                    && (Self::is_application(project, name) || Self::is_test_bundle(project, name))
            {
                resources.extend(project.resources_to_build(base_dir, &settings));
            }
        }
        if !errors.is_empty() {
            return Err(BuildError::NotSupported(errors));
        }
        for warning in crate::package::experimental(&resources) {
            eprintln!("paron: warning: {warning}");
        }
        Ok(())
    }

    /// Build `name` as a static library and return its archive. Another target is only
    /// compiled, for its module, and gives nothing.
    pub fn build_library(
        &self,
        project: &crate::pbxproj::PbxProject,
        base_dir: &Path,
        build_dir: &Path,
        name: &str,
        config_name: &str,
        build_target: &BuildTarget,
    ) -> Result<Option<PathBuf>, BuildError> {
        let scope = self.scope(base_dir, &build_dir.join(name), build_target);
        let settings = project.resolve_settings_in(name, config_name, &scope)?;
        self.check_product_name(&settings)?;
        let target_dir = build_dir.join(name);
        std::fs::create_dir_all(&target_dir)?;
        self.run_script_phases(project, base_dir, &settings, name, true)?;
        let mut sources = project.sources_to_build(base_dir, &settings);
        sources.extend(crate::version_info::source(&settings)?);
        if sources.is_empty() {
            return Ok(None); // nothing to compile: a library of headers
        }
        let executor = self.for_swift(&sources, build_target)?;
        let objects = executor.compile(
            &sources,
            &settings,
            build_target,
            base_dir,
            build_dir,
            &Interface::default(),
        )?;

        if !project.is_static_library(name) {
            return Ok(None);
        }

        // Archive the objects where the dependent target can find them.
        let product = settings.text("PRODUCT_NAME");
        let archive = target_dir.join(format!("lib{product}.a"));
        crate::command::archive(&archive, &objects).map_err(BuildError::Link)?;
        let slice = framework_slice(build_target);
        let products = self.product_paths();
        let copies = project.resolve_copy_files_for(base_dir, &settings, slice, &products);
        crate::package::copy_files(&copies, &target_dir)
            .map_err(|e| BuildError::Package(e.to_string()))?;
        self.run_script_phases(project, base_dir, &settings, name, false)?;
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
        let scope = self.scope(base_dir, &build_dir.join(target_name), build_target);
        let settings = project.resolve_settings_in(target_name, config_name, &scope)?;
        self.check_product_name(&settings)?;

        let target_dir = build_dir.join(target_name);
        let mut sources = project.sources_to_build(base_dir, &settings);
        sources.extend(crate::version_info::source(&settings)?);
        if sources.is_empty() {
            return Err(BuildError::NoSources(target_name.to_string()));
        }
        std::fs::create_dir_all(&target_dir)?;

        // Script phases that come before the sources phase generate code; the
        // ones after it work on the bundle and run once it exists.
        self.run_script_phases(project, base_dir, &settings, target_name, true)?;

        // Swift for a device needs a toolchain that matches the SDK's Swift
        // version: the interfaces Apple ships cannot be read by an older or
        // unrelated compiler, and the failure is otherwise a wall of module
        // errors.
        let executor = self.for_swift(&sources, build_target)?;

        let package_error = |error: std::io::Error| BuildError::Package(error.to_string());
        let is_framework = framework::is_framework(&settings);
        let interface = if is_framework {
            let headers = project.headers(base_dir, &settings);
            let has_swift = sources.iter().any(|it| it.language() == Some(Lang::Swift));
            framework::prepare(&headers, &settings, has_swift).map_err(package_error)?
        } else {
            Interface::default()
        };
        let objects = executor.compile(
            &sources,
            &settings,
            build_target,
            base_dir,
            build_dir,
            &interface,
        )?;

        let exe_path = target_dir.join(settings.text("EXECUTABLE_NAME"));
        let is_static = is_framework && framework::is_static(&settings);
        let slice = framework_slice(build_target);
        let products = self.product_paths();
        if is_static {
            crate::command::archive(&exe_path, &objects).map_err(BuildError::Link)?;
        } else {
            // What the target's frameworks phase asks for, then the project's own
            // linker flags, then anything from the command line.
            let mut link_args =
                project.resolve_frameworks_for(base_dir, target_name, slice, &products);
            let folders = self.framework_folders();
            link_args.extend(folders.map(|it| format!("-F{}", it.display())));
            link_args.extend(self.extra_link_args.iter().cloned());
            let product = if Self::is_test_bundle(project, target_name) {
                Linked::TestBundle
            } else if project.is_library(target_name) {
                Linked::DynamicLibrary
            } else {
                Linked::Program
            };
            let driver = Driver::for_sources(&sources);
            let settings = &settings;
            executor.link(
                settings,
                build_target,
                &objects,
                &exe_path,
                driver,
                link_args,
                product,
            )?;
        }

        // An application product is more than its executable: assemble the
        // bundle a device expects.
        let copies = project.resolve_copy_files_for(base_dir, &settings, slice, &products);
        let is_signed = settings.text("CODE_SIGNING_ALLOWED") != "NO";
        // Xcode signs more than this for a Mac, where only a test here builds a framework.
        let signs_code = is_signed && crate::command::is_ios_triple(&build_target.triple);
        let is_bundle = is_framework
            || Self::is_application(project, target_name)
            || Self::is_test_bundle(project, target_name);
        let app_bundle = if is_bundle {
            let resources = project.resources_to_build(base_dir, &settings);
            // Resource kinds that need a compiler of their own are reported by
            // the packager, which is where they are copied.
            let minimum_os = crate::command::deployment_target(&settings, &build_target.triple);
            let spec = crate::package::BundleSpec {
                executable: &exe_path,
                resources: &resources,
                settings: &settings,
                destination: &target_dir,
                minimum_os: Some(&minimum_os),
                copy_files: &copies,
            };
            let bundle = crate::package::assemble(&spec).map_err(package_error)?;
            self.finish_copies(&copies, &bundle.path, &settings, build_target, signs_code)?;
            // Scripts that come after the sources phase work on the bundle, so
            // they run once it exists and before it is sealed.
            self.run_script_phases(project, base_dir, &settings, target_name, false)?;
            if is_framework {
                // The code of a static one is not loaded from here.
                if signs_code && !is_static {
                    self.sign_code(&bundle.path, &bundle.executable)?;
                }
            } else if is_signed {
                if is_ios_device(build_target) && self.sign_options.identity.is_none() {
                    eprintln!(
                        "paron: warning: no identity to sign '{target_name}' with: a device does \
                         not start the app. Give one with --identity"
                    );
                }
                crate::package::sign_bundle(&bundle, &self.sign_options)
                    .map_err(|e| BuildError::Package(format!("signing: {e}")))?;
            }
            Some(bundle)
        } else {
            crate::package::copy_files(&copies, &target_dir).map_err(package_error)?;
            self.finish_copies(&copies, &target_dir, &settings, build_target, signs_code)?;
            self.run_script_phases(project, base_dir, &settings, target_name, false)?;
            if signs_code && project.is_library(target_name) {
                self.sign_code(&exe_path, &exe_path)?;
            }
            None
        };

        let run_stdout = if run && !project.is_library(target_name) {
            // As Xcode does: a program without an app has no folder for its frameworks.
            let folders = self.products.values().filter_map(|it| it.path.parent());
            let output = Command::new(&exe_path)
                .current_dir(&target_dir)
                .envs(crate::test_runner::library_folders("", folders)?)
                .output()
                .map_err(|e| BuildError::Run(e.to_string()))?;
            Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
        } else {
            None
        };

        let path = app_bundle.as_ref().map(|bundle| &bundle.path);
        Ok(BuildOutput {
            product: Product {
                path: path.unwrap_or(&exe_path).clone(),
                is_static,
                headers: interface.headers,
            },
            exe_path,
            app_bundle,
            run_stdout,
        })
    }

    /// Link `objects` into `exe_path`.
    #[expect(
        clippy::too_many_arguments,
        reason = "a link needs the settings, the target and the objects"
    )]
    fn link(
        &self,
        settings: &ResolvedSettings,
        build_target: &BuildTarget,
        objects: &[PathBuf],
        exe_path: &Path,
        driver: Driver,
        mut link_args: Vec<String>,
        product: Linked,
    ) -> Result<(), BuildError> {
        // Linking for a device needs an LLVM Mach-O linker; without one the
        // compiler would fall back to the host `ld` and complain about Mach-O
        // flags, which says nothing about the real problem.
        if is_ios_device(build_target)
            && !cfg!(target_os = "macos")
            && crate::ios::find_macho_linker().is_none()
        {
            return Err(BuildError::Link(
                "no Mach-O linker (ld64.lld) found: install lld, put it on PATH, or \
                 set PARON_LD64_LLD to the directory that holds it"
                    .to_string(),
            ));
        }
        let folder = exe_path.parent().unwrap_or(exe_path);
        let runtime = crate::swift::runtime_library(&self.toolchain, build_target, folder)
            .map_err(BuildError::Link)?;
        link_args.extend(runtime.map(|library| library.display().to_string()));
        if driver.program == Program::Swiftc {
            crate::swift::check_compatibility(build_target).map_err(BuildError::Link)?;
        }
        let link_argv = crate::command::link_arguments_for(
            settings,
            build_target,
            &self.toolchain,
            objects,
            exe_path,
            driver,
            &link_args,
            product,
        );
        let status = Command::new(&link_argv[0])
            .args(&link_argv[1..])
            .status()
            .map_err(|e| BuildError::Link(e.to_string()))?;
        if status.success() {
            Ok(())
        } else {
            Err(BuildError::Link(format!("exit status {:?}", status.code())))
        }
    }

    /// Do for the frameworks and dynamic libraries in `root` what Xcode does as it copies
    /// them: take out code that is in the app already, and sign the rest.
    fn finish_copies(
        &self,
        copies: &[CopyFile],
        root: &Path,
        settings: &ResolvedSettings,
        build_target: &BuildTarget,
        signs_code: bool,
    ) -> Result<(), BuildError> {
        for copy in copies {
            let path = copy.target(root);
            let Some(code) = crate::package::code_in(&path)? else {
                continue;
            };
            let keeps_static = settings.text("REMOVE_STATIC_EXECUTABLES_FROM_EMBEDDED_BUNDLES");
            if keeps_static != "NO" && crate::sign::is_static_library(&code)? {
                self.link_empty(&path, &code, settings, build_target)?;
            }
            if !copy.is_signed || !signs_code {
                continue;
            }
            if crate::sign::can_sign(&code)? {
                self.sign_code(&path, &code)?;
            } else {
                eprintln!(
                    "paron: warning: {} was linked without room for a signature, and is not \
                     signed: a device does not start the app",
                    copy.source.display()
                );
            }
        }
        Ok(())
    }

    /// Put a library without code in the place of the static one in an embedded framework:
    /// the system wants a file there.
    fn link_empty(
        &self,
        bundle: &Path,
        code: &Path,
        settings: &ResolvedSettings,
        build_target: &BuildTarget,
    ) -> Result<(), BuildError> {
        let name = |path: &Path| {
            let name = path.file_name().unwrap_or_default();
            name.to_string_lossy().into_owned()
        };
        let mut empty = ResolvedSettings::default();
        let install_name = format!("@rpath/{}/{}", name(bundle), name(code));
        let deployment = settings.text("IPHONEOS_DEPLOYMENT_TARGET").to_string();
        for (key, value) in [
            ("LD_DYLIB_INSTALL_NAME", install_name),
            ("DYLIB_INSTALL_NAME_BASE", "@rpath".to_string()),
            ("IPHONEOS_DEPLOYMENT_TARGET", deployment),
        ] {
            empty.settings.insert(key.to_string(), value);
        }
        std::fs::remove_file(code)?;
        let source = ["-x", "c", "/dev/null"].map(String::from).to_vec();
        let argv = crate::command::link_arguments_for(
            &empty,
            build_target,
            &self.toolchain,
            &[],
            code,
            Driver::for_sources(&[]),
            &source,
            Linked::DynamicLibrary,
        );
        let output = Command::new(&argv[0])
            .args(&argv[1..])
            .output()
            .map_err(|e| BuildError::Link(e.to_string()))?;
        if output.status.success() {
            return Ok(());
        }
        let messages = String::from_utf8_lossy(&output.stderr);
        Err(BuildError::Link(messages.trim().to_string()))
    }

    fn sign_code(&self, product: &Path, code: &Path) -> Result<(), BuildError> {
        crate::package::sign_code(product, code, &self.sign_options)
            .map_err(|error| BuildError::Package(format!("signing {}: {error}", product.display())))
    }

    /// Whether `target_name` produces a test bundle.
    fn is_test_bundle(project: &crate::pbxproj::PbxProject, target_name: &str) -> bool {
        project.has_product_type(target_name, ".bundle.unit-test")
    }

    /// Whether `target_name` produces an application (a bundle) rather than a
    /// plain executable.
    fn is_application(project: &crate::pbxproj::PbxProject, target_name: &str) -> bool {
        project.has_product_type(target_name, ".application")
    }

    /// Run a target's shell script phases. A script has every build setting in its
    /// environment, as in Xcode.
    ///
    /// A project's scripts are part of its build, so they run by default — the
    /// same trust model as Xcode. `PARON_SKIP_SCRIPTS=1` skips them, which is what
    /// a sandboxed or auditing build wants.
    fn run_script_phases(
        &self,
        project: &crate::pbxproj::PbxProject,
        base_dir: &Path,
        settings: &ResolvedSettings,
        target_name: &str,
        before_sources: bool,
    ) -> Result<(), BuildError> {
        if std::env::var_os("PARON_SKIP_SCRIPTS").is_some() {
            return Ok(());
        }
        let phases = project.script_phase_details(target_name);
        for (index, phase) in phases.into_iter().enumerate() {
            let is_skipped = phase.is_for_install && !settings.is_yes("DEPLOYMENT_POSTPROCESSING");
            if phase.before_sources != before_sources || is_skipped {
                continue;
            }
            let name = phase.name.clone();
            // A phase that declares its inputs and outputs is only run when
            // something it reads has changed — the same rule Xcode applies.
            let (inputs, outputs) = script_paths(&phase, base_dir, settings)
                .map_err(|e| BuildError::Script(format!("'{name}': {e}")))?;
            let products = Path::new(settings.text("BUILT_PRODUCTS_DIR"));
            // Its files also depend on the settings: a debug and a release build use one folder.
            let mut hasher = DefaultHasher::new();
            phase.script.hash(&mut hasher);
            settings.settings.hash(&mut hasher);
            let used = format!("{:016x}", hasher.finish());
            let last = products.join(format!("script-phase-{index}.settings"));
            let is_same = std::fs::read_to_string(&last).is_ok_and(|it| it == used);
            if is_same && script_is_up_to_date(&inputs, &outputs) {
                eprintln!("paron: skipping script phase '{name}' (up to date)");
                continue;
            }
            // A script that fails can have changed its files, so then nothing is up to date.
            let _ = std::fs::remove_file(&last);
            eprintln!("paron: running script phase '{name}'");
            // In a file, as in Xcode: `-c` is not for a script in every shell.
            let file = products.join("script-phase");
            std::fs::write(&file, &phase.script)?;
            let mut shell = phase.shell.split_whitespace();
            let status = Command::new(shell.next().unwrap_or("/bin/sh"))
                .args(shell)
                .arg(&file)
                .current_dir(base_dir)
                .envs(&settings.settings)
                .status()
                .map_err(|e| BuildError::Script(format!("'{name}': {}: {e}", phase.shell)))?;
            if !status.success() {
                return Err(BuildError::Script(format!(
                    "'{name}' exited with {:?}",
                    status.code()
                )));
            }
            std::fs::write(&last, used)?;
        }
        Ok(())
    }

    /// This executor with a Swift compiler that can build `sources` for `target`.
    fn for_swift(&self, sources: &[SourceFile], target: &BuildTarget) -> Result<Self, BuildError> {
        let mut executor = self.clone();
        if sources.iter().any(|s| s.language() == Some(Lang::Swift)) {
            Self::check_swift_toolchain(target, &self.toolchain)?;
            executor.toolchain =
                crate::swift::adapt(&self.toolchain, target).map_err(BuildError::SwiftToolchain)?;
        }
        Ok(executor)
    }

    /// Refuse to start a Swift-for-iOS build with a toolchain that cannot read
    /// the SDK's Swift modules: the alternative is a wall of module errors.
    pub(crate) fn check_swift_toolchain(
        target: &BuildTarget,
        toolchain: &Toolchain,
    ) -> Result<(), BuildError> {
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

    /// The arguments that make the products of the build before this target visible to its
    /// compilers. `own` is what its framework has, if it is one.
    fn extra_arguments(
        &self,
        target_dir: &Path,
        own: &Interface,
    ) -> Result<ExtraArguments, BuildError> {
        let mut both = Vec::new();
        for folder in &self.extra_include_dirs {
            both.push(format!("-I{}", folder.display()));
        }
        for folder in self.framework_folders() {
            both.push(format!("-F{}", folder.display()));
        }
        let mut headers = own.headers.clone();
        let products = self.products.values();
        headers.extend(products.flat_map(|product| product.headers.iter().cloned()));
        let mut extra = ExtraArguments {
            swift: both.clone(),
            clang: both,
        };
        if !headers.is_empty() {
            let overlay = target_dir.join("all-product-headers.yaml");
            framework::write_header_overlay(&overlay, &headers)?;
            for argument in ["-ivfsoverlay", &overlay.to_string_lossy()] {
                extra.clang.push(argument.to_string());
                extra.swift.extend(["-Xcc", argument].map(String::from));
            }
        }
        extra.swift.extend(own.arguments.swift.iter().cloned());
        extra.clang.extend(own.arguments.clang.iter().cloned());
        Ok(extra)
    }

    /// Write the target's compile database and run it, in parallel. Returns the
    /// object paths in source order. `interface` is for a framework.
    fn compile(
        &self,
        sources: &[SourceFile],
        settings: &ResolvedSettings,
        target: &BuildTarget,
        base_dir: &Path,
        build_dir: &Path,
        interface: &Interface,
    ) -> Result<Vec<PathBuf>, BuildError> {
        let target_name = settings.target.as_str();
        // As Xcode does. The file with the version can be in a folder of the project too.
        let mut seen = BTreeSet::new();
        let mut sources = sources.to_vec();
        sources.retain(|source| {
            let is_new = seen.insert(source.path.clone());
            if !is_new {
                let path = source.path.display();
                eprintln!(
                    "paron: warning: skipping the duplicate source {path} of '{target_name}'"
                );
            }
            is_new
        });
        let sources = sources.as_slice();
        for warning in crate::command::sources_without_a_rule(sources, target_name) {
            eprintln!("paron: warning: {warning}");
        }
        if crate::command::uses_app_intents(sources.iter().map(|it| it.path.as_path())) {
            eprintln!(
                "paron: warning: '{target_name}' has no description of its App Intents: the \
                 system does not find them"
            );
        }
        for (name, value) in crate::flags::not_applied(settings) {
            eprintln!(
                "paron: warning: the build setting {name} = {value} of target '{target_name}' \
                 is not applied"
            );
        }
        // A source nothing here can compile is a broken app rather than a
        // smaller build, so it stops the build unless it is explicitly ignored.
        if std::env::var_os("PARON_IGNORE_UNCOMPILED_SOURCES").is_none() {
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
            &self.extra_arguments(&build_dir.join(target_name), interface)?,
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
        let has_swift_module = !swift.is_empty() && framework::is_framework(settings);
        let mut reused = 0;
        for (mut jobs, makes_module) in [(swift, has_swift_module), (others, false)] {
            jobs.retain(|(entry, outputs)| {
                let is_done = outputs
                    .iter()
                    .all(|output| is_up_to_date(output, &entry.arguments, base_dir));
                reused += if is_done { outputs.len() } else { 0 };
                !is_done
            });
            Self::run_compilers(&jobs)?;
            if makes_module {
                framework::install_swift_module(settings, &target.triple)?;
            }
        }
        if reused > 0 {
            eprintln!("paron: {reused} object(s) up to date");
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
    let dependencies = crate::command::dependency_file(obj_path, argv);
    let dependencies = std::fs::read_to_string(dependencies).unwrap_or_default();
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
        let dir = std::env::temp_dir().join(format!("paron_scripts_{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn phase() -> ScriptPhase {
        ScriptPhase {
            name: "Generate".to_string(),
            shell: "/bin/sh".to_string(),
            is_for_install: false,
            script: "true".to_string(),
            before_sources: true,
            input_paths: Vec::new(),
            output_paths: Vec::new(),
            input_file_lists: Vec::new(),
            output_file_lists: Vec::new(),
        }
    }

    #[test]
    fn a_file_list_that_is_not_there_stops_the_build() {
        let mut phase = phase();
        phase.input_file_lists = vec!["no.xcfilelist".to_string()];
        let error = script_paths(&phase, Path::new("/p"), &ResolvedSettings::default())
            .expect_err("the list is missing");
        assert!(error.to_string().contains("'/p/no.xcfilelist'"), "{error}");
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
        let (inputs, outputs) = script_paths(&phase, &dir, &settings).expect("reads the lists");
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
