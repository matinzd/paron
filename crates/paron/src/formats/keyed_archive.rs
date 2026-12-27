//! What an archive of `NSKeyedArchiver` says, whatever the order of its objects.
//!
//! The objects are in one list and name each other by their places. Two archives with the same
//! values can have them in another order, so they are compared by the way that leads to a value.

use std::collections::{BTreeMap, VecDeque};

use super::plist::{Plist, PlistDict};

/// The place that a value names, when it stands for another object.
fn place(value: &Plist) -> Option<usize> {
    let Plist::Dict(value) = value else {
        return None;
    };
    value.get("CF$UID")?.as_str_value()?.parse().ok()
}

struct Archive<'a> {
    objects: &'a [Plist],
    /// The way to each object that was found.
    found: BTreeMap<usize, String>,
    waiting: VecDeque<(String, &'a PlistDict)>,
    values: BTreeMap<String, String>,
}

/// The values of an archive, each with the keys that lead to it.
///
/// An object that has more than one way to it is where the shortest one leads, and the others name
/// that. One without other objects, such as a date, is at the end of each way: an archive can have
/// it once or a few times.
pub fn values(archive: &Plist) -> Result<BTreeMap<String, String>, String> {
    let Plist::Dict(archive) = archive else {
        return Err("it is not a keyed archive".to_string());
    };
    let (Some(Plist::Array(objects)), Some(Plist::Dict(top))) =
        (archive.get("$objects"), archive.get("$top"))
    else {
        return Err("it is not a keyed archive".to_string());
    };
    let mut archive = Archive {
        objects,
        found: BTreeMap::new(),
        waiting: VecDeque::from([(String::new(), top)]),
        values: BTreeMap::new(),
    };
    while let Some((way, object)) = archive.waiting.pop_front() {
        archive.read(&way, object)?;
    }
    Ok(archive.values)
}

impl<'a> Archive<'a> {
    fn object(&self, place: usize) -> Result<&'a Plist, String> {
        let object = self.objects.get(place);
        object.ok_or_else(|| format!("there is no object {place}"))
    }

    fn class(&self, object: &PlistDict) -> Result<Option<&'a str>, String> {
        let Some(place) = object.get("$class").and_then(place) else {
            return Ok(None);
        };
        Ok(match self.object(place)? {
            Plist::Dict(class) => class.get("$classname").and_then(Plist::as_str_value),
            _ => None,
        })
    }

    fn read(&mut self, way: &str, object: &'a PlistDict) -> Result<(), String> {
        let class = self.class(object)?;
        if let Some(class) = class {
            self.values.insert(format!("{way} is"), class.to_string());
        }
        let list = |key: &str| match object.get(key) {
            Some(Plist::Array(items)) => items.as_slice(),
            _ => &[],
        };
        let (keys, items) = (list("NS.keys"), list("NS.objects"));
        let is_set = class.is_some_and(|it| it.ends_with("Set"));
        let mut members = Vec::new();
        for (index, item) in items.iter().enumerate() {
            let name = match keys.get(index).and_then(place) {
                Some(key) => self.object(key)?.as_str_value().unwrap_or("?").to_string(),
                None if is_set => String::new(),
                None => index.to_string(),
            };
            if is_set {
                members.push(self.text(item)?);
            } else {
                self.add(format!("{way}/{name}"), item)?;
            }
        }
        // The order in a set has no meaning.
        if is_set {
            members.sort();
            self.values.insert(way.to_string(), members.join(", "));
        }
        for (key, value) in object.entries() {
            if !["$class", "NS.keys", "NS.objects"].contains(&key.as_str()) {
                self.add(format!("{way}/{key}"), value)?;
            }
        }
        Ok(())
    }

    /// Whether an object leads to no other one.
    fn is_simple(&self, object: &PlistDict) -> bool {
        let entries = object.entries().iter().filter(|(key, _)| key != "$class");
        let mut values = entries.flat_map(|(_, value)| match value {
            Plist::Array(items) => items.as_slice(),
            value => std::slice::from_ref(value),
        });
        values.all(|value| match place(value) {
            Some(place) => !matches!(self.objects.get(place), Some(Plist::Dict(_))),
            None => true,
        })
    }

    fn add(&mut self, way: String, value: &'a Plist) -> Result<(), String> {
        if let Some(place) = place(value)
            && let Plist::Dict(object) = self.object(place)?
            && (self.is_simple(object) || !self.found.contains_key(&place))
        {
            self.found.insert(place, way.clone());
            self.waiting.push_back((way, object));
            return Ok(());
        }
        let text = self.text(value)?;
        self.values.insert(way, text);
        Ok(())
    }

    /// A value in one line, or the way to an object that was found before.
    fn text(&self, value: &Plist) -> Result<String, String> {
        let value = match place(value) {
            Some(place) => match (self.found.get(&place), self.object(place)?) {
                (Some(way), _) => return Ok(format!("@{way}")),
                (None, value) => value,
            },
            None => value,
        };
        Ok(match value {
            Plist::String(text) => format!("{text:?}"),
            Plist::Scalar(_, text) => text.clone(),
            Plist::Bool(value) => value.to_string(),
            value => format!("{value:?}"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::values;
    use crate::formats::plist::parse_any;

    /// An archive with these objects, the first of which is at the place 1.
    fn read(objects: &str) -> Result<Vec<String>, String> {
        let text = format!(
            "{{ \"$top\" = {{ root = {{ \"CF$UID\" = 1; }}; }}; \"$objects\" = (\"$null\", {objects}); }}"
        );
        let all = values(&parse_any(text.as_bytes()).unwrap())?;
        Ok(all
            .iter()
            .map(|(way, it)| format!("{way} = {it}"))
            .collect())
    }

    fn uid(place: usize) -> String {
        format!("{{ \"CF$UID\" = {place}; }}")
    }

    #[test]
    fn the_order_of_the_objects_has_no_meaning() {
        let (one, two, three) = (uid(1), uid(2), uid(3));
        let first = format!("{{ name = {two}; me = {one}; no = {}; }}, Anna", uid(0));
        let second = format!(
            "{{ name = {three}; me = {one}; no = {}; }}, Bert, Anna",
            uid(0)
        );
        let expected = [
            "/root/me = @/root",
            "/root/name = \"Anna\"",
            "/root/no = \"$null\"",
        ];
        assert_eq!(read(&first).unwrap(), expected);
        assert_eq!(read(&second).unwrap(), expected);
    }

    #[test]
    fn a_set_has_no_order_and_a_dictionary_has_its_keys() {
        let set = format!(
            "{{ \"$class\" = {}; \"NS.objects\" = ({}, {}); }}, {{ \"$classname\" = NSSet; }}, b, a",
            uid(2),
            uid(3),
            uid(4)
        );
        assert_eq!(
            read(&set).unwrap(),
            ["/root = \"a\", \"b\"", "/root is = NSSet"]
        );
        let dictionary = format!(
            "{{ \"NS.keys\" = ({}); \"NS.objects\" = ({}); }}, key, value",
            uid(2),
            uid(3)
        );
        assert_eq!(read(&dictionary).unwrap(), ["/root/key = \"value\""]);
    }

    #[test]
    fn an_object_without_others_can_be_there_once_or_twice() {
        let list = |places: [usize; 2]| {
            let [a, b] = places.map(uid);
            format!("{{ \"NS.objects\" = ({a}, {b}); }}")
        };
        let date = "{ time = 1; }";
        let expected = ["/root/0/time = \"1\"", "/root/1/time = \"1\""];
        let once = format!("{}, {date}", list([2, 2]));
        assert_eq!(read(&once).unwrap(), expected);
        let twice = format!("{}, {date}, {date}", list([2, 3]));
        assert_eq!(read(&twice).unwrap(), expected);
    }

    #[test]
    fn a_place_that_is_not_there_is_an_error() {
        let error = read(&format!("{{ it = {}; }}", uid(9))).unwrap_err();
        assert_eq!(error, "there is no object 9");
        let error = values(&parse_any(b"{ a = b; }").unwrap()).unwrap_err();
        assert_eq!(error, "it is not a keyed archive");
    }
}
