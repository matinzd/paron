#!/usr/bin/env python3
"""Record the schemas of App Intents, such as `.photos.openAsset`, on a Mac with Xcode.

The result is crates/paron/src/app_intents/schemas.txt. The macros of Paron and its description of App
Intents both read it. Run this again for a new version of Xcode.

Everything is from the public interface of the SDK and from the output of Apple's tools:
- the interface has the schemas and their names,
- the expansions of Apple's macros have the systems and the protocols of each schema, and the kinds of files
  that a parameter can have,
- the messages of appintentsmetadataprocessor for empty types have the properties and the cases,
- its messages for wrong types have the right type of each property and result,
- its description of right types has the Spotlight attribute of each property, and the trait of an intent.
"""

import json
import pathlib
import re
import subprocess
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
IOS = "27.0"
# The Swift types that have another name in the messages.
TYPES = {
    "Codable<Swift.Duration>": "Duration",
    "File": "IntentFile",
    "GeoToolbox.PlaceDescriptorEntity": "PlaceDescriptor",
    "LinkPresentation.LinkMetadataEntity": "LinkMetadata",
    "Person": "IntentPerson",
    "RecurrenceRule": "Calendar.RecurrenceRule",
}
# The parameter that a type with these protocols has in any case, and its type.
GIVEN = {
    "OpenIntent": ("target", "Thing"),
    "DeleteIntent": ("entities", "[Thing]"),
    "ShowInAppSearchResultsIntent": ("criteria", "StringSearchCriteria"),
}


def run(*command):
    return subprocess.run(command, capture_output=True, text=True).stdout.strip()


SDK = run("xcrun", "--sdk", "iphonesimulator", "--show-sdk-path")
TOOLCHAIN = run("xcode-select", "-p") + "/Toolchains/XcodeDefault.xctoolchain"
TARGET = ["-target", f"arm64-apple-ios{IOS}-simulator", "-sdk", SDK, "-module-name", "m", "-parse-as-library"]


def schemas():
    """The kind, the domain, the member and the name of each schema, such as
    `Intent`, `photos`, `openAsset`, `OpenPhotoAssetIntent`."""
    frameworks = pathlib.Path(SDK, "System/Library/Frameworks")
    module = frameworks / "AppIntents.framework/Modules/AppIntents.swiftmodule"
    text = (module / "arm64-apple-ios-simulator.swiftinterface").read_text()
    domains = {
        (domain, kind): name
        for name, domain, kind in re.findall(
            r"public static var (\w+): some AppIntents::AppSchema\.AppIntents::(\w+)(Intent|Entity|Enum) \{", text
        )
    }
    found = []
    for domain, kind, body in re.findall(
        r"\nextension AppIntents::AppSchema\.AppIntents::(\w+?)(Intent|Entity|Enum) \{\n(.*?)\n\}", text, re.S
    ):
        members = r"public var `?(\w+)`?: some AppIntents::AppSchema\w+ \{\s*get \{\s*AppSchema\.\w+\(\"(\w+)\"\)"
        found += [(kind, domains[domain, kind], member, name) for member, name in re.findall(members, body)]
    # The domains, such as `.photos`, are made in the same way.
    made = re.findall(r'AppSchema\.(?:Intent|Entity|Enum)\("', text)
    assert len(found) + len(domains) == len(made)
    return found


class Schema:
    def __init__(self, number, kind, domain, member, name):
        self.type, self.kind, self.name = f"T{number}", kind, name
        self.schema = f"{domain}.{member}"
        self.availability, self.protocols = "", []
        # The Swift type of each parameter or property and of the result, and the names of the cases.
        self.types, self.result, self.cases = {}, None, []
        # The same types in the names of Apple's messages, when they say them.
        self.wanted, self.wanted_result = {}, None
        # The kinds of files of a parameter, such as `image`.
        self.files = {}
        # What the description says about a property or a parameter.
        self.about = {}

    def given(self):
        return dict(GIVEN[it] for it in self.protocols if it in GIVEN)

    def code(self):
        """A type with this schema, and with the properties that are known by now."""
        head = f"@App{self.kind}(schema: .{self.schema})"
        if self.kind == "Enum":
            cases = self.cases or ["other"]
            titles = ", ".join(f'.{it}: "{it}"' for it in cases)
            return (
                f"{head} enum {self.type}: String {{ case {', '.join(f'`{it}`' for it in cases)}\n"
                f"static let caseDisplayRepresentations: [{self.type}: DisplayRepresentation] = [{titles}] }}"
            )
        if self.kind == "Intent":
            files = "(supportedContentTypes: [.movie, .image, .audio, .item, .pdf, .text])"
            own = ""
            for name, its_type in self.types.items():
                own += f"\n@Parameter{files if 'IntentFile' in its_type else ''} var {name}: {its_type}"
            if "criteria" in self.given():
                own += "\nstatic var searchScopes: [StringSearchScope] = [.general]"
            if self.schema == "assistant.activate":
                own += "\nstatic let supportedModes: IntentModes = .foreground"
            result = "some IntentResult { .result() }"
            if self.result:
                result = f"some ReturnsValue<{self.result}> {{ let x: {self.result}? = nil; return .result(value: x!) }}"
            return f"{head} struct {self.type} {{\n{own}\nfunc perform() async throws -> {result} }}"
        own = "\n".join(f"var {name}: {its_type}" for name, its_type in self.types.items())
        identifier, more, query = "let id: String", "", "EntityStringQuery"
        find = "".join(
            f"func entities({it}) async throws -> [{self.type}] {{ [] }}\n"
            for it in (f"for identifiers: [{self.type}.ID]", "matching string: String")
        )
        if "FileEntity" in self.protocols:
            identifier = "let id: FileEntityIdentifier"
            more = "static let supportedContentTypes: [UTType] = [.text]"
        if "UniqueAppEntity" in self.protocols:
            identifier, query = "", "UniqueAppEntityQuery"
            find = f"func uniqueEntity() async throws -> {self.type} {{ fatalError() }}"
        return (
            f"{head} struct {self.type} {{\n{identifier}\n{more}\n{own}\n"
            f"static let defaultQuery = Q{self.type}()\n"
            'var displayRepresentation: DisplayRepresentation { DisplayRepresentation(title: "x") } }\n'
            f"struct Q{self.type}: {query} {{ {find} }}"
        )

    def row(self):
        parts = []
        for it in sorted([*self.types, *self.cases]):
            files = f"({self.files[it]})" if it in self.files else ""
            wanted = f":{self.wanted[it]}" if it in self.wanted else ""
            parts.append(it + files + wanted + (f"={self.about[it]}" if it in self.about else ""))
        row = [self.kind.lower(), self.schema, self.name, *self.protocols]
        result = ["->", self.wanted_result] if self.wanted_result else []
        return " ".join(row + ([":", *parts] if parts else []) + result)


def expansions(file):
    command = ["xcrun", "swiftc", *TARGET, "-typecheck", "-Xfrontend", "-dump-macro-expansions", str(file)]
    # The types miss what their protocols need, so this ends with errors.
    dump = subprocess.run(command, capture_output=True, text=True)
    return dump.stdout + dump.stderr


def read_expansions(all_schemas, folder):
    """The systems and the protocols of each schema, from what Apple's macros make."""
    file = folder / "empty.swift"
    types = [f"@App{it.kind}(schema: .{it.schema}) struct {it.type} {{}}" for it in all_schemas]
    file.write_text("\n".join(["import AppIntents", *types]))
    by_type = {it.type: it for it in all_schemas}
    for body in re.findall(r"\n@__swiftmacro_1m\S*fMe_\.swift\n-+\n(.*?)\n-{30}", "\n" + expansions(file), re.S):
        one = by_type[re.search(r"extension (T\d+):", body)[1]]
        one.availability = body.split("extension", 1)[0].strip()
        protocols = re.findall(r"extension T\d+: (\w+) \{", body)
        # The first two are the ones of each schema, such as AssistantSchemaIntent and AppIntent. The
        # macros write the others in another order each time.
        one.protocols = sorted(protocols[2:])
    assert all(it.availability for it in all_schemas)


def read_files(intents, folder):
    """The kinds of files of each parameter, from the attributes that Apple's macros make."""
    names = {f"{one.type}_{at}": (one, it) for one in intents for at, it in enumerate(one.types)}
    file = folder / "files.swift"
    # Each parameter is in a type of its own, whose name is in the dump.
    types = [f"@AppIntent(schema: .{one.schema}) struct {type} {{ var {it}: Int }}" for type, (one, it) in names.items()]
    file.write_text("\n".join(["import AppIntents", *types]))
    for type, attribute in re.findall(r"\n@__swiftmacro_1m\d+?(T\d+_\d+)V\S+\.swift\n-+\n(.*)", "\n" + expansions(file)):
        one, it = names.pop(type)
        if files := re.fullmatch(r"@Parameter\(supportedContentTypes: \[(.*)\]\)", attribute):
            one.files[it] = files[1].replace(".", "").replace(" ", "")
        else:
            assert attribute == "@Parameter()", attribute
    assert not names


def process(code, folder):
    """The messages of appintentsmetadataprocessor for the code, and its description."""
    source, values = folder / "m.swift", folder / "m.swiftconstvalues"
    protocols = folder / "protocols"
    list_of_protocols = TOOLCHAIN + "/usr/share/swift/SwiftConstantValues/AppIntents.json"
    run("plutil", "-extract", "constValueProtocols", "json", "-o", str(protocols), list_of_protocols)
    source.write_text(code)
    subprocess.run(
        ["xcrun", "swiftc", *TARGET, "-suppress-warnings", "-emit-const-values", "-Xfrontend",
         "-const-gather-protocols-file", "-Xfrontend", str(protocols), "-c", str(source), "-o", str(folder / "m.o")],
        cwd=folder, check=True,
    )  # fmt: skip
    (folder / "sources").write_text(f"{source}\n")
    (folder / "values").write_text(f"{values}\n")
    tool = subprocess.run(
        ["xcrun", "appintentsmetadataprocessor", "--output", str(folder), "--toolchain-dir", TOOLCHAIN,
         "--module-name", "m", "--sdk-root", SDK, "--xcode-version", "27B52", "--platform-family", "iOS",
         "--deployment-target", IOS, "--target-triple", f"arm64-apple-ios{IOS}-simulator", "--source-file-list",
         str(folder / "sources"), "--swift-const-vals-list", str(folder / "values"), "--compile-time-extraction",
         "--deployment-aware-processing", "--no-app-shortcuts-localization", "--force"],
        capture_output=True, text=True,
    )  # fmt: skip
    description = folder / "Metadata.appintents/extract.actionsdata"
    return tool.stdout + tool.stderr, json.loads(description.read_text()) if description.exists() else None


def swift_type(text, types, unions):
    """The Swift type for what a message says, such as `an array of @AppEntity(schema: .mail.draft)`."""
    for start, before, after in (("an array of ", "[", "]"), ("a set of ", "Set<", ">")):
        if text.startswith(start):
            return before + swift_type(text.removeprefix(start), types, unions) + after
    if text.startswith("a @UnionValue"):
        parts = re.split(r", or | or |, ", text.split(" the types ")[1])
        cases = [f"c{number}({swift_type(it, types, unions)})" for number, it in enumerate(parts)]
        return unions.setdefault(f"case {', '.join(cases)}", f"Union{len(unions)}")
    if schema := re.fullmatch(r"@App(Entity|Enum)\(schema: \.([\w.]+)\)", text):
        return types[schema[2] + schema[1]]
    return TYPES.get(text, text)


def short(text):
    """What a message says about a type, in the form of the table, such as `[mail.draft]`."""
    for start, before, after in (("an array of ", "[", "]"), ("a set of ", "Set<", ">")):
        if text.startswith(start):
            return before + short(text.removeprefix(start)) + after
    if text.startswith("a @UnionValue"):
        return "|".join(map(short, re.split(r", or | or |, ", text.split(" the types ")[1])))
    schema = re.fullmatch(r"@App(?:Entity|Enum)\(schema: \.([\w.]+)\)", text)
    return schema[1] if schema else text


def solve(some, types, code, folder):
    """Correct the types of the properties and of the results until Apple's tool takes them all."""
    unions, by_name = {}, {it.schema + it.kind: it for it in some}
    while True:
        made = "\n".join(f"@UnionValue enum {name} {{ {cases} }}" for cases, name in unions.items())
        messages, description = process(code(some, made), folder)
        if description:
            return description
        before = [(dict(it.types), it.result) for it in some]
        about = r"AppSchema(\w+) '([\w.]+)' requires "
        for kind, schema, name, wanted in re.findall(about + r"type of \w+ '(\w+)' to be (.*)", messages):
            one = by_name[schema + kind]
            if wanted == "optional":
                one.types[name] += "?"
                continue
            one.wanted[name] = short(wanted)
            if wanted.startswith("VisualIntelligence."):
                # This module is not in the SDK of the simulator.
                some.remove(one)
                continue
            new = swift_type(wanted, types, unions)
            # The message is about the elements when the type is a list already.
            if one.given().get(name, "").startswith("[") and not new.startswith("["):
                new, one.wanted[name] = f"[{new}]", f"[{one.wanted[name]}]"
            one.types[name] = new + ("?" if one.types[name].endswith("?") else "")
        for kind, schema, wanted in re.findall(about + r"that 'perform\(\)' must return (.*)", messages):
            one = by_name[schema + kind]
            one.result, one.wanted_result = swift_type(wanted, types, unions), short(wanted)
        if before == [(it.types, it.result) for it in some]:
            exit(f"Apple's tool does not take the types:\n{messages}")


def main():
    all_schemas = [Schema(number, *it) for number, it in enumerate(schemas())]
    by_name = {it.schema + it.kind: it for it in all_schemas}
    head = f"""
import AppIntents
import GeoToolbox
import LinkPresentation
import UniformTypeIdentifiers
struct Thing: AppEntity {{
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Thing"
    static let defaultQuery = Things()
    let id: String
    var displayRepresentation: DisplayRepresentation {{ DisplayRepresentation(title: "x") }}
}}
struct Things: EntityQuery {{ func entities(for identifiers: [String]) async throws -> [Thing] {{ [] }} }}
"""

    def code(some, more=""):
        return "\n".join([head, more, *(it.code() for it in some)])

    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder).resolve()
        read_expansions(all_schemas, folder)
        for it in all_schemas:
            it.types = it.given()
        messages, _ = process(code(all_schemas), folder)
        for name, kind, schema in re.findall(r"Missing required \w+ '(\w+)' from AppSchema(\w+) '([\w.]+)'", messages):
            by_name[schema + kind].types[name] = "Thing"
        for name, schema in re.findall(r"is missing case '(\w+)' required by AppSchemaEnum '([\w.]+)'", messages):
            by_name[schema + "Enum"].cases.append(name)
        (folder / "Metadata.appintents").exists() and exit("empty types must be wrong")
        read_files([it for it in all_schemas if it.kind == "Intent"], folder)
        types = {it.schema + it.kind: it.type for it in all_schemas}
        description = solve([*all_schemas], types, code, folder)
        for it in all_schemas:
            for name in it.wanted.keys() & {name for name, its_type in it.types.items() if its_type.endswith("?")}:
                it.wanted[name] += "?"

    def described(kind, one):
        return by_name[one["assistantDefinedSchemas"][0]["publicIdentifier"] + kind].about

    for entity in description["entities"].values():
        if not entity["assistantDefinedSchemas"]:
            continue
        for it in entity["properties"]:
            if key := it.get("spotlightAttributeKey"):
                described("Entity", entity)[it["identifier"]] = key
    for action in description["actions"].values():
        about = described("Intent", action)
        for it in action["parameters"]:
            # The code has no default values.
            if it["capabilities"] == 1:
                about[it["name"]] = "default"
        for trait in action["assistantDefinedSchemaTraits"]:
            [(name, value)] = trait.items()
            target = next(it for it in action["parameters"] if it["name"] == "target")
            assert f'"{value["entityIdentifier"]}"' in json.dumps(target["valueType"])
            about["target"] = name
    lines = [
        "# The schemas of App Intents, made by scripts/record-app-schemas.py. Do not change this file by hand.",
        "#",
        "# The systems of the schemas that follow are in front of them. Each line has the kind, the schema, its",
        "# name for the system, and the protocols that a type gets from it. After a colon are its parameters or",
        "# properties, or the cases that an enum must have. In brackets are the kinds of files that a parameter",
        "# can have, and after the next colon is its type, in the words of Apple's tool. After `=`, a property",
        "# has its attribute for Spotlight, and a parameter has the trait that the intent gets for the entity in",
        "# it, or `default` when it does not need a value. After `->` is the type that an intent gives back.",
    ]
    for availability in dict.fromkeys(it.availability for it in all_schemas):
        lines += ["", availability]
        lines += [it.row() for it in all_schemas if it.availability == availability]
    table = ROOT / "crates/paron/src/app_intents/schemas.txt"
    table.write_text("\n".join(lines) + "\n")
    print(f"{len(all_schemas)} schemas in {table.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
