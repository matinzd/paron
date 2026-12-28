//! The document of a model, `contents` in a `.xcdatamodel`, and the hashes of what is in it.

use std::collections::BTreeSet;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use super::Quiet;
use crate::formats::xml::{self, Element};
use crate::sign::sha256;

pub(super) struct Model {
    /// The identifier that the author gave this version.
    pub(super) identifier: String,
    pub(super) is_objective_c: bool,
    pub(super) entities: Vec<Entity>,
    /// The entities of each configuration.
    pub(super) configurations: Vec<(String, Vec<usize>)>,
    pub(super) warnings: Vec<Warning>,
}

pub(super) struct Warning {
    kind: Kind,
    pub(super) place: String,
    pub(super) message: String,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Inverse,
    DeleteRule,
    Other,
}

impl Warning {
    pub(super) fn is_quiet(&self, quiet: Quiet) -> bool {
        quiet.all
            || (quiet.inverse_relationships && self.kind == Kind::Inverse)
            || (quiet.delete_rules && self.kind == Kind::DeleteRule)
    }
}

pub(super) struct Entity {
    pub(super) name: String,
    /// The class as the app finds it, so with the module for a class of the app.
    pub(super) class: Option<String>,
    /// The module that the author wrote before the name of the class.
    pub(super) module: Option<String>,
    pub(super) code: Code,
    pub(super) is_abstract: bool,
    pub(super) parent: Option<usize>,
    pub(super) old_name: Option<String>,
    pub(super) hash_modifier: Option<String>,
    pub(super) properties: Vec<Property>,
    pub(super) indexes: Vec<Index>,
    pub(super) unique: Vec<Vec<String>>,
    pub(super) user_info: Vec<(String, String)>,
}

/// What Xcode writes for an entity.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Code {
    Nothing,
    Class,
    /// Only the properties, for a class in the project.
    Extension,
}

pub(super) struct Property {
    pub(super) name: String,
    pub(super) is_optional: bool,
    pub(super) is_transient: bool,
    pub(super) spotlight: Spotlight,
    pub(super) old_name: Option<String>,
    pub(super) hash_modifier: Option<String>,
    pub(super) user_info: Vec<(String, String)>,
    pub(super) content: Content,
}

/// Where Spotlight finds the values.
pub(super) struct Spotlight {
    pub(super) is_indexed: bool,
    /// In a file for each object, as in old systems.
    pub(super) has_files: bool,
}

pub(super) enum Content {
    Attribute(Attribute),
    Relationship(Relationship),
}

pub(super) struct Attribute {
    pub(super) kind: AttributeKind,
    /// The class that the author chose for the value.
    pub(super) class: Option<String>,
    pub(super) transformer: Option<String>,
    pub(super) default: Option<Value>,
    /// The default value in the document, also when nothing uses it.
    written: Option<String>,
    pub(super) limits: Vec<Limit>,
    /// Whether the code has a number for it and not an object. Without a choice, a number has.
    pub(super) is_scalar: Option<bool>,
    pub(super) is_external: bool,
    pub(super) stays_in_history: bool,
    pub(super) is_encrypted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AttributeKind {
    Undefined,
    Integer16,
    Integer32,
    Integer64,
    Decimal,
    Double,
    Float,
    String,
    Boolean,
    Date,
    Binary,
    Uuid,
    Uri,
    Transformable,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Value {
    Boolean(bool),
    Integer(i64),
    Real(f64),
    Decimal(Decimal),
    Text(String),
    /// Seconds since the start of 2001.
    Date(f64),
}

/// `mantissa` × 10 ^ `exponent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Decimal {
    pub(super) mantissa: u128,
    pub(super) exponent: i8,
    pub(super) is_negative: bool,
}

/// A limit for the value, for the length of a text, or for the time of a date.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Limit {
    Least(Value),
    Most(Value),
    Pattern(String),
}

pub(super) struct Relationship {
    pub(super) destination: usize,
    /// The entity that has the inverse: the destination, or one above or below it.
    inverse_entity: Option<usize>,
    inverse_name: Option<String>,
    /// The relationship that leads back.
    pub(super) inverse: Option<(usize, usize)>,
    pub(super) least: i32,
    /// 0 is no limit.
    pub(super) most: i32,
    pub(super) is_to_many: bool,
    pub(super) is_ordered: bool,
    pub(super) delete_rule: i32,
}

pub(super) struct Index {
    pub(super) name: String,
    pub(super) elements: Vec<IndexElement>,
}

pub(super) struct IndexElement {
    pub(super) property: String,
    pub(super) is_relationship: bool,
    pub(super) is_spatial: bool,
    pub(super) is_ascending: bool,
}

/// The delete rule that keeps an object while others need it.
const DENY: i32 = 3;

/// What only Xcode's editor uses, or what says nothing that a compiled model has.
const FOR_XCODE: &[&str] = &[
    "documentVersion",
    "lastSavedToolsVersion",
    "minimumToolsVersion",
    "syncable",
    "systemVersion",
    "type",
];

/// Xcode writes only `YES` and `NO`, but its tool takes the others too.
fn yes_or_no(text: &str) -> Option<bool> {
    match text.to_ascii_lowercase().as_str() {
        "yes" | "y" | "true" | "1" => Some(true),
        "no" | "n" | "false" | "0" => Some(false),
        text => text.trim().is_empty().then_some(false),
    }
}

/// A choice, as `boolValue` of a string reads it: `YES`, `true` and `2` are yes, and any text that
/// says nothing is no.
fn choice(element: &Element, name: &str) -> Option<bool> {
    let text = element.attribute(name)?.trim_start_matches(is_space);
    let number = text.strip_prefix(['-', '+']).unwrap_or(text);
    let number = number.trim_start_matches('0');
    Some(text.starts_with(['Y', 'y', 'T', 't']) || number.starts_with(|it| matches!(it, '1'..='9')))
}

/// A space in a line, and not the end of one.
fn is_space(letter: char) -> bool {
    letter.is_whitespace() && !matches!(letter, '\n'..='\r' | '\u{85}' | '\u{2028}' | '\u{2029}')
}

fn is_yes(element: &Element, name: &str) -> bool {
    choice(element, name).unwrap_or(false)
}

/// The text in one line, as Xcode's tool reads it.
fn in_one_line(text: &str) -> String {
    text.replace(['\n', '\r', '\t'], " ")
}

fn text(element: &Element, name: &str) -> Option<String> {
    element.attribute(name).map(in_one_line)
}

/// A text that says nothing when it is empty.
fn filled(element: &Element, name: &str) -> Option<String> {
    text(element, name).filter(|it| !it.is_empty())
}

fn name_of(element: &Element) -> Result<String, String> {
    needed(element, "name")
}

fn needed(element: &Element, name: &str) -> Result<String, String> {
    let found = filled(element, name);
    found.ok_or_else(|| format!("a <{}> has no {name}", element.name))
}

fn not_supported(place: &str, what: &str) -> String {
    format!("{place}: {what} is not supported yet")
}

fn only_children(element: &Element, place: &str, known: &[&str]) -> Result<(), String> {
    let mut children = element.children.iter().map(|child| child.name.as_str());
    match children.find(|name| !known.contains(name)) {
        Some(name) => Err(not_supported(place, &format!("<{name}>"))),
        None => Ok(()),
    }
}

fn user_info(element: &Element, place: &str) -> Result<Vec<(String, String)>, String> {
    let entries = element.children_named("userInfo");
    let entries = entries.flat_map(|it| it.children_named("entry"));
    let entries = entries.map(|entry| {
        let get = |name| {
            let missing = || format!("{place}: an entry of the user info has no {name}");
            text(entry, name).ok_or_else(missing)
        };
        Ok((get("key")?, get("value")?))
    });
    let mut entries = entries.collect::<Result<Vec<_>, String>>()?;
    // The last value of a key counts.
    let mut seen = BTreeSet::new();
    entries.reverse();
    entries.retain(|(key, _)| seen.insert(key.clone()));
    entries.reverse();
    // What Sync Services used. Xcode's tool leaves it out.
    entries.retain(|(key, _)| match key.as_str() {
        "com.apple.syncservices.Syncable" => false,
        "com.apple.syncservices.IdentityProperties" => element.name == "entity",
        _ => true,
    });
    Ok(entries)
}

fn count(element: &Element, name: &str, place: &str) -> Result<i32, String> {
    let Some(text) = element.attribute(name) else {
        return Ok(0);
    };
    let count = integer(text).and_then(|it| it.try_into().ok());
    count.ok_or_else(|| format!("{place}: {name} is not a possible count: {text}"))
}

impl Model {
    pub(super) fn read(contents: &str, module: &str) -> Result<Self, String> {
        let document = xml::parse(contents)?;
        if document.name != "model" {
            return Err("this format of a data model is not supported".to_string());
        }
        let known = ["entity", "configuration", "elements"];
        only_children(&document, "the model", &known)?;
        let elements: Vec<&Element> = document.children_named("entity").collect();
        let names = elements.iter().map(|it| name_of(it));
        let names = names.collect::<Result<Vec<_>, _>>()?;
        if let Some(name) = twice(&names) {
            return Err(format!("the model has two entities with the name {name}"));
        }
        let mut model = Self {
            identifier: text(&document, "userDefinedModelVersionIdentifier").unwrap_or_default(),
            is_objective_c: document.attribute("sourceLanguage") == Some("Objective-C"),
            entities: Vec::new(),
            configurations: Vec::new(),
            warnings: Vec::new(),
        };
        for element in &elements {
            let entity = model.entity(element, &names, module)?;
            model.entities.push(entity);
        }
        model.check_parents()?;
        model.check_inherited()?;
        for (index, element) in elements.iter().enumerate() {
            let entity = &model.entities[index];
            let properties = lineage(&model.entities, entity).flat_map(|it| &it.properties);
            let properties: Vec<&Property> = properties.collect();
            model.entities[index].indexes = indexes(element, &entity.name, &properties)?;
        }
        model.connect();
        model.check_constraints()?;
        let mut for_cloud = Vec::new();
        for element in document.children_named("configuration") {
            let configuration = configuration(element, &names)?;
            if is_yes(element, "usedWithCloudKit") {
                for_cloud.push(configuration.clone());
            }
            model.configurations.push(configuration);
        }
        let is_for_cloud = is_yes(&document, "usedWithCloudKit");
        model.check_for_cloud(is_for_cloud, &for_cloud)?;
        model.warn_about_unused_defaults(is_for_cloud, &for_cloud);
        model.warn_about_unknown(&document, "");
        Ok(model)
    }

    fn warn(&mut self, kind: Kind, place: &str, message: String) {
        self.warnings.push(Warning {
            kind,
            place: place.to_string(),
            message,
        });
    }

    fn entity(
        &mut self,
        element: &Element,
        names: &[String],
        module: &str,
    ) -> Result<Entity, String> {
        let name = name_of(element)?;
        let known = [
            "attribute",
            "relationship",
            "fetchIndex",
            "compoundIndexes",
            "uniquenessConstraints",
            "userInfo",
        ];
        only_children(element, &name, &known)?;
        if filled(element, "coreSpotlightDisplayNameExpression").is_some() {
            return Err(not_supported(&name, "a display name for Spotlight"));
        }
        let code = match element.attribute("codeGenerationType") {
            None => Code::Nothing,
            Some("class") => Code::Class,
            Some("category") => Code::Extension,
            Some(other) => return Err(format!("{name}: unknown kind of code: {other}")),
        };
        let class = text(element, "representedClassName");
        let own_module = class.as_deref().and_then(module_of).map(str::to_string);
        let class = class.map(|class| {
            // A name that starts with a point is a class in the module of the app.
            let is_own = class.starts_with('.') && !module.is_empty();
            if is_own {
                format!("{module}{class}")
            } else {
                class
            }
        });
        let parent = filled(element, "parentEntity").map(|parent| {
            let found = names.iter().position(|it| *it == parent);
            found.ok_or_else(|| format!("{name}: there is no parent entity {parent}"))
        });
        let mut properties = Vec::new();
        let is_property = |it: &&Element| matches!(&*it.name, "attribute" | "relationship");
        for child in element.children.iter().filter(is_property) {
            properties.push(self.property(child, &name, names)?);
        }
        let property_names: Vec<String> = properties.iter().map(|it| it.name.clone()).collect();
        if let Some(property) = twice(&property_names) {
            return Err(format!(
                "{name} has two properties with the name {property}"
            ));
        }
        let entity = Entity {
            class,
            module: own_module,
            code,
            is_abstract: is_yes(element, "isAbstract"),
            parent: parent.transpose()?,
            old_name: text(element, "elementID"),
            hash_modifier: text(element, "versionHashModifier"),
            indexes: Vec::new(),
            unique: unique(element, &name)?,
            user_info: user_info(element, &name)?,
            properties,
            name,
        };
        Ok(entity)
    }

    fn property(
        &mut self,
        element: &Element,
        entity: &str,
        entities: &[String],
    ) -> Result<Property, String> {
        let name = name_of(element)?;
        let place = format!("{entity}.{name}");
        only_children(element, &place, &["userInfo"])?;
        let is_transient = is_yes(element, "transient");
        let content = if element.name == "attribute" {
            Content::Attribute(self.attribute(element, &place, is_transient)?)
        } else {
            Content::Relationship(self.relationship(element, &place, entities)?)
        };
        Ok(Property {
            is_optional: is_yes(element, "optional"),
            is_transient,
            spotlight: Spotlight {
                is_indexed: is_yes(element, "spotlightIndexingEnabled") && !is_transient,
                has_files: is_yes(element, "storedInTruthFile") && !is_transient,
            },
            old_name: text(element, "elementID"),
            hash_modifier: filled(element, "versionHashModifier"),
            user_info: user_info(element, &place)?,
            content,
            name,
        })
    }

    fn attribute(
        &mut self,
        element: &Element,
        place: &str,
        is_transient: bool,
    ) -> Result<Attribute, String> {
        if is_yes(element, "derived") {
            return Err(not_supported(place, "a derived attribute"));
        }
        let kind = match element.attribute("attributeType") {
            None | Some("Undefined") if is_transient => AttributeKind::Undefined,
            None | Some("Undefined") => return Err(format!("{place} must have a defined type")),
            Some(name) => AttributeKind::from_name(name)
                .ok_or_else(|| not_supported(place, &format!("the type {name}")))?,
        };
        let transformer = text(element, "valueTransformerName").map(|name| {
            // The name of a constant in the code, and not its value.
            let is_constant = name == "NSSecureUnarchiveFromDataTransformerName";
            if is_constant {
                "NSSecureUnarchiveFromData".to_string()
            } else {
                name
            }
        });
        if kind == AttributeKind::Transformable && transformer.is_none() {
            let message = format!(
                "{place} is using a nil or insecure value transformer. Please switch to \
                 NSSecureUnarchiveFromDataTransformerName or a custom NSValueTransformer \
                 subclass of NSSecureUnarchiveFromDataTransformer"
            );
            self.warn(Kind::Other, place, message);
        }
        let names = ["default", "min", "max"].map(|it| format!("{it}ValueString"));
        for name in names.iter().filter(|_| kind == AttributeKind::Date) {
            if element.attribute(name).is_some() {
                let message =
                    format!("{place}: {name} is not used for a date, so it is the start of 2001");
                self.warn(Kind::Other, place, message);
            }
        }
        let written = element.attribute("defaultValueString");
        Ok(Attribute {
            kind,
            written: written.map(str::to_string),
            class: filled(element, "customClassName"),
            transformer,
            default: default(element, kind, place)?,
            limits: limits(element, kind, place)?,
            is_scalar: choice(element, "usesScalarValueType"),
            is_external: is_yes(element, "allowsExternalBinaryDataStorage"),
            stays_in_history: is_yes(element, "preserveAfterDeletion"),
            is_encrypted: is_yes(element, "allowsCloudEncryption"),
        })
    }

    /// The inverse is still missing: [`Self::connect`] looks for it.
    fn relationship(
        &mut self,
        element: &Element,
        place: &str,
        entities: &[String],
    ) -> Result<Relationship, String> {
        let entity = |name| {
            let name = element.attribute(name);
            name.map(|name| entities.iter().position(|it| it == name))
        };
        let destination = entity("destinationEntity").flatten();
        let destination =
            destination.ok_or_else(|| format!("{place} must have a destination entity"))?;
        let delete_rule = match element.attribute("deletionRule") {
            None | Some("No Action") => 0,
            Some("Nullify") => 1,
            Some("Cascade") => 2,
            Some("Deny") => DENY,
            Some(other) => return Err(format!("{place}: unknown delete rule {other}")),
        };
        if delete_rule == 0 {
            let message = format!(
                "Setting the No Action Delete Rule on {place} may result in relationships to \
                 deleted objects"
            );
            self.warn(Kind::DeleteRule, place, message);
        }
        Ok(Relationship {
            destination,
            inverse_entity: entity("inverseEntity").unwrap_or(Some(destination)),
            inverse_name: text(element, "inverseName"),
            inverse: None,
            least: count(element, "minCount", place)?,
            most: count(element, "maxCount", place)?,
            is_to_many: is_yes(element, "toMany"),
            is_ordered: is_yes(element, "ordered"),
            delete_rule,
        })
    }

    fn check_parents(&self) -> Result<(), String> {
        for entity in &self.entities {
            let mut ancestor = entity.parent;
            // More steps than there are entities come only from a circle.
            for _ in 0..self.entities.len() {
                ancestor = ancestor.and_then(|index| self.entities[index].parent);
            }
            if ancestor.is_some() {
                return Err(format!("{} is its own ancestor", entity.name));
            }
        }
        Ok(())
    }

    /// Core Data does not load a model in which an entity changes what it inherits.
    fn check_inherited(&self) -> Result<(), String> {
        for entity in &self.entities {
            for ancestor in lineage(&self.entities, entity).skip(1) {
                let is_inherited =
                    |it: &&Property| ancestor.properties.iter().any(|own| own.name == it.name);
                if let Some(property) = entity.properties.iter().find(is_inherited) {
                    let place = format!("{}.{}", entity.name, property.name);
                    let ancestor = &ancestor.name;
                    return Err(format!(
                        "{place} conflicts with a property inherited from {ancestor}"
                    ));
                }
            }
        }
        Ok(())
    }

    /// Find the inverse of each relationship.
    fn connect(&mut self) {
        let model = &*self;
        let relationships = model.entities.iter().enumerate().flat_map(|(entity, it)| {
            let properties = it.properties.iter().enumerate();
            properties.filter_map(move |(property, it)| match &it.content {
                Content::Relationship(it) => {
                    let inverse = it.inverse_entity.zip(it.inverse_name.as_deref());
                    let inverse =
                        inverse.and_then(|(entity, name)| model.find_relationship(entity, name));
                    Some(((entity, property), inverse, it.is_to_many))
                }
                Content::Attribute(_) => None,
            })
        });
        let relationships: Vec<_> = relationships.collect();
        for &((entity, property), inverse, is_to_many) in &relationships {
            let holder = &mut self.entities[entity];
            let found = &mut holder.properties[property];
            let place = format!("{}.{}", holder.name, found.name);
            if let Content::Relationship(relationship) = &mut found.content {
                relationship.inverse = inverse;
            }
            let back = relationships.iter().find(|it| Some(it.0) == inverse);
            let message = match back {
                Some((_, Some(it), _)) if *it == (entity, property) => continue,
                Some(_) => format!(
                    "The inverse relationship for {place} does not reciprocate an inverse \
                     relationship"
                ),
                None if is_to_many => format!(
                    "{place} does not have an inverse; this is an advanced setting (no object can \
                     be in multiple destinations for a specific relationship)"
                ),
                None => format!("{place} should have an inverse"),
            };
            self.warn(Kind::Inverse, &place, message);
        }
    }

    fn check_constraints(&self) -> Result<(), String> {
        for entity in &self.entities {
            for constraint in entity.unique.iter().flatten() {
                // One of a parent has its constraints at the parent.
                if !entity.properties.iter().any(|it| it.name == *constraint) {
                    let name = &entity.name;
                    return Err(format!(
                        "In the Uniqueness Constraints attribute for entity {name}, {constraint} \
                         is not a valid property"
                    ));
                }
            }
            if entity.unique.is_empty() {
                continue;
            }
            for property in &entity.properties {
                let Content::Relationship(relationship) = &property.content else {
                    continue;
                };
                let Some((other, index)) = relationship.inverse else {
                    continue;
                };
                let inverse = &self.entities[other].properties[index];
                let is_to_one =
                    matches!(&inverse.content, Content::Relationship(it) if !it.is_to_many);
                if is_to_one && !inverse.is_optional {
                    return Err(format!(
                        "Entity {} cannot have uniqueness constraints and to-one mandatory \
                         inverse relationship {}.{}",
                        entity.name, self.entities[other].name, inverse.name
                    ));
                }
            }
        }
        Ok(())
    }

    /// The rules of a store that CloudKit copies: for the whole model, or for the entities in one
    /// of `configurations`.
    fn check_for_cloud(
        &self,
        is_all: bool,
        configurations: &[(String, Vec<usize>)],
    ) -> Result<(), String> {
        for (index, entity) in self.entities.iter().enumerate() {
            let own = configurations.iter().filter(|it| it.1.contains(&index));
            let own: Vec<_> = own.collect();
            if !is_all && own.is_empty() {
                continue;
            }
            for property in &entity.properties {
                let broken = match &property.content {
                    Content::Attribute(it) if it.kind == AttributeKind::Undefined => {
                        "cannot use an attribute type of “Undefined”".to_string()
                    }
                    Content::Attribute(it)
                        if !property.is_optional && !it.has_default_for_cloud() =>
                    {
                        "must have a default value".to_string()
                    }
                    Content::Attribute(_) => continue,
                    Content::Relationship(_) if !property.is_optional => {
                        "must be optional".to_string()
                    }
                    Content::Relationship(it) if it.inverse.is_none() => {
                        "must specify an inverse relationship".to_string()
                    }
                    Content::Relationship(it) if it.is_ordered => "must not be ordered".to_string(),
                    Content::Relationship(it) if it.delete_rule == DENY => {
                        "cannot specify the “Deny” delete rule".to_string()
                    }
                    Content::Relationship(it) => {
                        let missing = own.iter().filter(|own| !own.1.contains(&it.destination));
                        let missing: Vec<&str> = missing.map(|it| it.0.as_str()).collect();
                        if missing.is_empty() {
                            continue;
                        }
                        format!(
                            "destination entity {} is missing from these configurations: {}",
                            self.entities[it.destination].name,
                            missing.join(", ")
                        )
                    }
                };
                return Err(format!(
                    "{}.{} {broken} (the model is used with CloudKit)",
                    entity.name, property.name
                ));
            }
        }
        Ok(())
    }

    fn warn_about_unused_defaults(
        &mut self,
        is_all_for_cloud: bool,
        configurations: &[(String, Vec<usize>)],
    ) {
        let mut places = Vec::new();
        for (index, entity) in self.entities.iter().enumerate() {
            let is_for_cloud =
                is_all_for_cloud || configurations.iter().any(|it| it.1.contains(&index));
            for property in &entity.properties {
                let Content::Attribute(it) = &property.content else {
                    continue;
                };
                // CloudKit needs the text, although nothing reads it.
                let is_needed = is_for_cloud && !property.is_optional && it.has_default_for_cloud();
                if it.default.is_none() && it.written.is_some() && !is_needed {
                    places.push(format!("{}.{}", entity.name, property.name));
                }
            }
        }
        for place in places {
            let message = format!("{place}: a default value is not used for this type");
            self.warn(Kind::Other, &place, message);
        }
    }

    fn find_relationship(&self, entity: usize, name: &str) -> Option<(usize, usize)> {
        let mut properties = self.entities[entity].properties.iter();
        let found = properties
            .position(|it| it.name == name && matches!(it.content, Content::Relationship(_)));
        Some((entity, found?))
    }

    /// Say which settings nothing here looked at.
    fn warn_about_unknown(&mut self, element: &Element, place: &str) {
        // The places of the objects in the editor.
        if element.name == "elements" {
            return;
        }
        let place = match element.attributes.get("name") {
            Some(name) if place.is_empty() => name.clone(),
            Some(name) => format!("{place}.{name}"),
            None => place.to_string(),
        };
        let unknown = element.unasked().filter(|it| !FOR_XCODE.contains(it));
        for name in unknown.map(str::to_string).collect::<Vec<_>>() {
            let kind = &element.name;
            let message = format!(
                "Paron does not know the setting {name} of this {kind}, so the app does not get it"
            );
            self.warn(Kind::Other, &place, message);
        }
        for child in &element.children {
            self.warn_about_unknown(child, &place);
        }
    }

    /// The hash by which Core Data knows an entity again. It changes with what the store holds.
    pub(super) fn entity_hash(&self, index: usize) -> [u8; 32] {
        let entity = &self.entities[index];
        let mut content = entity.name.clone().into_bytes();
        content.push(entity.is_abstract.into());
        if let Some(parent) = entity.parent {
            content.extend(self.entity_hash(parent));
        }
        let properties = lineage(&self.entities, entity).enumerate();
        let properties = properties.flat_map(|(steps, it)| {
            let properties = it.properties.iter();
            properties.map(move |property| (property, steps > 0))
        });
        let mut stored: Vec<(&Property, bool)> =
            properties.filter(|it| !it.0.is_transient).collect();
        stored.sort_by_cached_key(|it| in_order(&it.0.name));
        for (property, is_inherited) in stored {
            content.extend(self.property_hash(property, is_inherited));
        }
        content.extend(entity.hash_modifier.iter().flat_map(|it| it.bytes()));
        let mut unique: Vec<String> = entity.unique.iter().map(|it| it.join(".")).collect();
        unique.sort_by_cached_key(|it| in_order(it));
        content.extend(unique.concat().into_bytes());
        sha256(&content)
    }

    fn property_hash(&self, property: &Property, is_inherited: bool) -> [u8; 32] {
        let mut name = property.name.clone().into_bytes();
        name.extend([property.is_optional.into(), 0]);
        name.extend(property.hash_modifier.iter().flat_map(|it| it.bytes()));
        let mut content = sha256(&name).to_vec();
        match &property.content {
            Content::Attribute(attribute) => {
                content.extend(attribute.kind.number().to_le_bytes());
                for is_set in [attribute.is_external, attribute.stays_in_history] {
                    content.extend(is_set.then_some(1));
                }
            }
            Content::Relationship(relationship) => {
                let destination = &self.entities[relationship.destination];
                content.extend(destination.name.bytes());
                // An inverse that only an entity below the destination has counts only once.
                let counts = |entity: usize| {
                    let mut entities = lineage(&self.entities, destination);
                    !is_inherited || entities.any(|it| it.name == self.entities[entity].name)
                };
                let inverse = relationship.inverse.filter(|it| counts(it.0));
                let inverse =
                    inverse.map(|(entity, index)| &self.entities[entity].properties[index]);
                // Core Data leaves out a relationship that is its own inverse.
                if let Some(inverse) = inverse.filter(|it| !std::ptr::eq(*it, property)) {
                    content.extend(inverse.name.bytes());
                }
                content.extend(relationship.most.to_le_bytes());
                content.extend(relationship.least.to_le_bytes());
                if relationship.is_ordered {
                    content.extend([1, 0]);
                }
            }
        }
        sha256(&content)
    }

    /// The hash of the whole model.
    pub(super) fn checksum(&self) -> [u8; 32] {
        let mut entities: Vec<usize> = (0..self.entities.len()).collect();
        entities.sort_by_cached_key(|index| in_order(&self.entities[*index].name));
        let hashes = entities.into_iter().flat_map(|it| self.entity_hash(it));
        sha256(&hashes.collect::<Vec<u8>>())
    }
}

/// An entity and its ancestors.
pub(super) fn lineage<'a>(
    all: &'a [Entity],
    entity: &'a Entity,
) -> impl Iterator<Item = &'a Entity> {
    std::iter::successors(Some(entity), |it| it.parent.map(|index| &all[index]))
}

/// The key by which the names are in order: `é` comes before `z`.
fn in_order(name: &str) -> String {
    name.nfd().collect()
}

fn twice(names: &[String]) -> Option<&String> {
    let mut seen = BTreeSet::new();
    names.iter().find(|name| !seen.insert(*name))
}

/// The module of a class, which is the first part of its name.
pub(super) fn module_of(class: &str) -> Option<&str> {
    let (module, _) = class.split_once('.')?;
    (!module.is_empty()).then_some(module)
}

fn configuration(element: &Element, names: &[String]) -> Result<(String, Vec<usize>), String> {
    let name = name_of(element)?;
    only_children(element, &name, &["memberEntity"])?;
    let mut members = Vec::new();
    for member in element.children_named("memberEntity") {
        let entity = name_of(member)?;
        let found = names.iter().position(|it| *it == entity);
        let found = found.ok_or_else(|| format!("{name}: there is no entity {entity}"))?;
        if !members.contains(&found) {
            members.push(found);
        }
    }
    Ok((name, members))
}

/// What the children of `element` say in their `value`.
fn values(element: &Element, child: &str, place: &str) -> Result<Vec<String>, String> {
    let values = element.children_named(child);
    let values = values.map(|it| needed(it, "value").map_err(|error| format!("{place}: {error}")));
    values.collect()
}

fn unique(element: &Element, place: &str) -> Result<Vec<Vec<String>>, String> {
    let constraints = element.children_named("uniquenessConstraints");
    let constraints = constraints.flat_map(|it| it.children_named("uniquenessConstraint"));
    let constraints = constraints.map(|it| values(it, "constraint", place));
    let mut constraints = constraints.collect::<Result<Vec<_>, _>>()?;
    constraints.retain(|it| !it.is_empty());
    Ok(constraints)
}

impl Attribute {
    /// For a store in CloudKit, an empty number is no value, and the text of a `UUID` is one.
    fn has_default_for_cloud(&self) -> bool {
        match (self.kind, self.written.as_deref()) {
            (AttributeKind::Date, None) => self.default.is_some(),
            (AttributeKind::Date | AttributeKind::Binary | AttributeKind::Transformable, _)
            | (_, None) => false,
            (AttributeKind::String, Some("")) => true,
            (AttributeKind::Uuid, Some(text)) => is_uuid(text),
            (_, Some(text)) => !text.trim_matches(is_space).is_empty(),
        }
    }
}

/// Whether a text is like `E621E1F8-C36C-495A-93FC-0C247A3E6E5F`.
fn is_uuid(text: &str) -> bool {
    let parts = text.split('-').map(|part| {
        let is_hex = part.bytes().all(|it| it.is_ascii_hexdigit());
        is_hex.then_some(part.len())
    });
    parts.eq([8, 4, 4, 4, 12].map(Some))
}

/// The order of names in the Finder: `a_1`, `a2`, `A2`, `a10`, `a²`, `ab`, `aB`, `äb`, `ac`.
///
/// This has the letters of the European languages in the Latin alphabet, and the common signs. The
/// others come after them, by their numbers.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct InFinder {
    parts: Vec<Part>,
    /// The accents after each part, by their place in [`ACCENTS`].
    accents: Vec<Vec<(usize, char)>>,
    /// Whether each part is a capital, or another form of a letter. For a number, also how many
    /// digits it has: the one with more zeros in front of it is later.
    forms: Vec<(Form, usize)>,
    name: String,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Sign(usize, char),
    Number(u128),
    /// One that is no part of a number, such as `²`.
    Digit(char),
    /// The second one says whether the letter is another one that comes after this one, as `ŋ` after
    /// `n`.
    Letter(char, bool),
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Form {
    Small,
    Other,
    Capital,
}

const SIGNS: &str = " _-–—,;:!¡?¿.·'\"«»()[]{}§¶@*/\\&#%†•`^°©®+±÷×<=>¬|¦~¤¢$£¥€";
const ACCENTS: &str = "\u{301}\u{300}\u{306}\u{302}\u{30c}\u{30a}\u{308}\u{30b}\u{303}\u{307}\
                       \u{338}\u{327}\u{328}\u{304}\u{335}\u{309}\u{31b}\u{323}\u{326}";

pub(super) fn as_in_finder(name: &str) -> InFinder {
    // Unicode does not take these apart.
    let apart = |letter: char| match letter {
        'æ' | 'Æ' => Some("a\u{338}e"),
        'œ' | 'Œ' => Some("o\u{334}e"),
        'ø' | 'Ø' => Some("o\u{338}"),
        'đ' | 'Đ' => Some("d\u{335}"),
        'ð' | 'Ð' => Some("d\u{334}"),
        'ħ' | 'Ħ' => Some("h\u{335}"),
        'ł' | 'Ł' => Some("l\u{335}"),
        'ß' => Some("s\u{338}s"),
        _ => None,
    };
    let place = |all: &str, sign: char| all.chars().position(|it| it == sign).unwrap_or(usize::MAX);
    let mut key = InFinder {
        parts: Vec::new(),
        accents: Vec::new(),
        forms: Vec::new(),
        name: name.to_string(),
    };
    for letter in name.nfd() {
        let simple: String = match apart(letter) {
            Some(text) => text.to_string(),
            None => letter.nfkd().collect(),
        };
        for simple in simple.chars() {
            if is_combining_mark(simple) {
                if let Some(accents) = key.accents.last_mut() {
                    accents.push((place(ACCENTS, simple), simple));
                }
                continue;
            }
            // `４` is a digit of a number too.
            let is_in_number = matches!(letter, '0'..='9' | '０'..='９');
            let part = match (simple.to_digit(10), key.parts.last_mut()) {
                (Some(digit), Some(Part::Number(number))) if is_in_number => {
                    *number = number.saturating_mul(10).saturating_add(digit.into());
                    if let Some((_, digits)) = key.forms.last_mut() {
                        *digits += 1;
                    }
                    continue;
                }
                (Some(digit), _) if is_in_number => Part::Number(digit.into()),
                (Some(_), _) => Part::Digit(simple),
                _ if simple.is_alphanumeric() => {
                    match simple.to_lowercase().next().unwrap_or(simple) {
                        'ı' => Part::Letter('i', true),
                        'ŋ' => Part::Letter('n', true),
                        'ŧ' => Part::Letter('t', true),
                        'þ' => Part::Letter('z', true),
                        letter => Part::Letter(letter, false),
                    }
                }
                _ => Part::Sign(place(SIGNS, simple), simple),
            };
            key.parts.push(part);
            key.accents.push(Vec::new());
            let form = match letter {
                _ if letter.is_uppercase() => Form::Capital,
                _ if letter == simple => Form::Small,
                _ => Form::Other,
            };
            key.forms.push((form, 1));
        }
    }
    key
}

/// The indexes of an entity: the ones with a name, the ones that a property asks for, and the ones
/// of old documents for several properties.
fn indexes(
    element: &Element,
    entity: &str,
    properties: &[&Property],
) -> Result<Vec<Index>, String> {
    let binary = |property: String| IndexElement {
        is_relationship: is_relationship(&property, properties),
        property,
        is_spatial: false,
        is_ascending: true,
    };
    let mut indexes = Vec::new();
    for index in element.children_named("fetchIndex") {
        let name = name_of(index)?;
        let place = format!("{entity}|{name}");
        only_children(index, &place, &["fetchIndexElement"])?;
        if index.attribute("partialIndexPredicateString").is_some() {
            return Err(not_supported(&place, "an index with a condition"));
        }
        let elements = index.children_named("fetchIndexElement");
        let elements = elements.map(|it| index_element(it, &place, properties));
        let mut elements = elements.collect::<Result<Vec<_>, _>>()?;
        // For Xcode's tool, the first one says the type of all.
        let is_spatial = elements.first().is_some_and(|it| it.is_spatial);
        for element in &mut elements {
            element.is_spatial = is_spatial;
        }
        let fits = |it: &IndexElement| can_be_spatial(&it.property, properties);
        if is_spatial && !elements.iter().all(fits) {
            return Err(format!(
                "{place}: R-Tree elements only support the Integer 16, Integer 32, and Float \
                 attribute types"
            ));
        }
        indexes.push(Index { name, elements });
    }
    let is_property = |it: &&Element| matches!(&*it.name, "attribute" | "relationship");
    let mut single = Vec::new();
    for property in element.children.iter().filter(is_property) {
        if is_yes(property, "indexed") {
            // The attributes come first.
            single.push((property.name == "relationship", name_of(property)?));
        }
    }
    single.sort_by_cached_key(|(is_last, name)| (*is_last, as_in_finder(name)));
    for (_, property) in single {
        let name = format!("by{}Index", capitalised(&property));
        let names = (1..).map(|number| format!("{name}{number}"));
        let mut names = std::iter::once(name.clone()).chain(names);
        let is_free = |name: &String| !indexes.iter().any(|it: &Index| it.name == *name);
        indexes.push(Index {
            name: names.find(is_free).unwrap_or(name),
            elements: vec![binary(property)],
        });
    }
    let compound = element.children_named("compoundIndexes");
    let compound = compound.flat_map(|it| it.children_named("compoundIndex"));
    for (number, index) in compound.enumerate() {
        let names = values(index, "index", entity)?;
        indexes.push(Index {
            name: match number {
                0 => "compoundIndex".to_string(),
                _ => format!("compoundIndex{number}"),
            },
            elements: names.into_iter().map(binary).collect(),
        });
    }
    for Index { name, elements } in &indexes {
        if elements.is_empty() {
            let message = "A fetch index should have one or more elements";
            return Err(format!("{entity}|{name}: {message}"));
        }
        for IndexElement { property, .. } in elements {
            if !properties.iter().any(|it| it.name == *property) {
                return Err(format!("{entity}|{name}: there is no property {property}"));
            }
        }
    }
    Ok(indexes)
}

fn is_relationship(name: &str, properties: &[&Property]) -> bool {
    let property = properties.iter().find(|it| it.name == name);
    property.is_some_and(|it| matches!(it.content, Content::Relationship(_)))
}

fn can_be_spatial(name: &str, properties: &[&Property]) -> bool {
    use AttributeKind::{Float, Integer16, Integer32};
    let property = properties.iter().find(|it| it.name == name);
    property.is_some_and(|it| match &it.content {
        Content::Attribute(it) => matches!(it.kind, Integer16 | Integer32 | Float),
        Content::Relationship(_) => false,
    })
}

fn index_element(
    element: &Element,
    place: &str,
    properties: &[&Property],
) -> Result<IndexElement, String> {
    let Some(property) = text(element, "property") else {
        return Err(not_supported(place, "an index of an expression"));
    };
    let is_spatial = match element.attribute("type") {
        None | Some("Binary") => false,
        Some("RTree") => true,
        Some(other) => return Err(not_supported(place, &format!("an index of type {other}"))),
    };
    Ok(IndexElement {
        is_relationship: is_relationship(&property, properties),
        property,
        is_spatial,
        is_ascending: element.attribute("order") != Some("descending"),
    })
}

/// The text with a capital first letter.
pub(super) fn capitalised(text: &str) -> String {
    let mut characters = text.chars();
    let first = characters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(characters).collect()
}

/// A date of the editor. With a text, as in documents of old versions, it is the start of 2001.
fn time<'a>(element: &'a Element, name: &str) -> Option<&'a str> {
    let interval = element.attribute(&name.replace("ValueString", "DateTimeInterval"));
    element.attribute(name).map(|_| "").or(interval)
}

fn default(element: &Element, kind: AttributeKind, place: &str) -> Result<Option<Value>, String> {
    let name = "defaultValueString";
    let text = match kind {
        AttributeKind::Date => time(element, name),
        _ => element.attribute(name),
    };
    let value = text.map(|text| {
        let value = kind.value(text);
        value.map_err(|()| format!("{place}: the default is not a value of its type: {text}"))
    });
    Ok(value.transpose()?.flatten())
}

/// The least and the most that a value can be, and the pattern of a text.
fn limits(element: &Element, kind: AttributeKind, place: &str) -> Result<Vec<Limit>, String> {
    use AttributeKind::{
        Date, Decimal, Double, Float, Integer16, Integer32, Integer64, String as Text,
    };
    if !matches!(
        kind,
        Date | Integer16 | Integer32 | Integer64 | Decimal | Double | Float | Text
    ) {
        return Ok(Vec::new());
    }
    let value = |name: &str| {
        let text = match kind {
            Date => time(element, name),
            _ => element.attribute(name),
        };
        let Some(text) = text else {
            return Ok(None);
        };
        let value = match kind {
            Date => minutes(text),
            Double | Float => number(text).map(Value::Real),
            // Also for a decimal number, where Xcode's tool loses the fraction.
            _ => integer(text).map(Value::Integer),
        };
        value
            .map(Some)
            .ok_or_else(|| format!("{place}: {name} is not a number: {text}"))
    };
    let mut limits = Vec::new();
    limits.extend(value("minValueString")?.map(Limit::Least));
    limits.extend(value("maxValueString")?.map(Limit::Most));
    if kind == Text {
        limits.extend(text(element, "regularExpressionString").map(Limit::Pattern));
    }
    Ok(limits)
}

/// No text is 0.
fn number(text: &str) -> Option<f64> {
    let text = text.trim();
    let number = if text.is_empty() {
        Some(0.0)
    } else {
        text.parse().ok()
    };
    number.filter(|it: &f64| it.is_finite())
}

/// The whole number at the start of a number: 0 of `0.5`, and also 1 of `1e3`, as Xcode's tool
/// reads it.
fn integer(text: &str) -> Option<i64> {
    number(text)?;
    let text = text.trim();
    let is_other = |it: char| !it.is_ascii_digit() && it != '-' && it != '+';
    let end = text.find(is_other).unwrap_or(text.len());
    let whole = &text[..end];
    // The number is `-.5`.
    if matches!(whole, "-" | "+") {
        return Some(0);
    }
    whole
        .parse()
        .ok()
        .or_else(|| number(whole).map(|it| it as i64))
}

/// Dates in the editor have no seconds, and Xcode's tool leaves them out.
fn minutes(text: &str) -> Option<Value> {
    number(text).map(|seconds| Value::Date((seconds / 60.0).floor() * 60.0))
}

impl AttributeKind {
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "Integer 16" => Self::Integer16,
            "Integer 32" => Self::Integer32,
            "Integer 64" => Self::Integer64,
            "Decimal" => Self::Decimal,
            "Double" => Self::Double,
            "Float" => Self::Float,
            "String" => Self::String,
            "Boolean" => Self::Boolean,
            "Date" => Self::Date,
            "Binary" => Self::Binary,
            "UUID" => Self::Uuid,
            "URI" => Self::Uri,
            "Transformable" => Self::Transformable,
            _ => return None,
        })
    }

    /// The number of `NSAttributeType`.
    pub(super) fn number(self) -> i32 {
        match self {
            Self::Undefined => 0,
            Self::Integer16 => 100,
            Self::Integer32 => 200,
            Self::Integer64 => 300,
            Self::Decimal => 400,
            Self::Double => 500,
            Self::Float => 600,
            Self::String => 700,
            Self::Boolean => 800,
            Self::Date => 900,
            Self::Binary => 1000,
            Self::Uuid => 1100,
            Self::Uri => 1200,
            Self::Transformable => 1800,
        }
    }

    /// A default value. The types without one give `None`.
    fn value(self, text: &str) -> Result<Option<Value>, ()> {
        let value = match self {
            Self::Integer16 | Self::Integer32 | Self::Integer64 => {
                integer(text).map(Value::Integer)
            }
            Self::Decimal => Decimal::read(text).map(Value::Decimal),
            Self::Double => number(text).map(Value::Real),
            Self::Float => number(text).map(|it| Value::Real(f64::from(it as f32))),
            Self::String => Some(Value::Text(in_one_line(text))),
            Self::Boolean => yes_or_no(text).map(Value::Boolean),
            Self::Date => minutes(text),
            Self::Undefined | Self::Binary | Self::Uuid | Self::Uri | Self::Transformable => {
                return Ok(None);
            }
        };
        value.map(Some).ok_or(())
    }
}

impl Decimal {
    /// Read a number such as `-12.50` or `1.5e-3`. The mantissa has no zeros at its end, unless the
    /// exponent would be too large.
    pub(super) fn read(text: &str) -> Option<Self> {
        let text = text.trim();
        // This is how the system writes that it is no number.
        let nothing = Self {
            mantissa: 0,
            exponent: 0,
            is_negative: true,
        };
        if text.is_empty() {
            return Some(nothing);
        }
        let is_word = text.ends_with(|it: char| it.is_ascii_alphabetic());
        if is_word || text.parse::<f64>().is_err() {
            return None;
        }
        let is_negative = text.starts_with('-');
        let digits = text.trim_start_matches(['-', '+']);
        let (digits, power) = digits.split_once(['e', 'E']).unwrap_or((digits, "0"));
        let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
        let mut all = format!("{whole}{fraction}");
        let count = all.len();
        // The digits that do not fit are cut off.
        let mut mantissa = all.parse::<u128>();
        while mantissa.is_err() {
            all.pop();
            mantissa = all.parse();
        }
        let mut mantissa = mantissa.ok()?;
        // As in Xcode, the power has a limit, and the exponent must fit without it too.
        let places = i8::try_from((count - all.len()) as i64 - fraction.len() as i64);
        let power = power.parse().ok().filter(|it| (-254..=254).contains(it));
        let exponent = places.ok().zip(power);
        let exponent = exponent.map(|(places, power): (i8, i16)| power + i16::from(places));
        let Some(mut exponent) = exponent.and_then(|it| i8::try_from(it).ok()) else {
            return Some(nothing);
        };
        if mantissa == 0 {
            // A zero keeps its places, but not its sign.
            return Some(Self {
                mantissa: 0,
                exponent: if is_negative { 0 } else { exponent },
                is_negative: false,
            });
        }
        while mantissa % 10 == 0 && exponent < i8::MAX {
            mantissa /= 10;
            exponent += 1;
        }
        Some(Self {
            mantissa,
            exponent,
            is_negative,
        })
    }
}
