//! The data models that a mapping model has in itself.
//!
//! Each is a keyed archive of the objects of Xcode's editor. Only what decides about a migration is
//! read: the entities, their properties, and what the version hashes are made of.

use std::collections::BTreeMap;

use super::archive::{Archive, Id, NOTHING, integer};
use super::model::{
    Attribute, AttributeKind, Code, Content, Entity, Model, Property, Relationship, Spotlight,
};
use crate::formats::plist::{MAX_DEPTH, Plist, PlistDict, Scalar, parse_any};

/// The settings of the editor that nothing here depends on.
const UNUSED: &[&str] = &[
    "XDPMCompoundIndexes",
    "XD_PAttK_defaultValueAsString",
    "XD_PAttK_maxValueString",
    "XD_PAttK_minValueString",
    "XD_PAttK_regularExpressionString",
    "XD_PAttK_valueTransformerName",
    "XD_PPSK_elementID",
    "XD_PPSK_isIndexed",
    "XD_PPSK_isSpotlightIndexed",
    "XD_PPSK_isStoredInTruthFile",
    "XD_PPSK_userInfo",
    "XD_PRK_deleteRule",
    "XD_PRK_isToMany",
    "XD_PSK_classMapping",
    "XD_PSK_elementID",
    "XD_PSK_entityClassName",
    "XD_PSK_fetchRequestsArray",
    "XD_PSK_userInfo",
];

/// The classes that an expression can have. What is in others is not known.
const IN_EXPRESSIONS: &[&str] = &[
    "NSArray",
    "NSConstantValueExpression",
    "NSDate",
    "NSFunctionExpression",
    "NSKeyPathExpression",
    "NSKeyPathSpecifierExpression",
    "NSMutableArray",
    "NSSelfExpression",
    "NSVariableExpression",
];

/// A keyed archive that was read.
pub(super) struct Embedded {
    objects: Vec<Plist>,
    root: Plist,
}

fn place(value: &Plist) -> Option<usize> {
    let Plist::Dict(value) = value else {
        return None;
    };
    value.get("CF$UID")?.as_str_value()?.parse().ok()
}

impl Embedded {
    pub(super) fn read(data: &[u8]) -> Result<Self, String> {
        let unknown = || "it is not a keyed archive".to_string();
        let Plist::Dict(archive) = parse_any(data)? else {
            return Err(unknown());
        };
        let (Some(Plist::Array(objects)), Some(Plist::Dict(top))) =
            (archive.get("$objects"), archive.get("$top"))
        else {
            return Err(unknown());
        };
        Ok(Self {
            objects: objects.clone(),
            root: top.get("root").ok_or_else(unknown)?.clone(),
        })
    }

    /// The value itself, or the object that it names. The first object stands for nothing.
    fn get<'a>(&'a self, value: &'a Plist) -> Option<&'a Plist> {
        match place(value) {
            Some(0) => None,
            Some(place) => self.objects.get(place),
            None => Some(value),
        }
    }

    fn field<'a>(&'a self, object: &'a PlistDict, key: &str) -> Option<&'a Plist> {
        self.get(object.get(key)?)
    }

    fn child<'a>(&'a self, object: &'a PlistDict, key: &str) -> Result<&'a PlistDict, String> {
        match self.field(object, key) {
            Some(Plist::Dict(child)) => Ok(child),
            _ => Err(format!("an object has no {key}")),
        }
    }

    fn class<'a>(&'a self, object: &'a PlistDict) -> Option<&'a str> {
        let class = self.child(object, "$class").ok()?;
        class.get("$classname")?.as_str_value()
    }

    fn list<'a>(&'a self, object: &'a PlistDict, key: &str) -> Vec<&'a Plist> {
        let Some(Plist::Array(items)) = object.get(key) else {
            return Vec::new();
        };
        items.iter().filter_map(|it| self.get(it)).collect()
    }

    /// The text of an object, which can be a string that was made to be changed.
    fn text<'a>(&'a self, value: &'a Plist) -> Option<&'a str> {
        match value {
            Plist::Dict(object) => object.get("NS.string")?.as_str_value(),
            value => value.as_str_value(),
        }
    }

    fn name<'a>(&'a self, object: &'a PlistDict) -> Result<&'a str, String> {
        let name = self.field(object, "_name").and_then(|it| self.text(it));
        name.ok_or_else(|| "an object has no name".to_string())
    }

    /// The objects of a dictionary, with their names.
    fn entries<'a>(&'a self, map: &'a PlistDict) -> Vec<(&'a str, &'a Plist)> {
        let (Some(Plist::Array(keys)), Some(Plist::Array(objects))) =
            (map.get("NS.keys"), map.get("NS.objects"))
        else {
            return Vec::new();
        };
        let entries = keys.iter().zip(objects);
        let entries =
            entries.filter_map(|(key, it)| Some((self.text(self.get(key)?)?, self.get(it)?)));
        entries.collect()
    }

    /// The objects that the editor keeps in an object under `key`.
    fn members<'a>(
        &'a self,
        object: &'a PlistDict,
        key: &str,
    ) -> Result<Vec<&'a PlistDict>, String> {
        let members = self.entries(self.child(object, key)?).into_iter();
        let members = members.map(|(name, member)| match member {
            Plist::Dict(member) => Ok(member),
            _ => Err(format!("{name} is not an object")),
        });
        members.collect()
    }

    fn settings<'a>(&'a self, object: &'a PlistDict) -> Result<Settings<'a>, String> {
        let mut values = BTreeMap::new();
        for group in self.members(object, "XDBucketForStereotypesstorage")? {
            for setting in self.members(group, "XDBucketForOwnedAttributesstorage")? {
                if let Some(value) = self.field(setting, "_default") {
                    values.insert(self.name(setting)?, value);
                }
            }
        }
        Ok(Settings {
            archive: self,
            values,
        })
    }

    pub(super) fn model(&self) -> Result<Model, String> {
        let Some(Plist::Dict(root)) = self.get(&self.root) else {
            return Err("it has no model".to_string());
        };
        let package = self.child(root, "_xd_rootPackage")?;
        let objects = self.members(package, "XDBucketForClassesstorage")?;
        let names = objects.iter().map(|it| self.name(it));
        let names = names.collect::<Result<Vec<_>, _>>()?;
        let mut entities = Vec::new();
        for (object, name) in objects.iter().zip(&names) {
            let entity = self.entity(object, name, &names);
            entities.push(entity.map_err(|error| format!("{name}: {error}"))?);
        }
        let mut model = Model {
            identifier: String::new(),
            is_objective_c: false,
            entities,
            configurations: Vec::new(),
            warnings: Vec::new(),
        };
        model.connect();
        model.check_parents()?;
        Ok(model)
    }

    fn entity(&self, object: &PlistDict, name: &str, names: &[&str]) -> Result<Entity, String> {
        let mut settings = self.settings(object)?;
        // Old versions of the editor leave this out when an entity has no parent.
        let parents = match self.field(object, "XDBucketForGeneralizationsstorage") {
            Some(Plist::Dict(links)) => self.list(links, "NS.objects"),
            _ => Vec::new(),
        };
        let parent = match parents[..] {
            [] => None,
            [Plist::Dict(link)] => {
                Some(position(names, self.name(self.child(link, "_general")?)?)?)
            }
            _ => return Err("it has more than one parent".to_string()),
        };
        let mut properties = Vec::new();
        for object in self.members(object, "XDBucketForOwnedAttributesstorage")? {
            let name = self.name(object)?;
            let property = self.property(object, name, names);
            properties.extend(property.map_err(|error| format!("{name}: {error}"))?);
        }
        let entity = Entity {
            name: name.to_string(),
            class: None,
            module: None,
            code: Code::Nothing,
            is_abstract: settings.flag("XD_PSK_isAbstract"),
            parent,
            old_name: None,
            hash_modifier: settings.text("XD_PSK_versionHashModifier"),
            properties,
            indexes: Vec::new(),
            unique: settings.lists("XDPMUniquenessConstraints")?,
            user_info: Vec::new(),
        };
        settings.finish()?;
        Ok(entity)
    }

    /// A property, unless it is a fetched one, which no store has.
    fn property(
        &self,
        object: &PlistDict,
        name: &str,
        names: &[&str],
    ) -> Result<Option<Property>, String> {
        let mut settings = self.settings(object)?;
        let content = match self.class(object) {
            Some("XDPMAttribute") => {
                let number = settings.number("XD_PAttK_attributeType")?;
                let kind = AttributeKind::from_number(number)
                    .ok_or_else(|| format!("the attribute type {number} is not supported"))?;
                Content::Attribute(Attribute {
                    kind,
                    class: None,
                    transformer: None,
                    default: None,
                    written: None,
                    limits: Vec::new(),
                    is_scalar: None,
                    is_external: settings.flag("XD_PAttK_allowsExternalBinaryDataStorage"),
                    stays_in_history: false,
                    is_encrypted: false,
                })
            }
            Some("XDPMRelationship") => {
                let object = |key| match settings.values.get(key) {
                    Some(Plist::Dict(object)) => Some(object),
                    _ => None,
                };
                let destination = object("XD_PRK_destination").ok_or("it has no destination")?;
                let destination = position(names, self.name(destination)?)?;
                let inverse = match object("XD_PRK_inverseRelationship") {
                    Some(inverse) => {
                        let owner = self.name(self.child(inverse, "_owner")?)?;
                        Some((position(names, owner)?, self.name(inverse)?.to_string()))
                    }
                    None => None,
                };
                let (inverse_entity, inverse_name) = inverse.unzip();
                settings.values.remove("XD_PRK_destination");
                settings.values.remove("XD_PRK_inverseRelationship");
                Content::Relationship(Relationship {
                    destination,
                    inverse_entity,
                    inverse_name,
                    inverse: None,
                    least: settings.number("XD_PRK_minCount")?,
                    most: settings.number("XD_PRK_maxCount")?,
                    is_to_many: settings.flag("XD_PRK_isToMany"),
                    is_ordered: settings.flag("XD_PRK_ordered"),
                    delete_rule: 0,
                })
            }
            Some("XDPMFetchedProperty") => return Ok(None),
            other => return Err(format!("the kind {other:?} is not supported")),
        };
        let property = Property {
            name: name.to_string(),
            is_optional: settings.flag("XD_PPSK_isOptional"),
            is_transient: settings.flag("XD_PPSK_isTransient"),
            spotlight: Spotlight {
                is_indexed: false,
                has_files: false,
            },
            old_name: None,
            hash_modifier: settings.text("XD_PPSK_versionHashModifier"),
            user_info: Vec::new(),
            content,
        };
        settings.finish()?;
        Ok(Some(property))
    }

    /// The archive of a dictionary with only texts.
    pub(super) fn texts(&self) -> Result<Vec<(String, String)>, String> {
        let Some(Plist::Dict(map)) = self.get(&self.root) else {
            return Err("it is not a dictionary".to_string());
        };
        let entries = self.entries(map).into_iter().map(|(key, value)| {
            let value = self.text(value);
            let value = value.ok_or_else(|| format!("the value of {key} is not a text"))?;
            Ok((key.to_string(), value.to_string()))
        });
        entries.collect()
    }

    /// Write the expression that this archive has into `archive`.
    ///
    /// `mapc` makes a text of it and reads that again, so some values and lists have another type.
    pub(super) fn copy_expression(&self, archive: &mut Archive) -> Result<Id, String> {
        let mut copied = BTreeMap::new();
        self.copy(&self.root, archive, &mut copied, 0)
    }

    fn copy(
        &self,
        value: &Plist,
        archive: &mut Archive,
        copied: &mut BTreeMap<usize, Id>,
        depth: usize,
    ) -> Result<Id, String> {
        let from = place(value).ok_or("the expression is not an object")?;
        if let Some(id) = copied.get(&from) {
            return Ok(*id);
        }
        if depth > MAX_DEPTH {
            return Err("the expression is nested too deeply".to_string());
        }
        let object = match self.get(value) {
            None => return Ok(NOTHING),
            Some(Plist::Dict(object)) => object,
            Some(Plist::String(text)) => return Ok(archive.text(text)),
            Some(value) => return Ok(archive.add(as_written(value))),
        };
        let class = self.class(object).unwrap_or_default();
        let Some(class) = IN_EXPRESSIONS.iter().find(|it| **it == class) else {
            return Err(format!(
                "an expression with the class {class} is not supported"
            ));
        };
        let class = match *class {
            "NSArray" => "NSMutableArray",
            class => class,
        };
        let id = archive.reserve();
        copied.insert(from, id);
        let mut fields = Vec::new();
        for (key, value) in object.entries().iter().filter(|(key, _)| key != "$class") {
            let value = match value {
                Plist::Array(items) => {
                    let items = items.iter();
                    let items = items.map(|it| self.copy(it, archive, copied, depth + 1));
                    let items = items.map(|it| it.map(Plist::from));
                    Plist::Array(items.collect::<Result<_, _>>()?)
                }
                value if place(value).is_some() => {
                    self.copy(value, archive, copied, depth + 1)?.into()
                }
                value => value.clone(),
            };
            // The value `nil`.
            let key = match key.as_str() {
                "NSConstantValue" if place(&value) == Some(0) => "NSConstantValueClassName",
                key => key,
            };
            fields.push((key, value));
        }
        archive.write(id, class, fields);
        Ok(id)
    }
}

/// The number that `mapc` reads in the text of a value: 1 for true and for 1.0.
fn as_written(value: &Plist) -> Plist {
    match value {
        Plist::Bool(value) => integer(*value),
        Plist::Scalar(Scalar::Real, text) => match text.parse::<f64>() {
            Ok(number) if number.fract() == 0.0 && number.abs() < 1e16 => integer(number as i64),
            _ => value.clone(),
        },
        value => value.clone(),
    }
}

fn position(names: &[&str], name: &str) -> Result<usize, String> {
    let found = names.iter().position(|it| *it == name);
    found.ok_or_else(|| format!("there is no entity {name}"))
}

/// The settings of an object, by the names that the editor gives them.
struct Settings<'a> {
    archive: &'a Embedded,
    values: BTreeMap<&'a str, &'a Plist>,
}

impl Settings<'_> {
    fn flag(&mut self, key: &str) -> bool {
        let value = self.values.remove(key);
        value.and_then(Plist::as_bool_value).unwrap_or(false)
    }

    /// A text that says something.
    fn text(&mut self, key: &str) -> Option<String> {
        let text = self.values.remove(key);
        let text = text.and_then(|it| self.archive.text(it));
        text.filter(|it| !it.is_empty()).map(str::to_string)
    }

    fn number(&mut self, key: &str) -> Result<i32, String> {
        let number = self.values.remove(key).and_then(Plist::as_str_value);
        let number = number.and_then(|it| it.parse().ok());
        number.ok_or_else(|| format!("{key} is not a number"))
    }

    fn lists(&mut self, key: &str) -> Result<Vec<Vec<String>>, String> {
        let Some(Plist::Dict(lists)) = self.values.remove(key) else {
            return Ok(Vec::new());
        };
        let lists = self.archive.list(lists, "NS.objects").into_iter();
        let lists = lists.map(|list| {
            let Plist::Dict(list) = list else {
                return Err(format!("{key} has something other than lists"));
            };
            let texts = self.archive.list(list, "NS.objects").into_iter();
            let texts = texts.map(|it| self.archive.text(it).map(str::to_string));
            let texts: Option<Vec<_>> = texts.collect();
            texts.ok_or_else(|| format!("{key} has something other than names"))
        });
        lists.collect()
    }

    /// Refuse a setting that nobody asked for and that says something.
    fn finish(self) -> Result<(), String> {
        let says_nothing = |value: &Plist| match value {
            Plist::Bool(value) => !value,
            value => self.archive.text(value).is_some_and(str::is_empty),
        };
        let mut left = self.values.iter();
        match left.find(|(key, value)| !UNUSED.contains(key) && !says_nothing(value)) {
            Some((key, _)) => Err(format!("the setting {key} is not supported")),
            None => Ok(()),
        }
    }
}
