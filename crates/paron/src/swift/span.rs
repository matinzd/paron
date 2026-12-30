//! The library with `Span`, which an iOS before 26 does not have. A build copies it into an app that
//! uses it.
//!
//! Xcode has it next to its compiler, and the Swift for Linux lacks it. These files are the ones that the
//! Swift project makes from its open source. `scripts/update-span-library.sh` takes them. The licence is
//! the one of the modules for C++, `cxx/LICENSE.txt`.

use std::fs;
use std::io;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// The files, by their place in a toolchain, where Swift Build looks for them.
const LIBRARIES: [(&str, &[u8]); 2] = [
    (
        "usr/lib/swift-6.2/iphoneos/libswiftCompatibilitySpan.dylib",
        include_bytes!("span/iphoneos/libswiftCompatibilitySpan.dylib"),
    ),
    (
        "usr/lib/swift-6.2/iphonesimulator/libswiftCompatibilitySpan.dylib",
        include_bytes!("span/iphonesimulator/libswiftCompatibilitySpan.dylib"),
    ),
];

/// Write the library for both platforms to a folder that has the form of a toolchain. A file that is
/// already right keeps its time, so the next build does not copy it again.
pub fn write(toolchain: &Path) -> io::Result<()> {
    for (place, bytes) in LIBRARIES {
        let file = toolchain.join(place);
        if fs::read(&file).is_ok_and(|old| old == bytes) {
            continue;
        }
        fs::create_dir_all(file.parent().unwrap_or(toolchain))?;
        fs::write(&file, bytes)?;
        // Swift Build passes over a file that is not a program.
        #[cfg(unix)]
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_library_is_there_for_a_phone_and_for_the_simulator() {
        let folder = std::env::temp_dir().join("paron_span_library");
        let _ = fs::remove_dir_all(&folder);
        write(&folder).unwrap();
        #[cfg(unix)]
        for (place, _) in LIBRARIES {
            let mode = fs::metadata(folder.join(place)).unwrap().permissions();
            assert_eq!(mode.mode() & 0o777, 0o755, "{place}");
        }
        let times = || {
            LIBRARIES.map(|(place, _)| {
                let file = fs::metadata(folder.join(place)).unwrap();
                file.modified().unwrap()
            })
        };
        let first = times();
        write(&folder).unwrap();
        assert_eq!(times(), first);
        // A damaged one is made again.
        let (place, bytes) = LIBRARIES[0];
        fs::write(folder.join(place), "damaged").unwrap();
        write(&folder).unwrap();
        assert_eq!(fs::read(folder.join(place)).unwrap(), bytes);
    }
}
