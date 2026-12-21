//! `Package.swift`: enough of a manifest to build a local package.
//!
//! A manifest is Swift source, and running it is not something a build tool
//! without a Swift host can do. What manifests actually look like, though, is a
//! list of declarations with string literals in them, and that is what this reads:
//! the package's name, its targets with their paths and dependencies, and its
//! products. A manifest using something outside that shape is refused by name
//! rather than guessed at.
//!
//! The subset a build needs is a package that lives in the project (a *local*
//! package) with Swift sources and no package-level dependencies.

use std::path::{Path, PathBuf};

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
        let text = std::fs::read_to_string(&manifest)
            .map_err(|error| format!("{}: {error}", manifest.display()))?;
        let mut package = parse(&text)?;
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
        let Some(first) = rest.chars().next() else {
            return None;
        };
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

/// The command that builds one target into a static library and a module.
///
/// A package target is consumed in two ways: its module is what `import` finds,
/// and its library is what the link step needs. One invocation produces both.
pub fn target_command(
    target: &Target,
    package_root: &Path,
    out_dir: &Path,
    triple: &str,
    sdk: Option<&Path>,
) -> Result<BuildCommand, String> {
    let directory = package_root.join(&target.path);
    let sources = sources_in(&directory)?;
    if sources.is_empty() {
        return Err(format!(
            "the '{}' target has no sources in {}",
            target.name,
            directory.display()
        ));
    }
    let mut arguments = vec![
        "-target".to_string(),
        triple.to_string(),
    ];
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
        "-emit-library".to_string(),
        "-static".to_string(),
        "-o".to_string(),
        out_dir
            .join(format!("lib{}.a", target.name))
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

/// Build every local package the project carries.
///
/// Each target becomes a module (what `import` finds) and a static library (what
/// the link step needs). Packages are built into `<build dir>/packages/<name>`,
/// so a rebuild finds them where they were left.
pub struct PackageBuild {
    /// Directories holding `.swiftmodule` files, for `-I`.
    pub module_dirs: Vec<PathBuf>,
    /// Static libraries to link.
    pub libraries: Vec<PathBuf>,
}

/// Build the project's local packages, returning where their modules and
/// libraries are.
pub fn build_local_packages(
    project: &crate::pbxproj::PbxProject,
    base_dir: &Path,
    build_dir: &Path,
    triple: &str,
    sdk: Option<&Path>,
    swiftc: &Path,
) -> Result<PackageBuild, String> {
    let mut build = PackageBuild {
        module_dirs: Vec::new(),
        libraries: Vec::new(),
    };
    for root in project.local_packages(base_dir) {
        let package = Package::load(&root)?;
        let out_dir = build_dir.join("packages").join(&package.name);
        std::fs::create_dir_all(&out_dir)
            .map_err(|error| format!("{}: {error}", out_dir.display()))?;
        for name in build_order(&package)? {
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
            let command = target_command(target, &root, &out_dir, triple, sdk)?;
            let output = std::process::Command::new(swiftc)
                .args(&command.arguments)
                .output()
                .map_err(|error| format!("{}: {error}", swiftc.display()))?;
            if !output.status.success() {
                return Err(format!(
                    "building '{}' failed:\n{}",
                    target.name,
                    String::from_utf8_lossy(&output.stderr)
                ));
            }
            build
                .libraries
                .push(out_dir.join(format!("lib{}.a", target.name)));
        }
        build.module_dirs.push(out_dir);
    }
    Ok(build)
}

/// The Swift sources of a target directory.
fn sources_in(directory: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    let entries = std::fs::read_dir(directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) == Some("swift") {
            out.push(path);
        }
    }
    out.sort();
    Ok(out)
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
            return Err(format!("the package's targets depend on each other in a cycle at {name}"));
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

        assert_eq!(package.target("GreetingTests").unwrap().kind, TargetKind::Test);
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
        assert!(!order.contains(&"GreetingTests".to_string()), "tests are not built");
    }

    #[test]
    fn a_target_command_emits_a_module_and_a_static_library() {
        let dir = std::env::temp_dir().join("xcp_swiftpm_command");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Sources/Greeting")).unwrap();
        std::fs::write(dir.join("Sources/Greeting/Hello.swift"), "public let hello = 1\n").unwrap();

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
            "-emit-library",
            "-static",
        ] {
            assert!(
                command.arguments.iter().any(|argument| argument == expected),
                "missing {expected}: {:?}",
                command.arguments
            );
        }
        // The sources are absolute paths, so the file is found by its tail.
        assert!(command.arguments.iter().any(|argument| argument.ends_with("Hello.swift")));
        assert!(command.arguments.iter().any(|argument| argument.ends_with("libGreeting.a")));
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
