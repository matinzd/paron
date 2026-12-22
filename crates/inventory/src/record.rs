//! What Apple's tools accept, as a file: one line for each thing, tab-separated.
//!
//! It holds names and short fingerprints, and nothing of Apple's own files, so it
//! can be kept in the repository and read where there is no Xcode.

use crate::probe::{Element, Elements, Place};

/// One property of an element, written one way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    pub element: String,
    pub property: String,
    /// The attribute or the child that sets it.
    pub written: String,
    pub print: String,
}

/// A feature of a storyboard that is not an element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feature {
    pub group: String,
    pub name: String,
    pub print: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Record {
    /// The version of Xcode that was asked.
    pub xcode: String,
    pub elements: Elements,
    /// The fingerprint of each element on its own.
    pub prints: Vec<(String, String)>,
    pub settings: Vec<Setting>,
    /// What the inspector of an element offers, and no probe could set.
    pub unconfirmed: Vec<(String, String)>,
    pub features: Vec<Feature>,
    /// The folder extensions of an asset catalogue.
    pub sets: Vec<String>,
    /// The options of `xcodebuild`.
    pub options: Vec<String>,
    pub products: Vec<String>,
    /// A compiler of Xcode, and the extension of a file that it compiles.
    pub files: Vec<(String, String)>,
    /// A specification file, and a build setting that it declares.
    pub build_settings: Vec<(String, String)>,
    /// The build settings that Xcode writes into a new project.
    pub new_project: Vec<String>,
}

impl Record {
    pub fn write(&self) -> String {
        let mut lines = vec![format!("xcode\t{}", self.xcode)];
        let mut line = |fields: &[&str]| lines.push(fields.join("\t"));
        for (name, print) in &self.prints {
            let element = &self.elements[name];
            let place = element.place.to_string();
            line(&[
                "element",
                name,
                &element.class,
                &place,
                print,
                &element.always,
                &element.inside,
            ]);
        }
        for setting in &self.settings {
            line(&[
                "setting",
                &setting.element,
                &setting.property,
                &setting.print,
                &setting.written,
            ]);
        }
        for (element, property) in &self.unconfirmed {
            line(&["unconfirmed", element, property]);
        }
        for feature in &self.features {
            line(&["feature", &feature.group, &feature.name, &feature.print]);
        }
        for name in &self.sets {
            line(&["set", name]);
        }
        for name in &self.options {
            line(&["option", name]);
        }
        for name in &self.products {
            line(&["product", name]);
        }
        for (tool, extension) in &self.files {
            line(&["file", tool, extension]);
        }
        for (area, name) in &self.build_settings {
            line(&["build-setting", area, name]);
        }
        for name in &self.new_project {
            line(&["new-project", name]);
        }
        lines.join("\n") + "\n"
    }

    pub fn read(text: &str) -> Result<Record, String> {
        let mut record = Record::default();
        for (number, line) in text.lines().enumerate() {
            let fields: Vec<&str> = line.split('\t').collect();
            let own = |text: &str| text.to_string();
            match fields[..] {
                ["xcode", version] => record.xcode = own(version),
                ["element", name, class, place, print, always, inside] => {
                    let element = Element {
                        name: own(name),
                        class: own(class),
                        place: Place::parse(place)?,
                        always: own(always),
                        inside: own(inside),
                    };
                    record.elements.insert(own(name), element);
                    record.prints.push((own(name), own(print)));
                }
                ["setting", element, property, print, written] => record.settings.push(Setting {
                    element: own(element),
                    property: own(property),
                    written: own(written),
                    print: own(print),
                }),
                ["unconfirmed", element, property] => {
                    record.unconfirmed.push((own(element), own(property)));
                }
                ["feature", group, name, print] => record.features.push(Feature {
                    group: own(group),
                    name: own(name),
                    print: own(print),
                }),
                ["set", name] => record.sets.push(own(name)),
                ["option", name] => record.options.push(own(name)),
                ["product", name] => record.products.push(own(name)),
                ["new-project", name] => record.new_project.push(own(name)),
                ["file", tool, extension] => record.files.push((own(tool), own(extension))),
                ["build-setting", area, name] => {
                    record.build_settings.push((own(area), own(name)));
                }
                _ => return Err(format!("line {}: `{line}` is not understood", number + 1)),
            }
        }
        Ok(record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_reads_back_as_it_was_written() {
        let text = "xcode\t27.2 (27B52)\n\
                    element\tlabel\tUILabel\tview\t0a\ttext=\"A\"\t<rect key=\"frame\"/>\n\
                    setting\tlabel\ttext\t0b\ttext=\"Text\"\n\
                    unconfirmed\tlabel\tlineBreakMode\n\
                    feature\tsegue\tshow\t0c\n\
                    set\timageset\n\
                    option\t-project\n\
                    product\tcom.apple.product-type.tool\n\
                    file\tSwift\tswift\n\
                    build-setting\tSwift\tSWIFT_VERSION\n\
                    new-project\tSWIFT_VERSION\n";
        let record = Record::read(text).expect("reads");
        assert_eq!(record.elements["label"].place, Place::View);
        assert_eq!(record.write(), text);
        Record::read("something\telse\n").unwrap_err();
    }
}
