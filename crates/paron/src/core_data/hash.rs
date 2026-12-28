//! The hashes by which Core Data finds the version of a model that a store was written with.
//!
//! All are SHA-256, of texts in UTF-8 and of numbers with the lowest byte first.

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use super::model::{Content, Model, Property, Relationship, lineage};
use crate::sign::sha256;

/// The hash of the entity at `index`, which has the ones of its parent and of what it inherits.
pub(super) fn entity(model: &Model, index: usize) -> [u8; 32] {
    let entity = &model.entities[index];
    let mut data = entity.name.as_bytes().to_vec();
    data.push(entity.is_abstract.into());
    if let Some(parent) = entity.parent {
        data.extend(self::entity(model, parent));
    }
    let mut properties = Vec::new();
    let owners = std::iter::successors(Some(index), |it| model.entities[*it].parent);
    for owner in owners {
        let all = model.entities[owner].properties.iter().enumerate();
        let stored = all.filter(|(_, it)| !it.is_transient);
        properties.extend(stored.map(|(place, it)| (it, (owner, place))));
    }
    properties.sort_by_cached_key(|(it, _)| in_order(&it.name));
    for (property, place) in properties {
        let inverse = match &property.content {
            Content::Relationship(it) => inverse(model, index, place, it),
            Content::Attribute(_) => None,
        };
        data.extend(self::property(model, property, inverse));
    }
    data.extend(entity.hash_modifier.iter().flat_map(|it| it.bytes()));
    let mut constraints: Vec<String> = entity.unique.iter().map(|it| it.join(".")).collect();
    constraints.sort_by_cached_key(|it| in_order(it));
    data.extend(constraints.concat().bytes());
    sha256(&data)
}

/// The hash of the whole model.
pub(super) fn checksum(model: &Model) -> [u8; 32] {
    let mut entities: Vec<usize> = (0..model.entities.len()).collect();
    entities.sort_by_cached_key(|index| in_order(&model.entities[*index].name));
    let hashes = entities.iter().flat_map(|index| entity(model, *index));
    sha256(&hashes.collect::<Vec<u8>>())
}

fn property(model: &Model, property: &Property, inverse: Option<&str>) -> [u8; 32] {
    let mut data = property.name.as_bytes().to_vec();
    data.extend([property.is_optional.into(), 0]);
    data.extend(property.hash_modifier.iter().flat_map(|it| it.bytes()));
    let mut data = sha256(&data).to_vec();
    match &property.content {
        Content::Attribute(it) => {
            data.extend(it.kind.number().to_le_bytes());
            let choices = [it.is_external, it.stays_in_history];
            data.extend(choices.iter().filter(|it| **it).map(|_| 1));
        }
        Content::Relationship(it) => {
            data.extend(model.entities[it.destination].name.bytes());
            data.extend(inverse.unwrap_or_default().bytes());
            data.extend(it.most.to_le_bytes());
            data.extend(it.least.to_le_bytes());
            if it.is_ordered {
                data.extend([1, 0]);
            }
        }
    }
    sha256(&data)
}

/// The name of the inverse in the hash of `entity`, for the relationship at `place`.
///
/// One that is its own inverse has none. An entity that inherits the relationship has only a name
/// that the destination knows, and the inverse can be in another entity.
fn inverse<'a>(
    model: &'a Model,
    entity: usize,
    place: (usize, usize),
    relationship: &Relationship,
) -> Option<&'a str> {
    let (holder, index) = relationship.inverse.filter(|it| *it != place)?;
    let name = &model.entities[holder].properties[index].name;
    let is_known = || {
        let destination = &model.entities[relationship.destination];
        let properties = lineage(&model.entities, destination).flat_map(|it| &it.properties);
        let mut relationships =
            properties.filter(|it| matches!(it.content, Content::Relationship(_)));
        relationships.any(|it| it.name == *name)
    };
    (place.0 == entity || is_known()).then_some(name)
}

/// The key for the order of names: `B`, `_a`, `a10`, `a9`, `e`, `é`, `f`.
fn in_order(name: &str) -> String {
    name.nfd().collect()
}

/// Whether Core Data has no fixed order for two names, such as `reçu` and `référence`.
///
/// Its comparison of texts can then give another result when the texts change places. This is where
/// one name has an accent, and the other one has a new letter with an accent. It also skips what is
/// the same at the start, which matters for the order of several accents on one letter.
pub(super) fn has_no_order(one: &str, other: &str) -> bool {
    if one.is_ascii() && other.is_ascii() {
        return false;
    }
    let same = one.chars().zip(other.chars());
    let same = same.take_while(|(one, other)| one == other);
    let start = same.map(|(it, _)| it.len_utf8()).sum::<usize>();
    let order = one[start..].nfd().cmp(other[start..].nfd());
    if order != one.nfd().cmp(other.nfd()) {
        return true;
    }
    let is_accent = |letter: &char| {
        // The later parts of a Korean syllable are like accents.
        is_combining_mark(*letter) || matches!(letter, '\u{1160}'..='\u{11ff}')
    };
    let [ones, others] = [one, other].map(|it| it.nfd().collect::<Vec<char>>());
    let same = ones.iter().zip(&others);
    let start = same.take_while(|(one, other)| one == other).count();
    match (&ones[start..], &others[start..]) {
        ([], []) => one != other,
        ([accent, ..], [letter, next, ..]) | ([letter, next, ..], [accent, ..])
            if is_accent(accent) && !is_accent(letter) =>
        {
            start > 0 && is_accent(next)
        }
        _ => false,
    }
}
