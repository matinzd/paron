//! The names that files have in the app, where they are not the ones on this disk.
//!
//! Swift Build names a result after its source. A Mac finds a file by both forms of its accents, so
//! the description names the one for the app. On Linux only one of them is there, so the file gets a
//! link with the other one.

use std::collections::BTreeMap;
use std::fs;
use std::io::{ErrorKind, Result};
use std::os::unix::fs::{MetadataExt, symlink};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::pif::OtherName;

/// Put the names for the app into the description, with links in `folder` where the disk needs them.
pub fn link(objects: &mut Value, names: &BTreeMap<String, OtherName>, folder: &Path) -> Result<()> {
    let mut links = BTreeMap::new();
    for (guid, OtherName { path, name }) in names {
        let beside = path.with_file_name(name);
        let link = if is_same(path, &beside) {
            beside
        } else {
            make(path, name, folder)?
        };
        links.insert(guid.as_str(), link);
    }
    let projects = objects.as_array_mut().into_iter().flatten();
    let mut nodes: Vec<&mut Value> = projects
        .filter_map(|it| it["contents"].get_mut("groupTree"))
        .collect();
    while let Some(node) = nodes.pop() {
        if let Some(link) = node["guid"].as_str().and_then(|it| links.get(it)) {
            node["path"] = json!(link);
            node["sourceTree"] = json!("<absolute>");
        }
        let children = node.get_mut("children").and_then(Value::as_array_mut);
        nodes.extend(children.into_iter().flatten());
    }
    Ok(())
}

/// Whether both names lead to one file. Two files can have them on Linux.
fn is_same(one: &Path, other: &Path) -> bool {
    let file = |path| fs::metadata(path).map(|it| (it.dev(), it.ino()));
    matches!((file(one), file(other)), (Ok(one), Ok(other)) if one == other)
}

/// A link with `name` to `path`. Files with the same name can be in several folders.
fn make(path: &Path, name: &str, folder: &Path) -> Result<PathBuf> {
    let hash = crate::sign::sha256(path.as_os_str().as_encoded_bytes());
    let hash: String = hash[..8].iter().map(|it| format!("{it:02x}")).collect();
    let mut folder = folder.join(hash);
    // Swift Build reads the language of a file from its path.
    let parent = path.parent().and_then(Path::file_name);
    if let Some(language) = parent.filter(|it| Path::new(it).extension() == Some("lproj".as_ref()))
    {
        folder.push(language);
    }
    let link = folder.join(name);
    match fs::read_link(&link) {
        // It stays as it is, so that the next build has nothing to do.
        Ok(target) if target == path => return Ok(link),
        Err(error) if error.kind() != ErrorKind::NotFound => return Err(error),
        Ok(_) => fs::remove_file(&link)?,
        Err(_) => {}
    }
    fs::create_dir_all(&folder)?;
    symlink(path, &link)?;
    Ok(link)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_gets_a_link_with_its_name_in_the_app() {
        let folder = std::env::temp_dir().join(format!("paron_names_{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        fs::create_dir(folder.join("de.lproj")).unwrap();
        let path = folder.join("de.lproj/Caf\u{e9}.txt");
        fs::write(&path, "x").unwrap();
        let name = "Cafe\u{301}.txt".to_string();
        let names = [("F".to_string(), OtherName { path, name })].into();
        let file = json!({"guid": "F", "path": "de.lproj/Caf\u{e9}.txt", "sourceTree": "<group>"});
        let other = json!({"guid": "A", "path": "a.txt", "sourceTree": "<group>"});
        let tree = json!({"guid": "G", "children": [{"guid": "H", "children": [file, other]}]});
        let mut objects = json!([
            {"type": "workspace", "contents": {}},
            {"type": "project", "contents": {"groupTree": tree}},
        ]);
        let before = objects.clone();
        // The second time, the link is there already.
        for _ in 0..2 {
            objects = before.clone();
            link(&mut objects, &names, &folder.join("names")).unwrap();
        }
        let children = &objects[1]["contents"]["groupTree"]["children"][0]["children"];
        let link = Path::new(children[0]["path"].as_str().unwrap());
        let is_link = !folder.join("de.lproj/Cafe\u{301}.txt").exists();
        assert_eq!(link.starts_with(folder.join("names")), is_link, "{link:?}");
        assert!(link.ends_with("de.lproj/Cafe\u{301}.txt"), "{link:?}");
        assert_eq!(fs::read_to_string(link).unwrap(), "x");
        assert_eq!(children[0]["sourceTree"], "<absolute>");
        assert_eq!(
            children[1],
            before[1]["contents"]["groupTree"]["children"][0]["children"][1]
        );
        fs::remove_dir_all(&folder).unwrap();
    }
}
