//! The folder with the compiled modules of the SDK, which all builds share.
//!
//! Each other set of options, such as the macros of a project, gives all modules new names. Swift
//! Build removes only the ones of C that nothing used for four days, so many projects can fill the
//! disk.

use std::fs::{self, File, TryLockError};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// The size that the folder can have at the start of a build. A set of modules needs about 60 MB.
pub const LIMIT: u64 = 10_000_000_000;

/// The modules that Swift Build plans and compiles itself.
pub const EXPLICIT: &str = "explicit";
/// The modules that a compiler makes when it needs them.
pub const IMPLICIT: &str = "implicit";

/// Start to use `folder`, as long as the file is open: a build does not make a module again that
/// disappears after it looked for it. If the modules need more than `limit` bytes and no other
/// build uses them, this removes all of them. One that stays could need one that does not.
pub fn open(folder: &Path, limit: u64) -> io::Result<File> {
    fs::create_dir_all(folder)?;
    let lock = File::create(folder.join("lock"))?;
    match lock.try_lock() {
        Ok(()) => {
            empty_above(limit, &[EXPLICIT, IMPLICIT].map(|name| folder.join(name)))?;
            lock.unlock()?;
        }
        Err(TryLockError::WouldBlock) => {}
        Err(TryLockError::Error(error)) => return Err(error),
    }
    lock.lock_shared()?;
    Ok(lock)
}

fn empty_above(limit: u64, folders: &[PathBuf]) -> io::Result<()> {
    let mut size = 0;
    for folder in folders {
        size += size_of(folder)?;
    }
    if size <= limit {
        return Ok(());
    }
    eprintln!(
        "paron: note: the compiled modules of the SDK need {} GB, so paron removes them. This \
         build compiles the ones that it needs again",
        size / 1_000_000_000
    );
    for folder in folders {
        unless_missing(fs::remove_dir_all(folder))?;
    }
    Ok(())
}

/// The size of all files in `folder`, which does not have to exist.
fn size_of(folder: &Path) -> io::Result<u64> {
    let Some(entries) = unless_missing(fs::read_dir(folder))? else {
        return Ok(0);
    };
    let mut size = 0;
    for entry in entries {
        let entry = entry?;
        size += if entry.file_type()?.is_dir() {
            size_of(&entry.path())?
        } else {
            // Something that does not use the lock can remove it now.
            unless_missing(entry.metadata())?.map_or(0, |it| it.len())
        };
    }
    Ok(size)
}

fn unless_missing<T>(result: io::Result<T>) -> io::Result<Option<T>> {
    match result {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        result => result.map(Some),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn too_many_modules_are_removed_when_no_build_uses_them() {
        let folder = std::env::temp_dir().join("paron_modules");
        let _ = fs::remove_dir_all(&folder);
        // The end of a build. To close the file is not enough here: a program that another test
        // starts at this moment has it open too.
        let end = |build: File| build.unlock().unwrap();
        // Without a folder there is nothing to remove.
        end(open(&folder, 0).unwrap());
        let fill = || {
            for name in ["explicit/UIKit-1.pcm", "implicit/2/UIKit-2.pcm"] {
                let file = folder.join(name);
                fs::create_dir_all(file.parent().unwrap()).unwrap();
                fs::write(file, [0; 50]).unwrap();
            }
        };
        let names = || {
            let entries = fs::read_dir(&folder).unwrap();
            let mut names: Vec<_> = entries.map(|it| it.unwrap().file_name()).collect();
            names.sort();
            names
        };
        fill();
        end(open(&folder, 100).unwrap());
        assert_eq!(names(), ["explicit", "implicit", "lock"]);

        // Two builds at the same time.
        let one = open(&folder, 100).unwrap();
        let two = open(&folder, 99).unwrap();
        end(one);
        let three = open(&folder, 99).unwrap();
        assert_eq!(names(), ["explicit", "implicit", "lock"]);
        end(two);
        end(three);

        let _last = open(&folder, 99).unwrap();
        assert_eq!(names(), ["lock"]);
        fs::remove_dir_all(&folder).unwrap();
    }
}
