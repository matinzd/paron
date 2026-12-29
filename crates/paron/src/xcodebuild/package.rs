//! A Swift package that has no project.
//!
//! Xcode makes schemes for the products of such a package. Here, a small project in the folder for
//! the results has one target for the scheme, which needs these products. So the rest of the
//! build is the same as for each other project.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use super::{EXIT_FAILED, EXIT_NO_PROJECT, EXIT_UNREADABLE, Failure, Invocation, absolute};

/// What the manifest of a package says.
#[derive(Debug, PartialEq, Eq)]
struct Package {
    name: String,
    /// The libraries and programs. Xcode makes no scheme for a plug-in or a macro.
    products: Vec<String>,
    /// The programs that are only targets. The package manager makes products of them, but not for
    /// another package, and here the packages of a build are all needed by another one.
    only_targets: Vec<String>,
}

impl Package {
    fn read(folder: &Path, scratch: &Path) -> Result<Package, Failure> {
        let failed = |message: String| Failure(message, EXIT_UNREADABLE);
        let output = Command::new("swift")
            .args(["package", "--package-path"])
            .arg(folder)
            .arg("--scratch-path")
            .arg(scratch)
            .arg("dump-package")
            .output()
            .map_err(|error| failed(format!("cannot run swift: {error}")))?;
        if !output.status.success() {
            let messages = String::from_utf8_lossy(&output.stderr);
            return Err(failed(format!("the package:\n{}", messages.trim_end())));
        }
        let manifest = serde_json::from_slice(&output.stdout);
        let manifest: Value =
            manifest.map_err(|error| failed(format!("cannot read the manifest: {error}")))?;
        Ok(Package::from_manifest(&manifest))
    }

    fn from_manifest(manifest: &Value) -> Package {
        let text = |it: &Value| it.as_str().unwrap_or_default().to_string();
        let list = |it: &Value| it.as_array().cloned().unwrap_or_default();
        let (mut products, mut started) = (Vec::new(), Vec::new());
        for product in list(&manifest["products"]) {
            let is_program = product["type"].get("executable").is_some();
            if is_program {
                started.extend(list(&product["targets"]).iter().map(text));
            }
            if is_program || product["type"].get("library").is_some() {
                products.push(text(&product["name"]));
            }
        }
        let targets = list(&manifest["targets"]);
        let programs = targets.iter().filter(|it| it["type"] == "executable");
        let only_targets = programs.map(|it| text(&it["name"]));
        Package {
            name: text(&manifest["name"]),
            products,
            only_targets: only_targets.filter(|it| !started.contains(it)).collect(),
        }
    }

    /// The schemes that Xcode makes, each with its products. The only product has the name of the
    /// package.
    fn schemes(&self) -> Vec<(String, Vec<String>)> {
        let products = self.products.iter().chain(&self.only_targets);
        let products: Vec<String> = products.cloned().collect();
        if products.len() == 1 {
            return vec![(self.name.clone(), products)];
        }
        let each = products.iter().map(|it| (it.clone(), vec![it.clone()]));
        let mut all: Vec<_> = each.collect();
        all.push((format!("{}-Package", self.name), products));
        all
    }
}

/// The package in a folder, when it has no project of its own.
pub(super) fn find(folder: &Path) -> Option<PathBuf> {
    let has_project = fs::read_dir(folder).ok()?.flatten().any(|it| {
        let path = it.path();
        let kind = path.extension().unwrap_or_default();
        kind == "xcodeproj" || kind == "xcworkspace"
    });
    (!has_project && crate::pbxproj::is_swift_package(folder)).then(|| folder.to_path_buf())
}

/// The folder with the schemes that somebody made by hand.
fn own_schemes(folder: &Path) -> PathBuf {
    folder.join(".swiftpm/xcode")
}

/// `-list`.
pub(super) fn list(folder: &Path, invocation: &Invocation) -> Result<(), Failure> {
    let package = Package::read(folder, &scratch(invocation))?;
    let mut schemes = crate::scheme::names(&own_schemes(folder));
    schemes.extend(package.schemes().into_iter().map(|(name, _)| name));
    crate::scheme::sort(&mut schemes);
    println!(
        "Information about workspace \"{}\":\n    Schemes:",
        package.name
    );
    for scheme in schemes {
        println!("        {scheme}");
    }
    println!();
    Ok(())
}

fn scratch(invocation: &Invocation) -> PathBuf {
    invocation.build_dir().join("SourcePackages")
}

/// Write the project for the scheme, and return its folder.
pub(super) fn write_project(folder: &Path, invocation: &Invocation) -> Result<PathBuf, Failure> {
    let folder = absolute(folder)?;
    let Some(scheme) = &invocation.scheme else {
        let message = format!(
            "The directory {} does not contain an Xcode project.",
            folder.display()
        );
        return Err(Failure(message, EXIT_NO_PROJECT));
    };
    let refused = |message: String| Failure(message, EXIT_FAILED);
    if crate::scheme::names(&own_schemes(&folder)).contains(scheme) {
        return Err(refused(format!(
            "the scheme \"{scheme}\" is a file in .swiftpm, which is not supported for a package"
        )));
    }
    let package = Package::read(&folder, &scratch(invocation))?;
    let mut schemes = package.schemes().into_iter();
    let Some((_, mut products)) = schemes.find(|(name, _)| name == scheme) else {
        return Err(refused(format!(
            "The workspace named \"{}\" does not contain a scheme named \"{scheme}\". The \
             \"-list\" option can be used to find the names of the schemes in the workspace.",
            package.name
        )));
    };
    let left_out = |it: &String| package.only_targets.contains(it);
    for program in products.iter().filter(|it| left_out(it)) {
        eprintln!(
            "paron: warning: the program {program} is left out, because it is not in the products \
             of the package"
        );
    }
    products.retain(|it| !left_out(it));
    if products.is_empty() {
        let message = "a scheme without a product of the package is not supported".to_string();
        return Err(refused(message));
    }
    let name = format!("{}.xcodeproj", package.name);
    let project = absolute(&invocation.build_dir())?
        .join("Package")
        .join(name);
    let write = || {
        let versions = project.join("project.xcworkspace/xcshareddata/swiftpm");
        fs::create_dir_all(&versions)?;
        let versions = versions.join("Package.resolved");
        match fs::copy(folder.join("Package.resolved"), &versions) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                // An earlier build can have had one.
                let _ = fs::remove_file(versions);
            }
            copied => drop(copied?),
        }
        fs::write(
            project.join("project.pbxproj"),
            text(&folder, scheme, &products),
        )
    };
    write().map_err(|error: std::io::Error| refused(format!("{}: {error}", project.display())))?;
    Ok(project)
}

/// A project with one target, which needs the products.
fn text(folder: &Path, scheme: &str, products: &[String]) -> String {
    let quoted = |text: &str| format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""));
    let ids: Vec<String> = (0..products.len()).map(|it| format!("NEED{it}")).collect();
    let mut objects = String::new();
    for (id, product) in ids.iter().zip(products) {
        objects += &format!(
            "{id} = {{isa = PBXTargetDependency; productRef = {id}P; }};\n\
             {id}P = {{isa = XCSwiftPackageProductDependency; package = PACKAGE; \
             productName = {}; }};\n",
            quoted(product)
        );
    }
    format!(
        "// !$*UTF8*$!
{{ archiveVersion = 1; objectVersion = 60; rootObject = PROJECT; objects = {{
PROJECT = {{isa = PBXProject; buildConfigurationList = CONFIGURATIONS; mainGroup = GROUP; \
         packageReferences = (PACKAGE); targets = (TARGET); }};
GROUP = {{isa = PBXGroup; children = (); sourceTree = \"<group>\"; }};
PACKAGE = {{isa = XCLocalSwiftPackageReference; relativePath = {}; }};
CONFIGURATIONS = {{isa = XCConfigurationList; buildConfigurations = (DEBUG, RELEASE); \
         defaultConfigurationName = Release; }};
DEBUG = {{isa = XCBuildConfiguration; name = Debug; buildSettings = {{SDKROOT = iphoneos; }}; }};
RELEASE = {{isa = XCBuildConfiguration; name = Release; buildSettings = {{SDKROOT = iphoneos; }}; }};
TARGET = {{isa = PBXAggregateTarget; name = {}; buildConfigurationList = CONFIGURATIONS; \
         buildPhases = (); dependencies = ({}); }};
{objects}}}; }}
",
        quoted(&folder.to_string_lossy()),
        quoted(scheme),
        ids.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn package(products: &[(&str, &str)], programs: &[&str]) -> Package {
        let products = products.iter();
        let products: Vec<_> = products
            .map(|(name, kind)| json!({"name": name, "targets": [name], "type": {*kind: null}}))
            .collect();
        let programs = programs.iter();
        let targets: Vec<_> = programs
            .map(|it| json!({"name": it, "type": "executable"}))
            .collect();
        Package::from_manifest(&json!({"name": "Two", "products": products, "targets": targets}))
    }

    /// The names are the ones that `xcodebuild -list` of Xcode 27.2 gives for such packages.
    #[test]
    fn a_package_has_the_schemes_of_xcode() {
        let names = |products, programs| {
            let schemes = package(products, programs).schemes().into_iter();
            schemes.map(|(name, _)| name).collect::<Vec<_>>()
        };
        assert_eq!(names(&[], &[]), ["Two-Package"]);
        assert_eq!(names(&[("Other", "library")], &[]), ["Two"]);
        assert_eq!(names(&[("run", "executable")], &["run"]), ["Two"]);
        assert_eq!(names(&[], &["run"]), ["Two"]);
        let with_plug_in = [("Other", "library"), ("Gen", "plugin")];
        assert_eq!(names(&with_plug_in, &[]), ["Two"]);
        assert_eq!(
            names(&[("Alpha", "library"), ("Two", "library")], &[]),
            ["Alpha", "Two", "Two-Package"]
        );
        assert_eq!(
            names(&[("Alpha", "library")], &["run"]),
            ["Alpha", "run", "Two-Package"]
        );
    }

    #[test]
    fn a_scheme_has_its_products() {
        let package = package(&[("Alpha", "library"), ("tool", "executable")], &["tool"]);
        let schemes = package.schemes();
        assert_eq!(schemes[1].1, ["tool"]);
        assert_eq!(schemes[2].1, ["Alpha", "tool"]);
        // An accent can be a character of its own.
        let folder = "/some \"cafe\u{301}\"\\folder";
        let text = text(Path::new(folder), &schemes[2].0, &schemes[2].1);
        let project = crate::pbxproj::PbxProject::parse(text.as_bytes()).unwrap();
        let target = project.target("Two-Package").unwrap();
        assert_eq!(target.ids("dependencies").len(), 2);
        let place = project.objects_of_type("XCLocalSwiftPackageReference")[0];
        assert_eq!(place.string("relativePath").as_deref(), Some(folder));
    }
}
