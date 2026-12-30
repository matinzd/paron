//! Mapping models: what Xcode's `mapc` makes of a `.xcmappingmodel`.
//!
//! A mapping model says how a store moves from one version of a data model to another one. Core Data
//! does most of it at run time. What is decided here is what happens to each entity, and the
//! expression that gives each property its new value.

use std::collections::{BTreeMap, BTreeSet};

use super::archive::{Archive, Id, NOTHING, integer};
use super::embedded::Embedded;
use super::hash;
use super::model::{Content, Entity, Model, Property, Relationship, lineage};
use crate::formats::plist::Plist;
use crate::formats::xml::{self, Element};
use crate::formats::xmlplist::{data_of_bytes, decode_base64};

/// Words that have a meaning of their own in a condition, so none of them is the name of a property
/// in the text of a path.
const WORDS: &[&str] = &[
    "ALL",
    "AND",
    "ANY",
    "ANYKEY",
    "BEGINSWITH",
    "BETWEEN",
    "CAST",
    "CONTAINS",
    "ENDSWITH",
    "FALSE",
    "FALSEPREDICATE",
    "FETCH",
    "FIRST",
    "FUNCTION",
    "IN",
    "LAST",
    "LIKE",
    "MATCHES",
    "NIL",
    "NO",
    "NONE",
    "NOT",
    "NULL",
    "OR",
    "SELF",
    "SIZE",
    "SOME",
    "SUBQUERY",
    "TERNARY",
    "TRUE",
    "TRUEPREDICATE",
    "YES",
];

/// The objects of the document, by the identifiers with which they name each other.
struct Document<'a>(BTreeMap<&'a str, Object<'a>>);

struct Object<'a> {
    kind: &'a str,
    attributes: BTreeMap<&'a str, &'a str>,
    /// The identifiers in each relationship.
    others: BTreeMap<&'a str, Vec<&'a str>>,
}

struct EntityMapping<'a> {
    object: &'a Object<'a>,
    name: String,
    source: Option<&'a str>,
    destination: Option<&'a str>,
    attributes: Vec<&'a Object<'a>>,
    relationships: Vec<&'a Object<'a>>,
}

struct Mapping<'a> {
    entities: Vec<EntityMapping<'a>>,
    source: Model,
    destination: Model,
}

impl<'a> Object<'a> {
    fn read(element: &'a Element) -> Result<Self, String> {
        let kind = element.attribute("type").unwrap_or_default();
        // The type is `Undefined` in every document, and the editor shows the one that follows from
        // the rest.
        let known: &[&str] = match kind {
            "XDDEVMAPPINGMODEL" => &[
                "destinationmodeldata",
                "destinationmodelpath",
                "sourcemodeldata",
                "sourcemodelpath",
            ],
            "XDDEVENTITYMAPPING" => &[
                "autogenerateexpression",
                "destinationname",
                "mappingnumber",
                "mappingtypename",
                "migrationpolicyclassname",
                "name",
                "sourcefilterpredicatestring",
                "sourcename",
                "userinfodata",
            ],
            "XDDEVATTRIBUTEMAPPING" => &["name", "valueexpressiondata"],
            "XDDEVRELATIONSHIPMAPPING" => &[
                "autogenerateexpression",
                "name",
                "sourcekeypath",
                "sourcemappingname",
                "valueexpressiondata",
            ],
            _ => return Err(format!("an object of the type {kind} is not supported")),
        };
        let mut attributes = BTreeMap::new();
        for attribute in element.children_named("attribute") {
            let name = attribute.attribute("name").unwrap_or_default();
            if !known.contains(&name) {
                return Err(format!("the setting {name} of a {kind} is not supported"));
            }
            attributes.insert(name, attribute.text.as_str());
        }
        let others = element.children_named("relationship").map(|it| {
            let ids = it.attribute("idrefs").unwrap_or_default();
            let name = it.attribute("name").unwrap_or_default();
            (name, ids.split_whitespace().collect())
        });
        Ok(Self {
            kind,
            attributes,
            others: others.collect(),
        })
    }

    fn get(&self, name: &str) -> Option<&'a str> {
        self.attributes.get(name).copied()
    }

    /// Whether the tool writes the expression of a relationship or of an entity.
    fn is_automatic(&self) -> bool {
        self.get("autogenerateexpression") == Some("1")
    }

    fn name(&self) -> Result<&'a str, String> {
        let name = self.get("name");
        name.ok_or_else(|| "the mapping of a property has no name".to_string())
    }

    fn archive(&self, name: &str) -> Result<Option<Embedded>, String> {
        let Some(text) = self.get(name) else {
            return Ok(None);
        };
        let data = decode_base64(text).ok_or_else(|| format!("{name} is not base64"))?;
        let archive = Embedded::read(&data).map_err(|error| format!("{name}: {error}"))?;
        Ok(Some(archive))
    }

    fn model(&self, name: &str) -> Result<Model, String> {
        let archive = self.archive(name)?;
        let archive = archive.ok_or_else(|| format!("the document has no {name}"))?;
        archive.model().map_err(|error| format!("{name}: {error}"))
    }
}

impl<'a> Document<'a> {
    fn read(root: &'a Element) -> Result<Self, String> {
        let objects = root.children_named("object").map(|element| {
            let id = element.attribute("id").unwrap_or_default();
            Ok((id, Object::read(element)?))
        });
        Ok(Self(objects.collect::<Result<_, String>>()?))
    }

    fn others(&'a self, object: &Object<'a>, name: &str) -> Result<Vec<&'a Object<'a>>, String> {
        let ids = object.others.get(name).into_iter().flatten();
        let others = ids.map(|id| {
            let other = self.0.get(id);
            other.ok_or_else(|| format!("the document has no object {id}"))
        });
        others.collect()
    }

    /// The mappings of the properties, in the order of their names.
    fn properties(
        &'a self,
        object: &Object<'a>,
        name: &str,
    ) -> Result<Vec<&'a Object<'a>>, String> {
        let mut properties = self.others(object, name)?;
        for property in &properties {
            property.name()?;
        }
        properties.sort_by_cached_key(|it| in_order(it.get("name").unwrap_or_default()));
        Ok(properties)
    }

    fn mapping(&'a self) -> Result<Mapping<'a>, String> {
        let mut models = self.0.values().filter(|it| it.kind == "XDDEVMAPPINGMODEL");
        let model = models.next().ok_or("the document has no mapping model")?;
        let mut objects = Vec::new();
        for object in self.others(model, "entitymappings")? {
            let number = object.get("mappingnumber").unwrap_or("0");
            let number = number.parse::<i64>();
            let number = number.map_err(|error| format!("the number of a mapping: {error}"))?;
            objects.push((number, object));
        }
        objects.sort_by_key(|it| it.0);
        let entities = objects.into_iter().map(|(_, object)| {
            let names = [object.get("sourcename"), object.get("destinationname")];
            let name = match (object.get("name"), names) {
                (Some(name), _) => name.to_string(),
                (None, [Some(source), Some(destination)]) => format!("{source}To{destination}"),
                (None, [one, other]) => {
                    let name = one.or(other).ok_or("a mapping has no entity")?;
                    name.to_string()
                }
            };
            Ok(EntityMapping {
                object,
                name,
                source: names[0],
                destination: names[1],
                attributes: self.properties(object, "attributemappings")?,
                relationships: self.properties(object, "relationshipmappings")?,
            })
        });
        let entities = entities.collect::<Result<Vec<_>, String>>()?;
        let mut seen = BTreeSet::new();
        if let Some(twice) = entities.iter().find(|it| !seen.insert(&it.name)) {
            return Err(format!("two mappings have the name {}", twice.name));
        }
        Ok(Mapping {
            entities,
            source: model.model("sourcemodeldata")?,
            destination: model.model("destinationmodeldata")?,
        })
    }
}

/// A part of a name, for the order `a9`, `A10`, `a_`, `aa`.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Number(u128),
    Letter(char),
}

fn in_order(name: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    for letter in name.to_lowercase().chars() {
        match (letter.to_digit(10), parts.last_mut()) {
            (Some(digit), Some(Part::Number(number))) => {
                *number = number.saturating_mul(10).saturating_add(digit.into());
            }
            (Some(digit), _) => parts.push(Part::Number(digit.into())),
            (None, _) => parts.push(Part::Letter(letter)),
        }
    }
    parts
}

fn entity(model: &Model, name: Option<&str>) -> Option<usize> {
    let name = name?;
    model.entities.iter().position(|it| it.name == name)
}

/// The property that the entity has or inherits.
fn property<'a>(model: &'a Model, entity: Option<usize>, name: &str) -> Option<&'a Property> {
    let mut properties = hash::properties(model, entity?).into_iter();
    properties.find(|(it, _)| it.name == name).map(|it| it.0)
}

fn relationship<'a>(
    model: &'a Model,
    entity: Option<usize>,
    name: &str,
) -> Option<&'a Relationship> {
    match &property(model, entity, name)?.content {
        Content::Relationship(relationship) => Some(relationship),
        Content::Attribute(_) => None,
    }
}

/// Whether the objects of an entity must be made again. Otherwise, they are copied, and that is also
/// so for new properties and for changes that a store does not have.
fn is_transformed(source: (&Model, usize), destination: (&Model, usize)) -> bool {
    let families = [source, destination].map(|(model, index)| {
        let family = lineage(&model.entities, &model.entities[index]);
        family.collect::<Vec<&Entity>>()
    });
    let [old, new] = &families;
    // A new modifier alone changes nothing, but one that was there must stay.
    let loses = |old: &Option<String>, new: &Option<String>| old.is_some() && old != new;
    // A new parent changes nothing either, but the ones that were there must stay.
    old.len() > new.len()
        || old.iter().zip(new).any(|(old, new)| {
            old.name != new.name
                || old.is_abstract != new.is_abstract
                || loses(&old.hash_modifier, &new.hash_modifier)
        })
        || hash::properties(source.0, source.1).iter().any(|(old, _)| {
            let new = property(destination.0, Some(destination.1), &old.name);
            !old.is_transient
                && new.is_none_or(|new| {
                    new.is_transient
                        || old.is_optional != new.is_optional
                        || loses(&old.hash_modifier, &new.hash_modifier)
                        || !has_same_content(source.0, &old.content, destination.0, &new.content)
                })
        })
}

fn has_same_content(old_model: &Model, old: &Content, new_model: &Model, new: &Content) -> bool {
    match (old, new) {
        (Content::Attribute(old), Content::Attribute(new)) => {
            old.kind == new.kind && old.is_external == new.is_external
        }
        (Content::Relationship(old), Content::Relationship(new)) => {
            let destinations = [(old_model, old), (new_model, new)]
                .map(|(model, it)| &model.entities[it.destination].name);
            destinations[0] == destinations[1]
                && (old.inverse_name.is_none() || old.inverse_name == new.inverse_name)
        }
        _ => false,
    }
}

/// The keys after `$source` in the text of a path.
fn keys(path: &str) -> Option<Vec<&str>> {
    let mut keys = path.trim().split('.');
    let is_key = |key: &&str| {
        let name = key.strip_prefix('@').unwrap_or(key);
        let is_name = name.starts_with(|it: char| it.is_ascii_alphabetic() || it == '_')
            && name
                .chars()
                .all(|it| it.is_ascii_alphanumeric() || it == '_');
        is_name && !WORDS.contains(&&*key.to_ascii_uppercase())
    };
    let is_path = keys.next() == Some("$source") && keys.clone().all(|it| is_key(&it));
    is_path.then(|| keys.collect())
}

impl Mapping<'_> {
    /// The number of `NSEntityMappingType`.
    fn kind(
        &self,
        mapping: &EntityMapping,
        source: Option<usize>,
        destination: Option<usize>,
    ) -> i32 {
        let policy = mapping.object.get("migrationpolicyclassname");
        match (source, destination) {
            _ if policy.is_some_and(|it| !it.is_empty()) => 1,
            (None, _) => 2,
            (_, None) => 3,
            (Some(source), Some(destination)) => {
                let source = (&self.source, source);
                match is_transformed(source, (&self.destination, destination)) {
                    false => 4,
                    true => 5,
                }
            }
        }
    }

    fn write(&self) -> Result<Vec<u8>, String> {
        let mut archive = Archive::new();
        let root = archive.reserve();
        let mut mappings = Vec::new();
        for mapping in &self.entities {
            let id = self.write_entity(&mut archive, mapping);
            mappings.push((
                &*mapping.name,
                id.map_err(|error| format!("{}: {error}", mapping.name))?,
            ));
        }
        let list = mappings.iter().map(|it| it.1).collect();
        let list = archive.list("NSArray", list);
        let by_name = archive.map("NSMutableDictionary", mappings);
        let fields = vec![
            ("NSEntityMappingsByName", by_name.into()),
            ("NSEntityMappings", list.into()),
        ];
        archive.write(root, "NSMappingModel", fields);
        archive.finish(root).map_err(|error| error.to_string())
    }

    fn write_entity(&self, archive: &mut Archive, mapping: &EntityMapping) -> Result<Id, String> {
        let object = mapping.object;
        let source = entity(&self.source, mapping.source);
        let destination = entity(&self.destination, mapping.destination);
        let mut properties = [Vec::new(), Vec::new()];
        for (list, objects) in properties
            .iter_mut()
            .zip([&mapping.attributes, &mapping.relationships])
        {
            for object in objects {
                let name = object.name()?;
                let value = self.value(archive, object, name, source, destination);
                let value = value.map_err(|error| format!("{name}: {error}"))?;
                let name = archive.text(name);
                let fields = vec![
                    ("NSDestinationPropertyName", name.into()),
                    ("NSValueExpression", value.into()),
                    ("NSPropertyTransforms", NOTHING.into()),
                    ("NSUserInfo", NOTHING.into()),
                ];
                list.push(archive.object("NSPropertyMapping", fields));
            }
        }
        let [attributes, relationships] = properties.map(|it| archive.list("NSArray", it));
        let mut hash = |model: &Model, index: Option<usize>| match index {
            Some(index) => archive.add(data_of_bytes(&hash::entity(model, index))),
            None => NOTHING,
        };
        let source_hash = hash(&self.source, source);
        let destination_hash = hash(&self.destination, destination);
        let user_info = match object.archive("userinfodata")? {
            Some(user_info) => archive.user_info(&user_info.texts()?),
            None => NOTHING,
        };
        let policy = object.get("migrationpolicyclassname");
        let policy = archive.text_or_nothing(policy.filter(|it| !it.is_empty()));
        let expression = match mapping.source.filter(|_| object.is_automatic()) {
            Some(name) => fetch(archive, name, object.get("sourcefilterpredicatestring")),
            None => NOTHING,
        };
        let name = archive.text(&mapping.name);
        let source_name = archive.text_or_nothing(mapping.source);
        let destination_name = archive.text_or_nothing(mapping.destination);
        let fields = vec![
            ("NSMappingName", name.into()),
            (
                "NSMappingType",
                integer(self.kind(mapping, source, destination)),
            ),
            ("NSSourceEntityName", source_name.into()),
            ("NSSourceEntityVersionHash", source_hash.into()),
            ("NSDestinationEntityName", destination_name.into()),
            ("NSDestinationEntityVersionHash", destination_hash.into()),
            ("NSAttributeMappings", attributes.into()),
            ("NSRelationshipMappings", relationships.into()),
            ("NSSourceExpression", expression.into()),
            ("NSUserInfo", user_info.into()),
            ("NSEntityMigrationPolicyClassName", policy.into()),
        ];
        Ok(archive.object("NSEntityMapping", fields))
    }

    /// The expression for the new value of a property. It can be missing, and the property then has
    /// its default value.
    fn value(
        &self,
        archive: &mut Archive,
        object: &Object,
        name: &str,
        source: Option<usize>,
        destination: Option<usize>,
    ) -> Result<Id, String> {
        let new = property(&self.destination, destination, name);
        let new = new.ok_or("the new entity has no such property")?;
        let old = property(&self.source, source, name).map(|it| &it.content);
        // Xcode leaves an old expression in the document when it makes a new one. Its tool still uses
        // the old one when the old entity has no such relationship.
        let is_made = object.is_automatic() && relationship(&self.source, source, name).is_some();
        let expression = match is_made {
            true => None,
            false => object.archive("valueexpressiondata")?,
        };
        let expression = expression.map(|it| it.copy_expression(archive));
        match (object.kind, &new.content) {
            ("XDDEVATTRIBUTEMAPPING", Content::Attribute(_)) => match (expression, old) {
                (Some(expression), _) => expression,
                (None, Some(Content::Attribute(_))) => Ok(path(archive, "source", &[name])),
                _ => Ok(NOTHING),
            },
            ("XDDEVRELATIONSHIPMAPPING", Content::Relationship(new)) => match expression {
                Some(expression) => expression,
                None => self.objects(archive, object, name, source, new.destination),
            },
            _ => Err("the property is of another kind in the new entity".to_string()),
        }
    }

    /// The mapping that makes the objects of an entity. Xcode's tool takes any of several ones, and
    /// only the one from the entity with the same name has the objects of the relationship.
    fn mapping_to(&self, entity: &str) -> Result<&EntityMapping<'_>, String> {
        let all = self.entities.iter();
        let all = all.filter(|it| it.destination == Some(entity));
        match all.collect::<Vec<_>>()[..] {
            [] => Err(format!("no mapping makes a {entity}")),
            [one] => Ok(one),
            ref several => {
                let same = several.iter().find(|it| it.source == Some(entity));
                let same = same.ok_or_else(|| {
                    format!("several mappings make a {entity}, so choose one of them in Xcode")
                });
                same.copied()
            }
        }
    }

    /// The expression for the new objects of a relationship.
    fn objects(
        &self,
        archive: &mut Archive,
        object: &Object,
        name: &str,
        source: Option<usize>,
        destination: usize,
    ) -> Result<Id, String> {
        let chosen = object.get("sourcemappingname");
        let old = relationship(&self.source, source, name);
        let path = match object.get("sourcekeypath") {
            Some(path) => path.to_string(),
            None if old.is_some() => format!("$source.{name}"),
            None if chosen.is_none() => return Ok(NOTHING),
            None => return Err("the old entity has no such relationship".to_string()),
        };
        let keys = keys(&path).ok_or_else(|| format!("the path {path} is not supported"))?;
        let last = keys.last().copied().unwrap_or_default();
        // The objects can be of several entities, so no mapping has all of them.
        // In the old model, Xcode's tool looks up the last name of the path in the old entity itself.
        let has_children = |model: &Model, entity| {
            let mut entities = model.entities.iter();
            entities.any(|it| it.parent == Some(entity))
        };
        if has_children(&self.destination, destination)
            || relationship(&self.source, source, last)
                .is_some_and(|it| has_children(&self.source, it.destination))
        {
            let selector = "destinationInstancesForSourceRelationshipNamed:sourceInstances:";
            return Ok(new_objects(archive, selector, last, &keys));
        }
        let mapping = match chosen {
            Some(name) => {
                let mapping = self.entities.iter().find(|it| it.name == name);
                mapping.ok_or_else(|| format!("there is no mapping with the name {name}"))?
            }
            None => {
                // The name in the old model, also when the relationship has another one now.
                let old = old.ok_or("the old entity has no such relationship")?;
                self.mapping_to(&self.source.entities[old.destination].name)?
            }
        };
        let selector = "destinationInstancesForEntityMappingNamed:sourceInstances:";
        Ok(new_objects(archive, selector, &mapping.name, &keys))
    }
}

fn variable(archive: &mut Archive, name: &str) -> Id {
    let name = archive.text(name);
    let fields = vec![
        ("NSExpressionType", integer(2)),
        ("NSVariable", name.into()),
    ];
    archive.object("NSVariableExpression", fields)
}

fn constant(archive: &mut Archive, value: &str) -> Id {
    let value = archive.text(value);
    let fields = vec![
        ("NSExpressionType", integer(0)),
        ("NSConstantValue", value.into()),
    ];
    archive.object("NSConstantValueExpression", fields)
}

/// `$<name>.<keys>`
fn path(archive: &mut Archive, name: &str, keys: &[&str]) -> Id {
    let variable = variable(archive, name);
    if keys.is_empty() {
        return variable;
    }
    let key = archive.text(&keys.join("."));
    let fields = vec![("NSExpressionType", integer(10)), ("NSKeyPath", key.into())];
    let key = archive.object("NSKeyPathSpecifierExpression", fields);
    let arguments = archive.list("NSMutableArray", vec![key]);
    call(
        archive,
        "NSKeyPathExpression",
        variable,
        "valueForKeyPath:",
        arguments,
    )
}

fn call(
    archive: &mut Archive,
    class: &'static str,
    object: Id,
    selector: &str,
    arguments: Id,
) -> Id {
    let selector = archive.text(selector);
    let fields = vec![
        ("NSExpressionType", integer(4)),
        ("NSOperand", object.into()),
        ("NSSelectorName", selector.into()),
        ("NSArguments", arguments.into()),
    ];
    archive.object(class, fields)
}

/// `FUNCTION($manager, <selector>, <name>, $source.<keys>)`
fn new_objects(archive: &mut Archive, selector: &str, name: &str, keys: &[&str]) -> Id {
    let manager = variable(archive, "manager");
    let arguments = vec![constant(archive, name), path(archive, "source", keys)];
    let arguments = archive.list("NSMutableArray", arguments);
    call(
        archive,
        "NSFunctionExpression",
        manager,
        selector,
        arguments,
    )
}

/// The request for the old objects of an entity.
fn fetch(archive: &mut Archive, entity: &str, condition: Option<&str>) -> Id {
    let manager = variable(archive, "manager");
    let arguments = vec![
        constant(archive, entity),
        constant(archive, condition.unwrap_or("TRUEPREDICATE")),
    ];
    let arguments = archive.list("NSArray", arguments);
    let selector = "fetchRequestForSourceEntityNamed:predicateString:";
    let request = call(
        archive,
        "NSFunctionExpression",
        manager,
        selector,
        arguments,
    );
    let context = path(archive, "manager", &["sourceContext"]);
    let fields = vec![
        ("NSExpressionType", integer(50)),
        ("NSFRExpression", request.into()),
        ("NSMOCExpression", context.into()),
        ("NSCountOnlyFlag", Plist::Bool(false)),
    ];
    archive.object("NSFetchRequestExpression", fields)
}

/// The compiled form of a mapping model.
pub(super) fn compile(text: &str) -> Result<Vec<u8>, String> {
    let root = xml::parse(text)?;
    Document::read(&root)?.mapping()?.write()
}
