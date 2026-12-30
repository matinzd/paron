//! The libraries that an app with Swift needs on an older iOS: the linker puts the ones for iOS 15 and
//! 16 into the program, and a build copies the one with `Span`, for an iOS before 26, into the app.
//!
//! Xcode has them next to its compiler, and the Swift for Linux lacks them. These files are the ones that
//! the Swift project makes from its open source. `scripts/update-swift-libraries.sh` takes them. The
//! licence is the one of the modules for C++, `cxx/LICENSE.txt`.

use std::fs;
use std::io;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// The folder of the static libraries in a toolchain, for the platform of the build.
pub const STATIC: &str = "usr/lib/swift/$(PLATFORM_NAME)";

/// A library for a platform: its place in a toolchain, and what is in it.
macro_rules! library {
    ($folder:literal, $platform:literal, $name:literal) => {
        (
            concat!("usr/lib/", $folder, "/", $platform, "/", $name),
            include_bytes!(concat!("compatibility/", $platform, "/", $name)).as_slice(),
        )
    };
}

const LIBRARIES: [(&str, &[u8]); 14] = [
    // For iOS 15.0 to 15.3, which have a Swift runtime with errors.
    library!("swift", "iphoneos", "libswiftCompatibility56.a"),
    library!("swift", "iphonesimulator", "libswiftCompatibility56.a"),
    // For types with any number of parameters, before iOS 17.
    library!("swift", "iphoneos", "libswiftCompatibilityPacks.a"),
    library!("swift", "iphonesimulator", "libswiftCompatibilityPacks.a"),
    // For a static library that somebody built for an iOS before 15. It asks for them in each app.
    library!("swift", "iphoneos", "libswiftCompatibility50.a"),
    library!("swift", "iphonesimulator", "libswiftCompatibility50.a"),
    library!("swift", "iphoneos", "libswiftCompatibility51.a"),
    library!("swift", "iphonesimulator", "libswiftCompatibility51.a"),
    library!("swift", "iphoneos", "libswiftCompatibilityConcurrency.a"),
    library!(
        "swift",
        "iphonesimulator",
        "libswiftCompatibilityConcurrency.a"
    ),
    library!(
        "swift",
        "iphoneos",
        "libswiftCompatibilityDynamicReplacements.a"
    ),
    library!(
        "swift",
        "iphonesimulator",
        "libswiftCompatibilityDynamicReplacements.a"
    ),
    library!("swift-6.2", "iphoneos", "libswiftCompatibilitySpan.dylib"),
    library!(
        "swift-6.2",
        "iphonesimulator",
        "libswiftCompatibilitySpan.dylib"
    ),
];

/// Write the libraries for both platforms to a folder that has the form of a toolchain. A file that is
/// already right keeps its time, so the next build does not use it again.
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
    fn the_libraries_are_there_for_a_phone_and_for_the_simulator() {
        let folder = std::env::temp_dir().join("paron_swift_libraries");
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

    /// `scripts/update-swift-libraries.sh` copies each library that a toolchain has.
    #[test]
    fn each_library_in_the_folder_is_in_the_list() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/swift/compatibility");
        for platform in ["iphoneos", "iphonesimulator"] {
            let files = fs::read_dir(folder.join(platform)).unwrap();
            let names: Vec<String> = files
                .map(|file| file.unwrap().file_name().into_string().unwrap())
                .collect();
            assert_eq!(names.len() * 2, LIBRARIES.len());
            for name in names {
                let end = format!("/{platform}/{name}");
                assert!(LIBRARIES.iter().any(|(it, _)| it.ends_with(&end)), "{end}");
            }
        }
    }
}
