//! `Package.swift`: enough of a manifest to build a local package.
//!
//! A manifest is Swift source, and running it is not something a build tool
//! without a Swift host can do. What manifests actually look like, though, is a
//! list of declarations with string literals in them, and that is what this reads:
//! the package's name, its targets with their paths and dependencies, and its
//! products. A manifest using something outside that shape is refused by name
//! rather than guessed at.
//!
//! A package may live in the project (a *local* package) or be named by URL (a
//! *remote* one, cloned with `git` at the version the project asks for). Either
//! way it has Swift sources and no package-level dependencies.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::command::{BuildTarget, Toolchain};

/// What a target is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetKind {
    Regular,
    Executable,
    Test,
    Binary,
}

/// One target in a manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub name: String,
    pub kind: TargetKind,
    /// Where its sources are, relative to the package.
    pub path: String,
    /// The targets it depends on, by name.
    pub dependencies: Vec<String>,
    /// Resources it declares; a build cannot compile those yet.
    pub has_resources: bool,
    /// The files and folders to leave out, relative to `path`.
    pub exclude: Vec<String>,
    /// The only files and folders to compile, or none when it is all of them.
    pub sources: Vec<String>,
    /// Arguments of the declaration that a build does not apply.
    pub not_applied: Vec<&'static str>,
}

/// One product in a manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Product {
    pub name: String,
    /// The targets the product is built from.
    pub targets: Vec<String>,
}

/// A parsed manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub targets: Vec<Target>,
    pub products: Vec<Product>,
    /// Where the manifest lives.
    pub root: PathBuf,
}

impl Package {
    /// Read the manifest in `root`.
    pub fn load(root: &Path) -> Result<Package, String> {
        let manifest = root.join("Package.swift");
        let in_manifest = |error: String| format!("{}: {error}", manifest.display());
        let text =
            std::fs::read_to_string(&manifest).map_err(|error| in_manifest(error.to_string()))?;
        let mut package = parse(&text).map_err(in_manifest)?;
        package.root = root.to_path_buf();
        Ok(package)
    }

    /// A target by name.
    pub fn target(&self, name: &str) -> Option<&Target> {
        self.targets.iter().find(|target| target.name == name)
    }

    /// The targets a product is built from.
    pub fn product_targets(&self, product: &str) -> Option<&[String]> {
        self.products
            .iter()
            .find(|entry| entry.name == product)
            .map(|entry| entry.targets.as_slice())
    }
}

/// Parse a manifest's text.
pub fn parse(text: &str) -> Result<Package, String> {
    if text.contains(".package(") {
        return Err(
            "the manifest depends on other packages, which this cannot resolve".to_string(),
        );
    }
    let name = package_name(text).ok_or("the manifest names no package")?;

    let mut targets = Vec::new();
    for (kind, marker) in [
        (TargetKind::Test, ".testTarget("),
        (TargetKind::Executable, ".executableTarget("),
        (TargetKind::Binary, ".binaryTarget("),
        (TargetKind::Regular, ".target("),
    ] {
        for declaration in declarations(text, marker) {
            let Some(target_name) = literal(&declaration, "name") else {
                continue;
            };
            if targets
                .iter()
                .any(|target: &Target| target.name == target_name)
            {
                continue;
            }
            targets.push(Target {
                path: literal(&declaration, "path")
                    .unwrap_or_else(|| default_path(kind, &target_name)),
                name: target_name,
                kind,
                dependencies: dependencies(&declaration),
                has_resources: declaration.contains("resources:"),
                exclude: list(&declaration, "exclude"),
                sources: list(&declaration, "sources"),
                not_applied: ["swiftSettings", "linkerSettings", "plugins"]
                    .into_iter()
                    .filter(|key| declaration.contains(&format!("{key}:")))
                    .collect(),
            });
        }
    }
    if targets.is_empty() {
        return Err("the manifest declares no targets".to_string());
    }

    let mut products = Vec::new();
    for declaration in declarations(text, ".library(") {
        let Some(product_name) = literal(&declaration, "name") else {
            continue;
        };
        products.push(Product {
            name: product_name,
            targets: list(&declaration, "targets"),
        });
    }

    Ok(Package {
        name,
        targets,
        products,
        root: PathBuf::new(),
    })
}

/// The package's name: the first `name:` inside `Package(`.
fn package_name(text: &str) -> Option<String> {
    let start = text.find("Package(")?;
    let end = matching_paren(text, start)?;
    literal(&text[start..end], "name")
}

/// Where a target's sources live when the manifest does not say.
fn default_path(kind: TargetKind, name: &str) -> String {
    match kind {
        TargetKind::Test => format!("Tests/{name}"),
        TargetKind::Executable => format!("Sources/{name}"),
        _ => format!("Sources/{name}"),
    }
}

/// Every occurrence of `marker` with its arguments.
fn declarations(text: &str, marker: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(offset) = text[from..].find(marker) {
        let start = from + offset;
        let Some(end) = matching_paren(text, start + marker.len() - 1) else {
            break;
        };
        out.push(text[start..end].to_string());
        from = end;
    }
    out
}

/// The index just past the `)` matching the `(` at `open`.
fn matching_paren(text: &str, open: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut index = open;
    let mut in_string = false;
    let mut escaped = false;
    while index < bytes.len() {
        let byte = bytes[index];
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
        } else {
            match byte {
                b'"' => in_string = true,
                b'(' => depth += 1,
                b')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(index + 1);
                    }
                }
                _ => {}
            }
        }
        index += 1;
    }
    None
}

/// The string literal after `key:` in a declaration.
fn literal(declaration: &str, key: &str) -> Option<String> {
    let needle = format!("{key}:");
    let mut from = 0;
    while let Some(offset) = declaration[from..].find(&needle) {
        let start = from + offset + needle.len();
        let rest = declaration[start..].trim_start();
        // `name:` must be a key, not the tail of a longer identifier.
        let preceding = declaration[..from + offset].chars().last();
        if let Some(character) = preceding {
            if character.is_alphanumeric() || character == '_' {
                from = start;
                continue;
            }
        }
        let first = rest.chars().next()?;
        if first != '"' {
            from = start;
            continue;
        }
        let mut value = String::new();
        let mut characters = rest[1..].chars();
        while let Some(character) = characters.next() {
            match character {
                '\\' => {
                    if let Some(escaped) = characters.next() {
                        value.push(escaped);
                    }
                }
                '"' => return Some(value),
                other => value.push(other),
            }
        }
        return None;
    }
    None
}

/// The string literals in the array after `key:`.
fn list(declaration: &str, key: &str) -> Vec<String> {
    let needle = format!("{key}: [");
    let Some(start) = declaration.find(&needle) else {
        return Vec::new();
    };
    let body_start = start + needle.len();
    let mut depth = 1usize;
    let mut end = body_start;
    for (offset, character) in declaration[body_start..].char_indices() {
        match character {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    end = body_start + offset;
                    break;
                }
            }
            _ => {}
        }
    }
    let body = &declaration[body_start..end];
    let mut out = Vec::new();
    let mut characters = body.chars().peekable();
    while let Some(character) = characters.next() {
        if character != '"' {
            continue;
        }
        let mut value = String::new();
        while let Some(next) = characters.next() {
            match next {
                '\\' => {
                    if let Some(escaped) = characters.next() {
                        value.push(escaped);
                    }
                }
                '"' => break,
                other => value.push(other),
            }
        }
        out.push(value);
    }
    out
}

/// The target names a declaration depends on, including `.byName` strings.
fn dependencies(declaration: &str) -> Vec<String> {
    match list(declaration, "dependencies") {
        names if !names.is_empty() => names,
        _ => Vec::new(),
    }
}

/// What building a package produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Artifacts {
    /// Where the modules are, for `-I`.
    pub module_dir: PathBuf,
    /// The libraries to link, in dependency order.
    pub libraries: Vec<PathBuf>,
}

/// One swiftc invocation's shape, so the command can be inspected in a test.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildCommand {
    pub program: &'static str,
    pub arguments: Vec<String>,
}

/// Where [`target_command`] writes the code of the target `name`.
fn object_path(out_dir: &Path, name: &str) -> PathBuf {
    out_dir.join(format!("{name}.o"))
}

/// The command that builds one target into an object file and a module.
///
/// A package target is consumed in two ways: its module is what `import` finds,
/// and its code is what the link step needs. One invocation produces both. The
/// compiler does not make the static library itself, because for iOS it calls
/// `libtool` for that, which Linux does not have.
pub fn target_command(
    target: &Target,
    package_root: &Path,
    out_dir: &Path,
    triple: &str,
    sdk: Option<&Path>,
) -> Result<BuildCommand, String> {
    let directory = package_root.join(&target.path);
    let sources = sources_of(target, &directory)?;
    if sources.is_empty() {
        return Err(format!(
            "the '{}' target has no sources in {}",
            target.name,
            directory.display()
        ));
    }
    let mut arguments = vec!["-target".to_string(), triple.to_string()];
    if let Some(sdk) = sdk {
        arguments.push("-sdk".to_string());
        arguments.push(sdk.to_string_lossy().into_owned());
    }
    arguments.extend([
        "-module-name".to_string(),
        target.name.clone(),
        "-emit-module".to_string(),
        "-emit-module-path".to_string(),
        out_dir
            .join(format!("{}.swiftmodule", target.name))
            .to_string_lossy()
            .into_owned(),
        "-parse-as-library".to_string(),
        "-wmo".to_string(),
        "-emit-object".to_string(),
        "-o".to_string(),
        object_path(out_dir, &target.name)
            .to_string_lossy()
            .into_owned(),
    ]);
    arguments.extend(
        sources
            .iter()
            .map(|source| source.to_string_lossy().into_owned()),
    );
    Ok(BuildCommand {
        program: "swiftc",
        arguments,
    })
}

/// What building the project's packages produced.
///
/// Each target becomes a module (what `import` finds) and a static library (what
/// the link step needs). Packages are built into `<build dir>/packages/<name>`,
/// so a rebuild finds them where they were left.
#[derive(Debug)]
pub struct PackageBuild {
    /// Directories holding `.swiftmodule` files, for `-I`.
    pub module_dirs: Vec<PathBuf>,
    /// Static libraries to link.
    pub libraries: Vec<PathBuf>,
}

/// Build the project's packages, local and remote, returning where their modules and
/// libraries are.
pub fn build_local_packages(
    project: &crate::pbxproj::PbxProject,
    base_dir: &Path,
    build_dir: &Path,
    build_target: &BuildTarget,
    toolchain: &Toolchain,
) -> Result<PackageBuild, String> {
    let mut build = PackageBuild {
        module_dirs: Vec::new(),
        libraries: Vec::new(),
    };
    let products = project.objects_of_type("XCSwiftPackageProductDependency");
    if products.is_empty() {
        return Ok(build);
    }
    // A project may point at packages that live in it and at packages it fetches;
    // both are built the same way once they are on disk.
    let mut roots = project.local_packages(base_dir);
    let local: Vec<_> = roots.iter().filter_map(|root| root.file_name()).collect();
    let local: Vec<_> = local.iter().map(|name| name.to_ascii_lowercase()).collect();
    for reference in project.remote_packages() {
        let name = package_name_from_url(&reference.url);
        // As in Xcode, a package in the project replaces the one with its name.
        if local.iter().any(|it| *it == *name.to_ascii_lowercase()) {
            continue;
        }
        let requirement = Requirement::from_reference(&reference)?;
        let destination = build_dir.join("packages").join(&name);
        let root = resolve_remote(&reference.url, &requirement, &destination)?;
        roots.push(root);
    }
    // A package that no target uses may be one that this cannot read or compile.
    let mut packages = Vec::new();
    let mut unread = Vec::new();
    for root in &roots {
        match Package::load(root) {
            Ok(package) => packages.push(package),
            Err(error) => unread.push((root, error)),
        }
    }
    let mut used = BTreeSet::new();
    for product in products {
        let name = product.string("productName").unwrap_or_default();
        let mut all = packages.iter();
        let found = all
            .position(|package| package.product_targets(&name).is_some())
            .or_else(|| {
                let mut all = packages.iter();
                all.position(|package| package.target(&name).is_some())
            });
        match found {
            Some(index) => {
                used.insert(index);
            }
            None if name.starts_with("plugin:") => {}
            None => {
                let mut message = format!("no package of the project has the product '{name}'");
                // The folder of a package mostly has the name of its product. Without one,
                // it can be in each package that this cannot read.
                let is_named = |root: &Path| root.ends_with(&name);
                let has_named = unread.iter().any(|(root, _)| is_named(root));
                for (root, error) in &unread {
                    if is_named(root) || !has_named {
                        message.push_str(&format!("\n  not read: {error}"));
                    }
                }
                return Err(message);
            }
        }
    }
    let packages: Vec<_> = used.into_iter().map(|index| &packages[index]).collect();
    if packages.is_empty() {
        return Ok(build);
    }
    let toolchain = crate::swift::adapt(toolchain, build_target)?;
    let (swiftc, swiftc_arguments) = toolchain
        .swiftc
        .split_first()
        .ok_or("no Swift compiler is named")?;
    let sdk = build_target.sdk_path.as_deref();
    for package in packages {
        let root = &package.root;
        let out_dir = build_dir.join("packages").join(&package.name);
        std::fs::create_dir_all(&out_dir)
            .map_err(|error| format!("{}: {error}", out_dir.display()))?;
        for name in build_order(package)? {
            let Some(target) = package.target(&name) else {
                continue;
            };
            if target.has_resources {
                return Err(format!(
                    "the '{}' target in {} declares resources, which this cannot compile",
                    target.name,
                    root.display()
                ));
            }
            for key in &target.not_applied {
                eprintln!(
                    "paron: warning: the {key} of the package target '{}' are not applied",
                    target.name
                );
            }
            let command = target_command(target, root, &out_dir, &build_target.triple, sdk)?;
            if crate::command::uses_app_intents(command.arguments.iter().map(Path::new)) {
                eprintln!(
                    "paron: warning: the package target '{}' has no description of its App \
                     Intents: the system does not find them",
                    target.name
                );
            }
            let output = std::process::Command::new(swiftc)
                .args(swiftc_arguments)
                .args(&command.arguments)
                .output()
                .map_err(|error| format!("{swiftc}: {error}"))?;
            if !output.status.success() {
                return Err(failure(
                    &target.name,
                    &String::from_utf8_lossy(&output.stderr),
                ));
            }
            let library = out_dir.join(format!("lib{}.a", target.name));
            crate::command::archive(&library, &[object_path(&out_dir, &target.name)])?;
            build.libraries.push(library);
        }
        build.module_dirs.push(out_dir);
    }
    Ok(build)
}

/// Why a package target does not compile, from what the compiler printed.
///
/// `SwiftPM` makes `Bundle.module` for a target with resources, also when the manifest does
/// not name them, as for an asset catalogue. The compiler only says that it is not there.
fn failure(target: &str, messages: &str) -> String {
    let needs_resources = ["'Bundle'", "'Bundle?'"]
        .iter()
        .any(|name| messages.contains(&format!("{name} has no member 'module'")));
    if needs_resources {
        return format!(
            "building '{target}' failed: it seems to use its resources with 'Bundle.module', and \
             the resources of a package cannot be built yet\n{messages}"
        );
    }
    format!("building '{target}' failed:\n{messages}")
}

/// A version requirement, as SwiftPM expresses one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Requirement<'a> {
    /// `from:` and `upToNextMajorVersion`: this version or a later one below the
    /// next major.
    UpToNextMajor(&'a str),
    /// `upToNextMinorVersion`: below the next minor.
    UpToNextMinor(&'a str),
    /// `exact:`.
    Exact(&'a str),
    Branch(&'a str),
    Revision(&'a str),
    /// `range:`.
    Range(&'a str, &'a str),
}

impl<'a> Requirement<'a> {
    /// The requirement a project's reference expresses.
    pub fn from_reference(
        reference: &crate::pbxproj::RemotePackage,
    ) -> Result<Requirement<'_>, String> {
        let version = reference.version.as_deref();
        match reference.kind.as_str() {
            "upToNextMajorVersion" | "" => version
                .map(Requirement::UpToNextMajor)
                .ok_or_else(|| format!("{} has no version", reference.url)),
            "upToNextMinorVersion" => version
                .map(Requirement::UpToNextMinor)
                .ok_or_else(|| format!("{} has no version", reference.url)),
            "exactVersion" => version
                .map(Requirement::Exact)
                .ok_or_else(|| format!("{} has no version", reference.url)),
            "branch" => reference
                .branch
                .as_deref()
                .map(Requirement::Branch)
                .ok_or_else(|| format!("{} has no branch", reference.url)),
            "revision" => reference
                .revision
                .as_deref()
                .map(Requirement::Revision)
                .ok_or_else(|| format!("{} has no revision", reference.url)),
            other => Err(format!(
                "{} is pinned by '{other}', which this cannot resolve",
                reference.url
            )),
        }
    }

    /// Whether `version` satisfies the requirement.
    pub fn accepts(&self, version: &str) -> bool {
        let Some(candidate) = Semver::parse(version) else {
            return false;
        };
        match self {
            Requirement::Exact(wanted) => {
                Semver::parse(wanted).is_some_and(|wanted| wanted == candidate)
            }
            Requirement::UpToNextMajor(wanted) => Semver::parse(wanted)
                .is_some_and(|wanted| candidate >= wanted && candidate.major == wanted.major),
            Requirement::UpToNextMinor(wanted) => Semver::parse(wanted).is_some_and(|wanted| {
                candidate >= wanted
                    && candidate.major == wanted.major
                    && candidate.minor == wanted.minor
            }),
            Requirement::Range(low, high) => {
                let low = Semver::parse(low);
                let high = Semver::parse(high);
                match (low, high) {
                    (Some(low), Some(high)) => candidate >= low && candidate < high,
                    _ => false,
                }
            }
            // A branch or a revision names no version to compare.
            Requirement::Branch(_) | Requirement::Revision(_) => false,
        }
    }
}

/// A version, compared the way SwiftPM compares them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Semver {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl Semver {
    /// `1`, `1.2`, `1.2.3` and the same with a `v` or `-suffix`.
    pub fn parse(text: &str) -> Option<Semver> {
        let text = text.trim().trim_start_matches('v');
        let core = text.split(['-', '+']).next()?;
        let mut parts = core.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next().unwrap_or("0").parse().ok()?;
        let patch = parts.next().unwrap_or("0").parse().ok()?;
        Some(Semver {
            major,
            minor,
            patch,
        })
    }
}

/// Pick the version to check out from a repository's tags: the highest that the
/// requirement accepts.
pub fn choose_version<'a, I>(requirement: &Requirement<'_>, tags: I) -> Option<String>
where
    I: IntoIterator<Item = &'a str>,
{
    let mut best: Option<(Semver, String)> = None;
    for tag in tags {
        // A pre-release is not what a version requirement asks for; SwiftPM
        // ignores them unless the requirement names one.
        let trimmed = tag.trim().trim_start_matches('v');
        if trimmed.contains('-') {
            continue;
        }
        let Some(version) = Semver::parse(tag) else {
            continue;
        };
        if !requirement.accepts(tag) {
            continue;
        }
        if best.as_ref().is_none_or(|(current, _)| version > *current) {
            best = Some((version, tag.to_string()));
        }
    }
    best.map(|(_, tag)| tag)
}

/// Check out a remote package into `destination`, returning where it landed.
///
/// The clone is shallow and at the chosen tag: a build needs the sources of one
/// revision, not the history. A package already checked out there is left alone,
/// which is what makes a rebuild cheap.
pub fn resolve_remote(
    url: &str,
    requirement: &Requirement<'_>,
    destination: &Path,
) -> Result<PathBuf, String> {
    if destination.join("Package.swift").is_file() {
        return Ok(destination.to_path_buf());
    }
    let reference = match requirement {
        Requirement::Branch(branch) => branch.to_string(),
        Requirement::Revision(revision) => revision.to_string(),
        _ => {
            let tags = git_tags(url)?;
            let names: Vec<&str> = tags.iter().map(|tag| tag.as_str()).collect();
            choose_version(requirement, names).ok_or_else(|| {
                format!(
                    "{url} has no tag satisfying the requirement{}",
                    match requirement {
                        Requirement::UpToNextMajor(v)
                        | Requirement::UpToNextMinor(v)
                        | Requirement::Exact(v) => format!(" {v}"),
                        Requirement::Range(low, high) => format!(" {low}..<{high}"),
                        _ => String::new(),
                    }
                )
            })?
        }
    };

    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let destination_text = destination.to_string_lossy().into_owned();
    let cloned = git(&[
        "clone",
        "--quiet",
        "--depth",
        "1",
        "--branch",
        &reference,
        url,
        &destination_text,
    ]);
    if cloned.is_err() {
        // Not a branch or a tag: fetch the revision on its own.
        git(&["init", "--quiet", &destination_text])?;
        git(&["-C", &destination_text, "remote", "add", "origin", url])?;
        git(&[
            "-C",
            &destination_text,
            "fetch",
            "--quiet",
            "--depth",
            "1",
            "origin",
            &reference,
        ])?;
        git(&["-C", &destination_text, "checkout", "--quiet", "FETCH_HEAD"])?;
    }
    Ok(destination.to_path_buf())
}

/// `git`, for a repository that the arguments name.
///
/// A hook and `git rebase --exec` tell their commands which repository they are
/// for. That wins over `-C`, so `git` would write into the user's project.
fn git_command() -> std::process::Command {
    let mut command = std::process::Command::new("git");
    for name in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
        "GIT_PREFIX",
    ] {
        command.env_remove(name);
    }
    command
}

/// Run `git` and return its stdout.
fn git(arguments: &[&str]) -> Result<String, String> {
    let output = git_command()
        .args(arguments)
        .output()
        .map_err(|error| format!("git: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "git {}: {}",
            arguments.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The tags a repository publishes.
fn git_tags(url: &str) -> Result<Vec<String>, String> {
    let output = git(&["ls-remote", "--tags", "--refs", url])?;
    Ok(output
        .lines()
        .filter_map(|line| line.split("refs/tags/").nth(1))
        .map(|tag| tag.trim().to_string())
        .filter(|tag| !tag.is_empty())
        .collect())
}

/// The name a repository's package goes by on disk.
fn package_name_from_url(url: &str) -> String {
    let trimmed = url.trim_end_matches('/').trim_end_matches(".git");
    trimmed
        .rsplit('/')
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or("package")
        .to_string()
}

/// The Swift files in the folder of a target and in the folders inside it. Any other file
/// that `SwiftPM` would take gives a warning.
fn sources_of(target: &Target, directory: &Path) -> Result<Vec<PathBuf>, String> {
    let is_in = |paths: &[String], file: &Path| {
        let mut paths = paths.iter();
        paths.any(|path| file.starts_with(directory.join(path)))
    };
    let mut folders = vec![directory.to_path_buf()];
    let mut sources = Vec::new();
    while let Some(folder) = folders.pop() {
        let read = |error: std::io::Error| format!("{}: {error}", folder.display());
        for entry in std::fs::read_dir(&folder).map_err(read)? {
            let path = entry.map_err(read)?.path();
            let is_hidden = path
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with('.'));
            if is_hidden || is_in(&target.exclude, &path) {
                continue;
            }
            let extension = path.extension().and_then(|it| it.to_str()).unwrap_or("");
            // A folder with an extension is one thing, such as an asset catalogue.
            if path.is_dir() && extension.is_empty() {
                folders.push(path);
            } else if extension != "swift" {
                eprintln!(
                    "paron: warning: {}: this file is left out (in package target '{}')",
                    path.display(),
                    target.name
                );
            } else if target.sources.is_empty() || is_in(&target.sources, &path) {
                sources.push(path);
            }
        }
    }
    sources.sort();
    Ok(sources)
}

/// The order targets must be built in: a target comes after what it depends on.
pub fn build_order(package: &Package) -> Result<Vec<String>, String> {
    let mut order = Vec::new();
    let mut visiting = Vec::new();

    fn visit(
        package: &Package,
        name: &str,
        order: &mut Vec<String>,
        visiting: &mut Vec<String>,
    ) -> Result<(), String> {
        if order.iter().any(|built| built == name) {
            return Ok(());
        }
        if visiting.iter().any(|current| current == name) {
            return Err(format!(
                "the package's targets depend on each other in a cycle at {name}"
            ));
        }
        let Some(target) = package.target(name) else {
            return Err(format!("the package names no target '{name}'"));
        };
        visiting.push(name.to_string());
        for dependency in &target.dependencies {
            visit(package, dependency, order, visiting)?;
        }
        visiting.pop();
        order.push(name.to_string());
        Ok(())
    }

    for target in &package.targets {
        if target.kind == TargetKind::Test {
            continue;
        }
        visit(package, &target.name, &mut order, &mut visiting)?;
    }
    Ok(order)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"// swift-tools-version:5.9
import PackageDescription

let package = Package(
    name: "Greeting",
    defaultLocalization: "en",
    products: [
        .library(name: "Greeting", targets: ["Greeting"]),
        .library(name: "All", targets: ["Greeting", "Extras"]),
    ],
    targets: [
        .target(
            name: "Greeting",
            dependencies: ["Extras"],
            path: "Sources/Greeting"
        ),
        .target(name: "Extras", dependencies: []),
        .testTarget(name: "GreetingTests", dependencies: ["Greeting"]),
    ]
)
"#;

    #[test]
    fn a_target_that_needs_its_resources_says_so() {
        for bundle in ["Bundle", "Bundle?"] {
            let line = format!("a.swift:1:2: error: type '{bundle}' has no member 'module'");
            let message = failure("Kit", &line);
            assert!(message.contains("the resources of a package"), "{message}");
            assert!(message.ends_with(&line), "{message}");
        }
        for other in ["Host", "BundleStore"] {
            let line = format!("a.swift:1:2: error: type '{other}' has no member 'module'");
            let expected = format!("building 'Kit' failed:\n{line}");
            assert_eq!(failure("Kit", &line), expected);
        }
    }

    #[test]
    fn a_manifest_names_its_package_targets_and_products() {
        let package = parse(MANIFEST).expect("parses");
        assert_eq!(package.name, "Greeting");
        assert_eq!(package.targets.len(), 3);

        let greeting = package.target("Greeting").expect("Greeting");
        assert_eq!(greeting.kind, TargetKind::Regular);
        assert_eq!(greeting.path, "Sources/Greeting");
        assert_eq!(greeting.dependencies, vec!["Extras"]);

        // A target without a path gets the conventional one.
        let extras = package.target("Extras").expect("Extras");
        assert_eq!(extras.path, "Sources/Extras");

        assert_eq!(
            package.target("GreetingTests").unwrap().kind,
            TargetKind::Test
        );
        assert_eq!(
            package.product_targets("All"),
            Some(&["Greeting".to_string(), "Extras".to_string()][..])
        );
    }

    #[test]
    fn a_manifest_depending_on_other_packages_is_refused() {
        let text = r#"
let package = Package(
    name: "App",
    dependencies: [.package(url: "https://example.com/Thing.git", from: "1.0.0")],
    targets: [.target(name: "App")]
)
"#;
        let error = parse(text).expect_err("remote packages are not resolvable");
        assert!(error.contains("depend"), "unhelpful: {error}");
    }

    #[test]
    fn a_manifest_declaring_no_targets_is_refused() {
        let error = parse("let package = Package(name: \"Empty\")").expect_err("no targets");
        assert!(error.contains("no targets"), "unhelpful: {error}");
    }

    #[test]
    fn targets_are_built_after_what_they_depend_on() {
        let package = parse(MANIFEST).expect("parses");
        let order = build_order(&package).expect("orders");
        let greeting = order.iter().position(|name| name == "Greeting").unwrap();
        let extras = order.iter().position(|name| name == "Extras").unwrap();
        assert!(extras < greeting, "{order:?}");
        assert!(
            !order.contains(&"GreetingTests".to_string()),
            "tests are not built"
        );
    }

    #[test]
    fn a_package_target_has_the_files_of_its_folders() {
        let dir = std::env::temp_dir().join("paron_swiftpm_folders");
        let _ = std::fs::remove_dir_all(&dir);
        for name in ["A.swift", "Deep/B.swift", "Deep/Old/C.swift", "notes.md"] {
            let path = dir.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        let sources = |arguments: &str| -> Vec<String> {
            let text = format!(
                "let package = Package(name: \"P\", targets: [.target(name: \"P\", {arguments})])"
            );
            let package = parse(&text).expect("parses");
            let sources = sources_of(&package.targets[0], &dir).expect("reads");
            let sources = sources.iter().map(|it| it.strip_prefix(&dir).unwrap());
            sources.map(|it| it.display().to_string()).collect()
        };
        assert_eq!(
            sources("path: \"\""),
            ["A.swift", "Deep/B.swift", "Deep/Old/C.swift"]
        );
        assert_eq!(
            sources("exclude: [\"Deep/Old\"]"),
            ["A.swift", "Deep/B.swift"]
        );
        assert_eq!(sources("sources: [\"A.swift\"]"), ["A.swift"]);
    }

    #[test]
    fn a_target_command_emits_a_module_and_an_object() {
        let dir = std::env::temp_dir().join("paron_swiftpm_command");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Sources/Greeting")).unwrap();
        std::fs::write(
            dir.join("Sources/Greeting/Hello.swift"),
            "public let hello = 1\n",
        )
        .unwrap();

        let package = parse(MANIFEST).expect("parses");
        let target = package.target("Greeting").unwrap();
        let command = target_command(
            target,
            &dir,
            &dir.join("out"),
            "arm64-apple-ios17.0",
            Some(Path::new("/SDKs/iPhoneOS.sdk")),
        )
        .expect("builds a command");

        for expected in [
            "-module-name",
            "Greeting",
            "-emit-module-path",
            "-parse-as-library",
            "-emit-object",
        ] {
            assert!(
                command
                    .arguments
                    .iter()
                    .any(|argument| argument == expected),
                "missing {expected}: {:?}",
                command.arguments
            );
        }
        // The sources are absolute paths, so the file is found by its tail.
        assert!(
            command
                .arguments
                .iter()
                .any(|argument| argument.ends_with("Hello.swift"))
        );
        assert!(
            command
                .arguments
                .iter()
                .any(|argument| argument.ends_with("Greeting.o"))
        );
    }

    #[test]
    fn a_version_requirement_picks_the_highest_tag_it_accepts() {
        let tags = ["1.0.0", "1.2.0", "v1.4.3", "2.0.0", "1.5.0-beta"];

        let major = Requirement::UpToNextMajor("1.0.0");
        assert_eq!(choose_version(&major, tags).as_deref(), Some("v1.4.3"));

        let minor = Requirement::UpToNextMinor("1.2.0");
        assert_eq!(choose_version(&minor, tags).as_deref(), Some("1.2.0"));

        let exact = Requirement::Exact("1.0.0");
        assert_eq!(choose_version(&exact, tags).as_deref(), Some("1.0.0"));

        let none = Requirement::UpToNextMajor("3.0.0");
        assert_eq!(choose_version(&none, tags), None);
    }

    #[test]
    fn a_requirement_without_a_version_is_refused() {
        let reference = crate::pbxproj::RemotePackage {
            url: "https://example.com/Thing.git".to_string(),
            kind: "branch".to_string(),
            version: None,
            branch: None,
            revision: None,
        };
        let error = Requirement::from_reference(&reference).expect_err("no branch named");
        assert!(error.contains("no branch"), "unhelpful: {error}");
    }

    #[test]
    fn git_does_not_use_the_repository_of_a_hook() {
        let command = git_command();
        let removed: Vec<_> = command
            .get_envs()
            .filter(|(_, value)| value.is_none())
            .map(|(name, _)| name)
            .collect();
        for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
            assert!(removed.contains(&name.as_ref()), "{name} is kept");
        }
    }

    /// A repository with two tags, standing in for one this would fetch.
    fn make_repository(dir: &Path) -> String {
        std::fs::create_dir_all(dir.join("Sources/Greeting")).unwrap();
        let status = git_command()
            .args(["init", "--quiet", dir.to_str().unwrap()])
            .status()
            .unwrap();
        assert!(status.success(), "git init");
        std::fs::write(
            dir.join("Package.swift"),
            "// swift-tools-version:5.9\nimport PackageDescription\n\nlet package = Package(\n    name: \"Greeting\",\n    targets: [.target(name: \"Greeting\", path: \"Sources/Greeting\")]\n)\n",
        )
        .unwrap();
        for (tag, text) in [("1.0.0", "v1"), ("1.1.0", "v11")] {
            std::fs::write(
                dir.join("Sources/Greeting/Greeting.swift"),
                format!("public let version = \"{text}\"\n"),
            )
            .unwrap();
            // Signing and identity are the machine's business, not the test's:
            // a global `commit.gpgsign` would have git reach for a signing agent
            // that is not there.
            let quiet = [
                "-c",
                "commit.gpgsign=false",
                "-c",
                "user.name=paron",
                "-c",
                "user.email=paron@example.com",
            ];
            for arguments in [
                vec!["-C", dir.to_str().unwrap(), "add", "-A"],
                vec!["-C", dir.to_str().unwrap(), "commit", "-qm", tag],
                vec!["-C", dir.to_str().unwrap(), "tag", tag],
            ] {
                let status = git_command()
                    .args(quiet)
                    .args(&arguments)
                    .env("GIT_AUTHOR_NAME", "paron")
                    .env("GIT_AUTHOR_EMAIL", "paron@example.com")
                    .env("GIT_COMMITTER_NAME", "paron")
                    .env("GIT_COMMITTER_EMAIL", "paron@example.com")
                    .status()
                    .unwrap();
                assert!(status.success(), "git {:?}", arguments);
            }
        }
        dir.to_str().unwrap().to_string()
    }

    #[test]
    fn a_remote_package_is_checked_out_at_the_version_the_project_asks_for() {
        let dir = std::env::temp_dir().join("paron_swiftpm_remote");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let url = make_repository(&dir.join("repo"));

        let requirement = Requirement::UpToNextMinor("1.0.0");
        let destination = dir.join("checkout");
        let root = resolve_remote(&url, &requirement, &destination).expect("resolves");
        assert!(root.join("Package.swift").is_file());
        let source = std::fs::read_to_string(root.join("Sources/Greeting/Greeting.swift")).unwrap();
        assert!(source.contains("v1"), "checked out {source:?}");
        assert!(
            !source.contains("v11"),
            "took a version the requirement forbids"
        );

        // Resolving again reuses what is there.
        let again = resolve_remote(&url, &requirement, &destination).expect("resolves again");
        assert_eq!(again, root);
    }

    #[test]
    fn resources_are_noticed_because_a_build_cannot_compile_them_yet() {
        let text = r#"
let package = Package(name: "WithResources", targets: [
    .target(name: "WithResources", resources: [.process("Assets.xcassets")])
])
"#;
        let package = parse(text).expect("parses");
        assert!(package.target("WithResources").unwrap().has_resources);
    }
}
