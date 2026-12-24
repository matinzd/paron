//! What a project asks for and a build cannot give.
//!
//! A build does not leave out a part of the project without saying so. What the app needs
//! to run stops the build. The app works without the rest, which gives a warning.

use std::path::Path;

use crate::filetype;
use crate::pbxproj::{self, PbxObject, PbxProject, settings_of};
use crate::settings::{ResolvedSettings, is_path_like, on_disk};

/// The messages about one build, each one line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LeftOut {
    /// What the app does not run without.
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

/// How a target uses a product.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Use {
    /// The bundle or the program has it.
    Contains,
    /// It only has to be built first.
    DependsOn,
}

/// What of the target in `settings` is left out. `slice` is for
/// [`PbxProject::resolve_frameworks_for`].
pub fn of_target(
    project: &PbxProject,
    base_dir: &Path,
    settings: &ResolvedSettings,
    slice: Option<(&str, &str, bool)>,
) -> LeftOut {
    let mut check = Check {
        project,
        target: &settings.target,
        out: LeftOut::default(),
    };
    check.phases(base_dir, settings, slice);
    check.build_rules(base_dir);
    check.dependencies();
    check.product_settings(settings);
    check.out
}

/// Whether a build makes products of this type, on its own or to link them.
pub fn is_built(product_type: &str) -> bool {
    let kind = product_type.rsplit_once("product-type").map(|(_, it)| it);
    matches!(
        kind,
        Some(
            ".application"
                | ".tool"
                | ".bundle.unit-test"
                | ".library.static"
                | ".library.dynamic"
                | ".framework"
                | ".framework.static"
        )
    )
}

/// Why a target cannot be what a build makes, if so.
pub fn refusal(project: &PbxProject, target_name: &str) -> Option<String> {
    let product_type = project.target(target_name)?.string("productType")?;
    if project.is_static_library(target_name) {
        Some(format!(
            "'{target_name}' is a static library: build a target that links it"
        ))
    } else if is_built(&product_type) {
        None
    } else {
        Some(format!(
            "'{target_name}' is {}, which cannot be built yet",
            with_article(&kind_name(&product_type))
        ))
    }
}

/// What people call a product type.
fn kind_name(product_type: &str) -> String {
    let (_, kind) = product_type
        .rsplit_once("product-type.")
        .unwrap_or(("", product_type));
    let name = match kind {
        "framework" | "framework.static" => "framework",
        "library.static" => "static library",
        "library.dynamic" => "dynamic library",
        "bundle" => "bundle",
        "tool" => "command line tool",
        "application" => "app",
        "application.on-demand-install-capable" => "app clip",
        _ if kind.starts_with("application.watchapp") => "watch app",
        _ if kind.starts_with("bundle.") => "test bundle",
        _ if kind.contains("extension") => "app extension",
        _ => return format!("product of type {product_type}"),
    };
    name.to_string()
}

fn with_article(noun: &str) -> String {
    let article = if noun.starts_with('a') { "an" } else { "a" };
    format!("{article} {noun}")
}

struct Check<'a> {
    project: &'a PbxProject,
    target: &'a str,
    out: LeftOut,
}

impl Check<'_> {
    fn error(&mut self, message: &str) {
        let message = format!("{message} (in target '{}')", self.target);
        if !self.out.errors.contains(&message) {
            self.out.errors.push(message);
        }
    }

    fn warn(&mut self, message: &str) {
        let message = format!("{message} (in target '{}')", self.target);
        if !self.out.warnings.contains(&message) {
            self.out.warnings.push(message);
        }
    }

    /// The files of the build phases, and the phases that nothing here runs.
    fn phases(
        &mut self,
        base_dir: &Path,
        settings: &ResolvedSettings,
        slice: Option<(&str, &str, bool)>,
    ) {
        let project = self.project;
        let all_paths = project.resolve_all_file_paths(base_dir);
        for phase in project.phases(self.target) {
            let files = project.files_of(phase);
            match phase.isa.as_str() {
                "PBXSourcesBuildPhase" | "PBXShellScriptBuildPhase" => continue,
                "PBXFrameworksBuildPhase" | "PBXResourcesBuildPhase" => {}
                "PBXCopyFilesBuildPhase" if pbxproj::is_skipped(phase, settings) => continue,
                "PBXCopyFilesBuildPhase" => {
                    if pbxproj::copy_destination(phase, settings).is_none() && !files.is_empty() {
                        let names = names_of(&files);
                        self.warn(&format!(
                            "a Copy Files phase has no destination: {names} is not copied"
                        ));
                        continue;
                    }
                }
                "PBXHeadersBuildPhase" if project.is_framework(self.target) => continue,
                "PBXHeadersBuildPhase" => {
                    // Xcode copies only these, and leaves the others where they are.
                    let mut copied = files;
                    copied.retain(|(file, _)| is_public_header(file));
                    if !copied.is_empty() {
                        let names = names_of(&copied);
                        self.warn(&format!("public headers are not copied: {names}"));
                    }
                    continue;
                }
                other => {
                    if !files.is_empty() {
                        let names = names_of(&files);
                        self.warn(&format!(
                            "a build phase of type {other} does not run: {names} is left out"
                        ));
                    }
                    continue;
                }
            }
            let mut tagged = files.clone();
            tagged.retain(|(file, _)| !settings_of(file, "ASSET_TAGS").is_empty());
            if !tagged.is_empty() {
                let names = names_of(&tagged);
                self.warn(&format!(
                    "on-demand resources are not supported: {names} is in the app itself, \
                     without its tags"
                ));
            }
            for (_, reference) in files {
                if let Some(made_by) = project.target_making(reference) {
                    self.product(made_by, Use::Contains);
                } else if reference.isa == "PBXReferenceProxy" {
                    self.error(&format!(
                        "{} is a product of another project, which is not built",
                        name_of(reference)
                    ));
                } else if let Some(path) = all_paths.get(&reference.id) {
                    self.file(phase, path, slice);
                }
            }
        }
    }

    /// What Xcode makes of a product after it is linked, or for an archive.
    fn product_settings(&mut self, settings: &ResolvedSettings) {
        let kind = settings.text("MACH_O_TYPE");
        let is_library = self.project.is_library(self.target);
        let is_static_library = self.project.is_static_library(self.target);
        if is_library && !is_static_library {
            // A framework can have static code. That of a library is another product.
            let can_be_static = self.project.is_framework(self.target);
            if kind != "mh_dylib" && !(kind == "staticlib" && can_be_static) {
                self.error(&format!("MACH_O_TYPE = {kind} is not supported here"));
            }
        } else if let Some(product) = settings.non_empty("PRODUCT_TYPE") {
            let defaults = crate::settings::defaults(product);
            if !defaults.contains(&("MACH_O_TYPE", kind)) {
                self.warn(&format!("MACH_O_TYPE = {kind} is not applied"));
            }
        }
        if !matches!(kind, "mh_execute" | "mh_bundle" | "mh_dylib") {
            return;
        }
        if settings.text("DEBUG_INFORMATION_FORMAT") == "dwarf-with-dsym"
            && settings.is_yes("GCC_GENERATE_DEBUGGING_SYMBOLS")
        {
            self.warn("no .dSYM file is made");
        }
        if settings.text("ACTION") != "install" || kind == "mh_bundle" {
            return;
        }
        if settings.text("STRIP_INSTALLED_PRODUCT") != "NO" {
            self.warn("the program in the archive keeps its symbols");
        }
        if is_library {
            if !settings.is_yes("SKIP_INSTALL") {
                self.warn("SKIP_INSTALL = NO is not applied: the archive has only the app");
            }
            return;
        }
        if settings.is_yes("SKIP_INSTALL") {
            self.warn("SKIP_INSTALL = YES is not applied: the archive has the app");
        }
        let place = settings.text("INSTALL_PATH");
        if !matches!(place, "" | "/Applications") {
            self.warn(&format!(
                "INSTALL_PATH = {place} is not applied: the archive has the app in Applications"
            ));
        }
    }

    /// A file that the target links or copies, with the path that the project writes: its
    /// ending says what the build does with it.
    fn file(&mut self, phase: &PbxObject, path: &Path, slice: Option<(&str, &str, bool)>) {
        let is_linked = phase.isa == "PBXFrameworksBuildPhase";
        let extension = path.extension().and_then(|it| it.to_str()).unwrap_or("");
        if extension == "xcframework" && phase.isa != "PBXResourcesBuildPhase" {
            let Some((platform, arch, simulator)) = slice else {
                return;
            };
            if let Err(why) = crate::xcframework::select(&on_disk(path), platform, arch, simulator)
            {
                self.error(&why);
            }
        } else if is_linked && !matches!(extension, "framework" | "tbd" | "a" | "dylib" | "o") {
            self.warn(&format!("{} cannot be linked", path.display()));
        }
    }

    /// A product of another target of the project.
    fn product(&mut self, made_by: &PbxObject, how: Use) {
        let name = made_by.string("name").unwrap_or_default();
        if self.project.is_library(&name) {
            return;
        }
        let kind = kind_name(&made_by.string("productType").unwrap_or_default());
        // The app looks for the resources in a bundle. The app of Xcode does not have what
        // it only depends on.
        if how == Use::Contains && kind == "bundle" {
            self.error(&format!("the {kind} '{name}' cannot be built yet"));
        } else if self.project.builds_dependency(self.target, &name) {
            self.warn(&format!(
                "the {kind} '{name}' is only compiled: the tests run without it"
            ));
        } else {
            self.warn(&format!("the {kind} '{name}' is left out"));
        }
    }

    fn dependencies(&mut self) {
        let project = self.project;
        for dependency in project.dependencies(self.target) {
            if let Some(id) = dependency.string("target") {
                let Some(target) = project.object(&id) else {
                    continue;
                };
                let name = target.string("name").unwrap_or_default();
                match target.isa.as_str() {
                    "PBXNativeTarget" => {
                        // One that a phase names has its message already.
                        let quoted = format!("'{name}'");
                        let mut errors = self.out.errors.iter();
                        if !errors.any(|message| message.contains(&quoted)) {
                            self.product(target, Use::DependsOn);
                        }
                    }
                    // Its scripts can make code or resources of the app.
                    "PBXAggregateTarget" => {
                        self.error(&format!(
                            "the aggregate target '{name}' cannot be built yet"
                        ));
                    }
                    _ => self.error(&format!(
                        "the target '{name}' of an external build system cannot be built yet"
                    )),
                }
            } else if let Some(product) = dependency
                .string("productRef")
                .and_then(|id| project.object(&id)?.string("productName"))
            {
                if let Some(plugin) = product.strip_prefix("plugin:") {
                    self.warn(&format!("the package plug-in '{plugin}' does not run"));
                }
            } else {
                let proxy = dependency
                    .string("targetProxy")
                    .and_then(|id| project.object(&id)?.string("remoteInfo"));
                let name = dependency.string("name").or(proxy).unwrap_or_default();
                self.warn(&format!(
                    "the target '{name}' of another project is not built"
                ));
            }
        }
    }

    /// The files of the target that a build rule of the project takes. The rule makes
    /// code or resources from them.
    fn build_rules(&mut self, base_dir: &Path) {
        let project = self.project;
        let rules: Vec<&PbxObject> = project.target(self.target).map_or_else(Vec::new, |target| {
            let ids = target.ids("buildRules").into_iter();
            ids.filter_map(|id| project.object(id)).collect()
        });
        if rules.is_empty() {
            return;
        }
        let sources = project.resolve_sources(base_dir, self.target);
        let resources = project.resolve_resources(base_dir, self.target);
        let files = sources
            .into_iter()
            .map(|source| (source.path, source.file_type))
            .chain(resources.into_iter().map(|resource| {
                let file_type = filetype::type_of(&resource.source).to_string();
                (resource.source, file_type)
            }));
        for (path, file_type) in files {
            let is_taken = |rule: &&PbxObject| {
                let rule_type = rule.string("fileType").unwrap_or_default();
                if rule_type != "pattern.proxy" {
                    // `sourcecode.c` also takes `sourcecode.c.objc`.
                    let rest = file_type.strip_prefix(&rule_type);
                    return rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'));
                }
                let patterns = rule.string("filePatterns").unwrap_or_default();
                let path = path.to_string_lossy();
                let mut patterns = patterns.split_whitespace();
                patterns.any(|pattern| is_path_like(pattern, &path))
            };
            if rules.iter().any(is_taken) {
                self.error(&format!(
                    "{}: the build rule of the project for this file cannot run yet",
                    path.display()
                ));
            }
        }
    }
}

fn is_public_header(file: &PbxObject) -> bool {
    let attributes = settings_of(file, "ATTRIBUTES");
    attributes
        .iter()
        .any(|it| it == "Public" || it == "Private")
}

fn name_of(reference: &PbxObject) -> String {
    let name = reference
        .string("name")
        .or_else(|| reference.string("path"));
    name.unwrap_or_default()
}

fn names_of(files: &[(&PbxObject, &PbxObject)]) -> String {
    let names: Vec<String> = files.iter().map(|(_, it)| name_of(it)).collect();
    names.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// What is left out of the target `App`, which has these phases and other fields.
    fn left_out(fields: &str, objects: &str) -> LeftOut {
        let project = project(fields, objects);
        let settings = ResolvedSettings {
            target: "App".to_string(),
            ..Default::default()
        };
        of_target(
            &project,
            Path::new("/p"),
            &settings,
            Some(("ios", "arm64", false)),
        )
    }

    /// The target `App` can use the target `Part` with the product `P2`.
    fn project(fields: &str, objects: &str) -> PbxProject {
        let text = format!(
            "{{ objects = {{
                A1 = {{isa = PBXProject; mainGroup = G1; targets = (T1, T2); }};
                G1 = {{isa = PBXGroup; children = (F1, F2, P2); sourceTree = \"<group>\"; }};
                F1 = {{isa = PBXFileReference; path = a.foo; sourceTree = \"<group>\"; }};
                F2 = {{isa = PBXFileReference; path = main.m; sourceTree = \"<group>\"; }};
                P2 = {{isa = PBXFileReference; path = Part.x; sourceTree = BUILT_PRODUCTS_DIR; }};
                B1 = {{isa = PBXBuildFile; fileRef = F1; }};
                B2 = {{isa = PBXBuildFile; fileRef = P2; }};
                B3 = {{isa = PBXBuildFile; fileRef = F2; }};
                D1 = {{isa = PBXTargetDependency; target = T2; }};
                T1 = {{isa = PBXNativeTarget; name = App; {fields}
                      productType = \"com.apple.product-type.application\"; }};
                {objects}
            }}; rootObject = A1; }}"
        );
        PbxProject::parse(text.as_bytes()).expect("parses")
    }

    fn part(kind: &str) -> String {
        format!(
            "T2 = {{isa = PBXNativeTarget; name = Part; productReference = P2;
                   productType = \"com.apple.product-type.{kind}\"; }};
             C1 = {{isa = PBXCopyFilesBuildPhase; dstSubfolderSpec = 13; files = (B2); }};"
        )
    }

    fn errors(messages: &[&str]) -> LeftOut {
        LeftOut {
            errors: messages.iter().map(|it| it.to_string()).collect(),
            warnings: Vec::new(),
        }
    }

    fn warnings(messages: &[&str]) -> LeftOut {
        LeftOut {
            errors: Vec::new(),
            warnings: messages.iter().map(|it| it.to_string()).collect(),
        }
    }

    #[test]
    fn a_product_that_the_app_needs_stops_the_build() {
        let depends = "dependencies = (D1);";
        let has = "buildPhases = (C1); dependencies = (D1);";
        assert_eq!(
            left_out(has, &part("bundle")),
            errors(&["the bundle 'Part' cannot be built yet (in target 'App')"])
        );
        // The app of Xcode does not have it either.
        assert_eq!(
            left_out(depends, &part("bundle")),
            warnings(&["the bundle 'Part' is left out (in target 'App')"])
        );
    }

    #[test]
    fn an_app_works_without_its_extensions() {
        for (kind, name) in [
            ("app-extension", "app extension"),
            ("extensionkit-extension", "app extension"),
            ("application.watchapp2", "watch app"),
            ("application.on-demand-install-capable", "app clip"),
        ] {
            assert_eq!(
                left_out("buildPhases = (C1); dependencies = (D1);", &part(kind)),
                warnings(&[&format!("the {name} 'Part' is left out (in target 'App')")])
            );
        }
    }

    #[test]
    fn what_xcode_makes_after_the_link_is_named() {
        let project = project("", "");
        let warnings_with = |all: &[(&str, &str)]| {
            let program = [("MACH_O_TYPE", "mh_execute")];
            let all = program.iter().chain(all);
            let settings = ResolvedSettings {
                target: "App".to_string(),
                settings: all.map(|(k, v)| (k.to_string(), v.to_string())).collect(),
                ..Default::default()
            };
            of_target(&project, Path::new("/p"), &settings, None)
        };
        let symbols = [
            ("DEBUG_INFORMATION_FORMAT", "dwarf-with-dsym"),
            ("GCC_GENERATE_DEBUGGING_SYMBOLS", "YES"),
        ];
        assert_eq!(
            warnings_with(&symbols),
            warnings(&["no .dSYM file is made (in target 'App')"])
        );
        assert_eq!(warnings_with(&symbols[..1]), LeftOut::default());
        let bundle = [symbols[0], symbols[1], ("MACH_O_TYPE", "mh_bundle")];
        assert_eq!(warnings_with(&bundle), warnings_with(&symbols));
        let app = ("PRODUCT_TYPE", "com.apple.product-type.application");
        assert_eq!(warnings_with(&[app]), LeftOut::default());
        assert_eq!(
            warnings_with(&[app, ("MACH_O_TYPE", "mh_dylib")]),
            warnings(&["MACH_O_TYPE = mh_dylib is not applied (in target 'App')"])
        );
        let library = [symbols[0], symbols[1], ("MACH_O_TYPE", "staticlib")];
        assert_eq!(warnings_with(&library), LeftOut::default());
        assert_eq!(
            warnings_with(&[
                ("SKIP_INSTALL", "YES"),
                ("INSTALL_PATH", "/Other"),
                ("STRIP_INSTALLED_PRODUCT", "YES"),
            ]),
            LeftOut::default()
        );
        assert_eq!(
            warnings_with(&[
                ("ACTION", "install"),
                ("SKIP_INSTALL", "YES"),
                ("INSTALL_PATH", "/Other"),
            ]),
            warnings(&[
                "the program in the archive keeps its symbols (in target 'App')",
                "SKIP_INSTALL = YES is not applied: the archive has the app (in target 'App')",
                "INSTALL_PATH = /Other is not applied: the archive has the app in Applications \
                 (in target 'App')",
            ])
        );
        assert_eq!(
            warnings_with(&[
                ("ACTION", "install"),
                ("INSTALL_PATH", "/Applications"),
                ("STRIP_INSTALLED_PRODUCT", "NO"),
            ]),
            LeftOut::default()
        );
    }

    #[test]
    fn an_on_demand_resource_is_named() {
        let found = left_out(
            "buildPhases = (R1);",
            "R1 = {isa = PBXResourcesBuildPhase; files = (B4, B3); };
             B4 = {isa = PBXBuildFile; fileRef = F1; settings = {ASSET_TAGS = (level); }; };",
        );
        assert_eq!(
            found,
            warnings(&[
                "on-demand resources are not supported: a.foo is in the app itself, without its \
                 tags (in target 'App')"
            ])
        );
    }

    #[test]
    fn a_library_is_not_left_out() {
        let fields = "buildPhases = (C1); dependencies = (D1);";
        for kind in [
            "library.static",
            "library.dynamic",
            "framework",
            "framework.static",
        ] {
            let library = part(kind);
            assert_eq!(left_out(fields, &library), LeftOut::default(), "{kind}");
            assert_eq!(
                project(fields, &library).build_order("App"),
                ["Part", "App"],
                "{kind}"
            );
        }
        // Nothing of an extension is linked into the app.
        let extension = part("app-extension");
        assert_eq!(project(fields, &extension).build_order("App"), ["App"]);
    }

    #[test]
    fn a_dependency_for_another_platform_does_not_count() {
        let objects = format!(
            "{} D2 = {{isa = PBXTargetDependency; target = T2; platformFilter = maccatalyst; }};",
            part("bundle")
        );
        assert_eq!(
            left_out("dependencies = (D2);", &objects),
            LeftOut::default()
        );
    }

    #[test]
    fn dependencies_that_are_not_targets_of_the_project_are_named() {
        let found = left_out(
            "dependencies = (D2, D3, D4);",
            "T3 = {isa = PBXAggregateTarget; name = Generate; };
             D2 = {isa = PBXTargetDependency; target = T3; };
             D3 = {isa = PBXTargetDependency; name = SubKit; targetProxy = X1; };
             X1 = {isa = PBXContainerItemProxy; remoteInfo = SubKit; };
             D4 = {isa = PBXTargetDependency; productRef = R1; };
             R1 = {isa = XCSwiftPackageProductDependency; productName = \"plugin:Lint\"; };",
        );
        assert_eq!(
            found,
            LeftOut {
                errors: vec![
                    "the aggregate target 'Generate' cannot be built yet (in target 'App')"
                        .to_string()
                ],
                warnings: vec![
                    "the target 'SubKit' of another project is not built (in target 'App')"
                        .to_string(),
                    "the package plug-in 'Lint' does not run (in target 'App')".to_string(),
                ],
            }
        );
    }

    #[test]
    fn a_product_of_another_project_stops_the_build() {
        assert_eq!(
            left_out(
                "buildPhases = (L1);",
                "L1 = {isa = PBXFrameworksBuildPhase; files = (B4); };
                 B4 = {isa = PBXBuildFile; fileRef = P3; };
                 P3 = {isa = PBXReferenceProxy; path = libSub.a; };"
            ),
            errors(&[
                "libSub.a is a product of another project, which is not built (in target 'App')"
            ])
        );
    }

    #[test]
    fn a_file_of_a_build_rule_stops_the_build() {
        let of_rule = |rule: &str, file: &str| {
            left_out(
                "buildPhases = (S1); buildRules = (R1);",
                &format!(
                    "R1 = {{isa = PBXBuildRule; {rule} }};
                     S1 = {{isa = PBXSourcesBuildPhase; files = ({file}); }};"
                ),
            )
        };
        let foo = "fileType = pattern.proxy; filePatterns = \"*.bar *.foo\";";
        assert_eq!(
            of_rule(foo, "B1"),
            errors(&[
                "/p/a.foo: the build rule of the project for this file cannot run yet \
                 (in target 'App')"
            ])
        );
        assert_eq!(of_rule(foo, "B3"), LeftOut::default());
        assert_eq!(of_rule("fileType = sourcecode.c;", "B3").errors.len(), 1);
        assert_eq!(
            of_rule("fileType = sourcecode.cpp;", "B3"),
            LeftOut::default()
        );
    }

    #[test]
    fn phases_that_do_not_run_are_named() {
        let found = left_out(
            "buildPhases = (H1, Z1, C2);",
            "H1 = {isa = PBXHeadersBuildPhase; files = (B1, B4); };
             B4 = {isa = PBXBuildFile; fileRef = F2; settings = {ATTRIBUTES = (Public); }; };
             Z1 = {isa = PBXRezBuildPhase; files = (B1); };
             C2 = {isa = PBXCopyFilesBuildPhase; dstSubfolderSpec = 0; files = (B1); };",
        );
        assert_eq!(
            found,
            warnings(&[
                "public headers are not copied: main.m (in target 'App')",
                "a build phase of type PBXRezBuildPhase does not run: a.foo is left out \
                 (in target 'App')",
                "a Copy Files phase has no destination: a.foo is not copied (in target 'App')",
            ])
        );
    }

    #[test]
    fn a_file_that_cannot_be_linked_is_named() {
        let found = left_out(
            "buildPhases = (L1);",
            "L1 = {isa = PBXFrameworksBuildPhase; files = (B1); };",
        );
        assert_eq!(
            found,
            warnings(&["/p/a.foo cannot be linked (in target 'App')"])
        );
    }

    #[test]
    fn what_a_framework_cannot_be_is_an_error() {
        let project_of = |kind| project("", &part(kind));
        let project = project_of("framework");
        let of_kind = |project: &PbxProject, settings: &[(&str, &str)]| {
            let settings = settings.iter();
            let settings = ResolvedSettings {
                target: "Part".to_string(),
                settings: settings
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
                ..Default::default()
            };
            of_target(project, Path::new("/p"), &settings, None)
        };
        let of = |settings: &[(&str, &str)]| of_kind(&project, settings);
        let is_static = [("MACH_O_TYPE", "staticlib")];
        assert_eq!(of(&is_static), LeftOut::default());
        assert_eq!(
            of_kind(&project_of("library.dynamic"), &is_static),
            errors(&["MACH_O_TYPE = staticlib is not supported here (in target 'Part')"])
        );
        assert_eq!(
            of(&[("MACH_O_TYPE", "mh_object")]),
            errors(&["MACH_O_TYPE = mh_object is not supported here (in target 'Part')"])
        );
        let archive = [("MACH_O_TYPE", "mh_dylib"), ("ACTION", "install")];
        assert_eq!(
            of(&archive),
            warnings(&[
                "the program in the archive keeps its symbols (in target 'Part')",
                "SKIP_INSTALL = NO is not applied: the archive has only the app \
                 (in target 'Part')",
            ])
        );
    }

    #[test]
    fn only_some_products_are_built_on_their_own() {
        let refused = |kind: &str| refusal(&project("", &part(kind)), "Part");
        for kind in [
            "application",
            "tool",
            "bundle.unit-test",
            "framework",
            "library.dynamic",
        ] {
            assert_eq!(refused(kind), None);
        }
        assert_eq!(
            refused("app-extension").as_deref(),
            Some("'Part' is an app extension, which cannot be built yet")
        );
        assert_eq!(
            refused("metal-library").as_deref(),
            Some(
                "'Part' is a product of type com.apple.product-type.metal-library, which \
                 cannot be built yet"
            )
        );
        assert!(refused("library.static").is_some_and(|it| it.contains("that links it")));
    }

    #[test]
    fn the_app_of_a_test_target_is_compiled_for_its_module() {
        let text = "{ objects = {
            A1 = {isa = PBXProject; mainGroup = G1; targets = (T1, T2); };
            G1 = {isa = PBXGroup; children = (); sourceTree = \"<group>\"; };
            D1 = {isa = PBXTargetDependency; target = T2; };
            T1 = {isa = PBXNativeTarget; name = Tests; dependencies = (D1);
                  productType = \"com.apple.product-type.bundle.unit-test\"; };
            T2 = {isa = PBXNativeTarget; name = App;
                  productType = \"com.apple.product-type.application\"; };
        }; rootObject = A1; }";
        let project = PbxProject::parse(text.as_bytes()).expect("parses");
        assert_eq!(project.build_order("Tests"), ["App", "Tests"]);
        let settings = ResolvedSettings {
            target: "Tests".to_string(),
            ..Default::default()
        };
        assert_eq!(
            of_target(&project, &PathBuf::new(), &settings, None),
            warnings(&[
                "the app 'App' is only compiled: the tests run without it (in target 'Tests')"
            ])
        );
    }
}
