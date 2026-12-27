//! The code that Xcode writes for the classes of a model.

use std::collections::BTreeSet;

use unicode_normalization::UnicodeNormalization;

use super::archive::class_of;
use super::model::{
    Attribute, AttributeKind, Code, Content, Entity, Model, Property, Relationship, capitalised,
    lineage, module_of,
};

const MANAGED_OBJECT: &str = "NSManagedObject";

/// The class of an entity without its module.
fn class_name(entity: &Entity) -> &str {
    let class = entity.class.as_deref().filter(|it| !it.is_empty());
    let class = class.unwrap_or(MANAGED_OBJECT);
    without_module(class)
}

fn without_module(class: &str) -> &str {
    class.rsplit_once('.').map_or(class, |(_, name)| name)
}

/// The files with the code, by name.
pub(super) fn generate(model: &Model, name: &str, has_identifiable: bool) -> Vec<(String, String)> {
    // An entity without a class gets no code.
    let has_class = |it: &Entity| it.class.as_ref().is_some_and(|it| !it.is_empty());
    let has_code = |it: &&Entity| it.code != Code::Nothing && has_class(it);
    let entities = model.entities.iter().filter(has_code);
    let mut entities: Vec<&Entity> = entities.collect();
    let mut files = Vec::new();
    for entity in &entities {
        let class = class_name(entity);
        let mut add = |ending: &str, code: String| {
            files.push(file(format!("{class}+CoreData{ending}"), &code));
        };
        match (model.is_objective_c, entity.code == Code::Class) {
            (false, has_class) => {
                if has_class {
                    add("Class.swift", swift_class(model, entity));
                }
                add(
                    "Properties.swift",
                    swift_properties(model, entity, has_identifiable),
                );
            }
            (true, has_class) => {
                if has_class {
                    add("Class.h", class_header(model, entity));
                    add("Class.m", class_implementation(class));
                }
                add("Properties.h", properties_header(model, entity));
                add("Properties.m", properties_implementation(entity));
            }
        }
    }
    if entities.is_empty() {
        return files;
    }
    let file_name = format!("{name}+CoreDataModel");
    if model.is_objective_c {
        entities.sort_by_key(|it| class_name(it));
        let imports = entities.iter().map(|entity| {
            let kind = match entity.code {
                Code::Class => "Class",
                _ => "Properties",
            };
            format!("#import \"{}+CoreData{kind}.h\"\n", class_name(entity))
        });
        let imports: String = imports.collect();
        let header = format!("{FRAMEWORKS}\n{imports}\n\n\n\n");
        files.push(file(format!("{file_name}.h"), &header));
        let implementation = format!("#import \"{file_name}.h\"\n\n\n");
        files.push(file(format!("{file_name}.m"), &implementation));
    } else {
        let name = name.nfd().filter(char::is_ascii_alphabetic);
        let name: String = name.collect();
        let code = format!(
            "{SWIFT_IMPORTS}
public typealias {name}FoundationFrameworkSet = NSSet
public typealias {name}CoreDataFrameworkManagedObject = NSManagedObject


"
        );
        files.push(file(format!("{file_name}.swift"), &code));
    }
    files
}

fn file(name: String, code: &str) -> (String, String) {
    let code = format!(
        "//
//  {name}
//
//
//  This file was automatically generated and should not be edited.
//

{code}"
    );
    (name, code)
}

const SWIFT_IMPORTS: &str = "public import Foundation\npublic import CoreData\n";
const FRAMEWORKS: &str = "#import <Foundation/Foundation.h>\n#import <CoreData/CoreData.h>\n";

fn parent_class<'a>(model: &'a Model, entity: &Entity) -> &'a str {
    let parent = entity.parent.map(|index| &model.entities[index]);
    parent.map_or(MANAGED_OBJECT, class_name)
}

fn swift_class(model: &Model, entity: &Entity) -> String {
    let class = class_name(entity);
    let parent = parent_class(model, entity);
    // A class with a module in its name is not known to Objective-C by its name alone.
    let attribute = if entity.class.as_deref() == Some(class) {
        format!("@objc({class})")
    } else {
        String::new()
    };
    format!(
        "{SWIFT_IMPORTS}
public typealias {class}CoreDataClassSet = NSSet

{attribute}
public class {class}: {parent} {{

}}
"
    )
}

fn relationships(entity: &Entity) -> impl Iterator<Item = (&Property, &Relationship)> {
    entity.properties.iter().filter_map(|it| match &it.content {
        Content::Relationship(relationship) => Some((it, relationship)),
        Content::Attribute(_) => None,
    })
}

/// Xcode's code has the attributes before the relationships.
fn attributes(entity: &Entity) -> impl Iterator<Item = (&Property, &Attribute)> {
    entity.properties.iter().filter_map(|it| match &it.content {
        Content::Attribute(attribute) => Some((it, attribute)),
        Content::Relationship(_) => None,
    })
}

/// The number type of an attribute in Swift and in Objective-C, when the code has one for it.
fn scalar(attribute: &Attribute) -> Option<(&'static str, &'static str)> {
    let types = match attribute.kind {
        AttributeKind::Integer16 => ("Int16", "int16_t"),
        AttributeKind::Integer32 => ("Int32", "int32_t"),
        AttributeKind::Integer64 => ("Int64", "int64_t"),
        AttributeKind::Double => ("Double", "double"),
        AttributeKind::Float => ("Float", "float"),
        AttributeKind::Boolean => ("Bool", "BOOL"),
        // Only when the author asks for it.
        AttributeKind::Date if attribute.is_scalar == Some(true) => {
            return Some(("TimeInterval", "NSTimeInterval"));
        }
        _ => return None,
    };
    (attribute.is_scalar != Some(false)).then_some(types)
}

/// The class of an attribute in Objective-C.
fn object_class(attribute: &Attribute) -> &str {
    let custom = custom_class(attribute).map(without_module);
    class_of(attribute.kind).or(custom).unwrap_or("NSObject")
}

/// The class that the author chose. The code has it only for a type without a class of its own.
fn custom_class(attribute: &Attribute) -> Option<&str> {
    let class = attribute.class.as_deref();
    class.filter(|_| class_of(attribute.kind).is_none())
}

fn swift_type(attribute: &Attribute) -> String {
    if let Some((swift, _)) = scalar(attribute) {
        return swift.to_string();
    }
    let class = match attribute.kind {
        AttributeKind::String => "String",
        AttributeKind::Date => "Date",
        AttributeKind::Binary => "Data",
        AttributeKind::Uuid => "UUID",
        AttributeKind::Uri => "URL",
        _ => object_class(attribute),
    };
    format!("{class}?")
}

fn swift_properties(model: &Model, entity: &Entity, has_identifiable: bool) -> String {
    let class = class_name(entity);
    let modules = attributes(entity).filter_map(|(_, it)| module_of(custom_class(it)?));
    let destinations = relationships(entity).map(|(_, it)| &model.entities[it.destination]);
    let modules: BTreeSet<&str> = modules
        .chain(destinations.filter_map(|it| it.module.as_deref()))
        .collect();
    let imports: String = modules.iter().map(|it| format!("import {it}\n")).collect();
    let imports = if imports.is_empty() { "\n" } else { &imports };
    let mut code = format!(
        "{SWIFT_IMPORTS}{imports}
public typealias {class}CoreDataPropertiesSet = NSSet

extension {class} {{

    @nonobjc public class func fetchRequest() -> NSFetchRequest<{class}> {{
        return NSFetchRequest<{class}>(entityName: \"{}\")
    }}

",
        entity.name
    );
    let mut add = |name: &str, kind: &str| {
        code += &format!("    @NSManaged nonisolated public var {name}: {kind}\n");
    };
    for (property, attribute) in attributes(entity) {
        add(&property.name, &swift_type(attribute));
    }
    for (property, relationship) in relationships(entity) {
        let kind = match (relationship.is_to_many, relationship.is_ordered) {
            (true, true) => "NSOrderedSet",
            (true, false) => "NSSet",
            (false, _) => class_name(&model.entities[relationship.destination]),
        };
        add(&property.name, &format!("{kind}?"));
    }
    code += "\n}\n";
    for (property, relationship) in relationships(entity).filter(|it| it.1.is_to_many) {
        let destination = class_name(&model.entities[relationship.destination]);
        let name = &property.name;
        code += &format!(
            "\n// MARK: Generated accessors for {name}\nextension {class} {{\n\n{}}}\n",
            swift_accessors(&capitalised(name), destination, relationship.is_ordered)
        );
    }
    if entity.parent.is_none() && has_identifiable {
        code += &format!("\nextension {class} : Identifiable {{\n\n}}\n");
    }
    code
}

fn swift_accessors(name: &str, class: &str, is_ordered: bool) -> String {
    let set = if is_ordered { "NSOrderedSet" } else { "NSSet" };
    let ordered = [
        (
            format!("insertObject:in{name}AtIndex:"),
            format!("insertInto{name}(_ value: {class}, at idx: Int)"),
        ),
        (
            format!("removeObjectFrom{name}AtIndex:"),
            format!("removeFrom{name}(at idx: Int)"),
        ),
        (
            format!("insert{name}:atIndexes:"),
            format!("insertInto{name}(_ values: [{class}], at indexes: NSIndexSet)"),
        ),
        (
            format!("remove{name}AtIndexes:"),
            format!("removeFrom{name}(at indexes: NSIndexSet)"),
        ),
        (
            format!("replaceObjectIn{name}AtIndex:withObject:"),
            format!("replace{name}(at idx: Int, with value: {class})"),
        ),
        (
            format!("replace{name}AtIndexes:with{name}:"),
            format!("replace{name}(at indexes: NSIndexSet, with values: [{class}])"),
        ),
    ];
    let all = [
        (
            format!("add{name}Object:"),
            format!("addTo{name}(_ value: {class})"),
        ),
        (
            format!("remove{name}Object:"),
            format!("removeFrom{name}(_ value: {class})"),
        ),
        (
            format!("add{name}:"),
            format!("addTo{name}(_ values: {set})"),
        ),
        (
            format!("remove{name}:"),
            format!("removeFrom{name}(_ values: {set})"),
        ),
    ];
    let ordered = ordered.into_iter().filter(|_| is_ordered);
    let functions = ordered.chain(all).map(|(selector, function)| {
        format!("    @objc({selector})\n    @NSManaged nonisolated public func {function}\n\n")
    });
    functions.collect()
}

fn class_header(model: &Model, entity: &Entity) -> String {
    let class = class_name(entity);
    let parent = parent_class(model, entity);
    let imports = match entity.parent.map(|index| model.entities[index].code) {
        None => FRAMEWORKS.to_string(),
        // Its class is in the project.
        Some(Code::Extension) => {
            format!("#import <Foundation/Foundation.h>\n#import \"{parent}.h\"\n")
        }
        Some(_) => {
            format!("#import <Foundation/Foundation.h>\n#import \"{parent}+CoreDataClass.h\"\n")
        }
    };
    let known = lineage(&model.entities, entity).map(class_name);
    let known: Vec<&str> = known.chain([MANAGED_OBJECT]).collect();
    let destinations = relationships(entity)
        .map(|(_, relationship)| class_name(&model.entities[relationship.destination]));
    let values = attributes(entity).filter(|(_, it)| class_of(it.kind).is_none());
    let others: BTreeSet<&str> = destinations
        .chain(values.map(|(_, attribute)| object_class(attribute)))
        .filter(|it| !known.contains(it))
        .collect();
    let others = if others.is_empty() {
        String::new()
    } else {
        let others: Vec<&str> = others.into_iter().collect();
        format!("@class {};\n\n", others.join(", "))
    };
    format!(
        "{imports}
{others}NS_ASSUME_NONNULL_BEGIN

@interface {class} : {parent}

@end

NS_ASSUME_NONNULL_END

#import \"{class}+CoreDataProperties.h\"
"
    )
}

fn class_implementation(class: &str) -> String {
    format!(
        "#import \"{class}+CoreDataClass.h\"

@implementation {class}

@end
"
    )
}

fn properties_header(model: &Model, entity: &Entity) -> String {
    let class = class_name(entity);
    let import = match entity.code {
        Code::Class => format!("{class}+CoreDataClass.h"),
        _ => format!("{class}.h"),
    };
    // Xcode leaves the name for Swift out when other entities have this one as their parent.
    let index = model.entities.iter().position(|it| it.name == entity.name);
    let has_children = model.entities.iter().any(|it| it.parent == index);
    let swift_name = if has_children {
        ""
    } else {
        " NS_SWIFT_NAME(fetchRequest())"
    };
    let mut code = format!(
        "#import \"{import}\"


NS_ASSUME_NONNULL_BEGIN

@interface {class} (CoreDataProperties)

+ (NSFetchRequest<{class} *> *)fetchRequest{swift_name};

"
    );
    for (property, attribute) in attributes(entity) {
        let name = &property.name;
        let declaration = if let Some((_, kind)) = scalar(attribute) {
            format!("(nonatomic) {kind} {name}")
        } else {
            let holds = match attribute.kind {
                AttributeKind::Binary | AttributeKind::Transformable | AttributeKind::Undefined => {
                    "retain"
                }
                _ => "copy",
            };
            let kind = object_class(attribute);
            format!("(nullable, nonatomic, {holds}) {kind} *{name}")
        };
        code += &format!("@property {declaration};\n");
    }
    let mut accessors = Vec::new();
    for (property, relationship) in relationships(entity) {
        let name = &property.name;
        let destination = class_name(&model.entities[relationship.destination]);
        let kind = match (relationship.is_to_many, relationship.is_ordered) {
            (true, true) => format!("NSOrderedSet<{destination} *>"),
            (true, false) => format!("NSSet<{destination} *>"),
            (false, _) => destination.to_string(),
        };
        code += &format!("@property (nullable, nonatomic, retain) {kind} *{name};\n");
        if relationship.is_to_many {
            let name = capitalised(name);
            let is_ordered = relationship.is_ordered;
            accessors.push(objective_c_accessors(&name, destination, &kind, is_ordered));
        }
    }
    code += "\n@end\n";
    if !accessors.is_empty() {
        code += &format!(
            "\n@interface {class} (CoreDataGeneratedAccessors)\n\n{}\n@end\n",
            accessors.join("\n")
        );
    }
    code + "\nNS_ASSUME_NONNULL_END\n"
}

fn objective_c_accessors(name: &str, class: &str, set: &str, is_ordered: bool) -> String {
    let ordered = if is_ordered {
        format!(
            "- (void)insertObject:({class} *)value in{name}AtIndex:(NSUInteger)idx;
- (void)removeObjectFrom{name}AtIndex:(NSUInteger)idx;
- (void)insert{name}:(NSArray<{class} *> *)value atIndexes:(NSIndexSet *)indexes;
- (void)remove{name}AtIndexes:(NSIndexSet *)indexes;
- (void)replaceObjectIn{name}AtIndex:(NSUInteger)idx withObject:({class} *)value;
- (void)replace{name}AtIndexes:(NSIndexSet *)indexes with{name}:(NSArray<{class} *> *)values;
"
        )
    } else {
        String::new()
    };
    format!(
        "{ordered}- (void)add{name}Object:({class} *)value;
- (void)remove{name}Object:({class} *)value;
- (void)add{name}:({set} *)values;
- (void)remove{name}:({set} *)values;
"
    )
}

fn properties_implementation(entity: &Entity) -> String {
    let class = class_name(entity);
    let names = attributes(entity).map(|it| &it.0.name);
    let names = names.chain(relationships(entity).map(|it| &it.0.name));
    let names: String = names.map(|name| format!("@dynamic {name};\n")).collect();
    format!(
        "#import \"{class}+CoreDataProperties.h\"

@implementation {class} (CoreDataProperties)

+ (NSFetchRequest<{class} *> *)fetchRequest {{
\treturn [NSFetchRequest fetchRequestWithEntityName:@\"{}\"];
}}

{names}
@end
",
        entity.name
    )
}
