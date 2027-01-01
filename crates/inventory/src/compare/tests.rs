use super::*;

fn plist(text: &str) -> Plist {
    parse_any(format!("<plist version=\"1.0\">{text}</plist>").as_bytes()).unwrap()
}

fn app(name: &str, differences: &[(&str, &str)]) -> App {
    let differences = differences.iter().map(|(file, text)| Difference {
        file: file.to_string(),
        text: text.to_string(),
    });
    App {
        name: name.to_string(),
        differences: differences.collect(),
        screens: Default::default(),
    }
}

#[test]
fn the_list_of_known_differences_can_be_read() {
    Known::read(include_str!("../../known-differences.tsv")).unwrap();
    let error = Known::read("# app\n*\tInfo.plist\ttext\n").unwrap_err();
    assert!(error.contains("line 2"), "{error}");
}

#[test]
fn a_star_stands_for_any_text() {
    for (pattern, text) in [
        ("a", "a"),
        ("*", ""),
        ("*/Info.plist", "Kit.bundle/Info.plist"),
        ("a*b*c", "a1b2b3c"),
        ("a*a", "aa"),
    ] {
        assert!(known::matches(pattern, text), "{pattern} {text}");
    }
    for (pattern, text) in [("a", "ab"), ("a*a", "a"), ("a*b*c", "a1c"), ("*x", "xy")] {
        assert!(!known::matches(pattern, text), "{pattern} {text}");
    }
}

#[test]
fn only_a_new_difference_and_a_gone_one_are_errors() {
    let known = Known::read("One\t*.plist\tonly Xcode: *\tLinux has none.\n").unwrap();
    let expected = app("One", &[("Info.plist", "only Xcode: DTXcode = 1")]);
    assert!(known.check(&[expected], Some(&[])).is_as_expected());

    let apps = [
        app(
            "One",
            &[("Info.plist", "only Xcode: DTXcode = 1"), ("a", "b")],
        ),
        // The rule is for another app.
        app("Two", &[("Info.plist", "only Xcode: DTXcode = 1")]),
    ];
    let checked = known.check(&apps, Some(&[]));
    assert!(!checked.is_as_expected() && checked.gone.is_empty());
    let new: Vec<_> = checked.apps.iter().map(|app| app.new.len()).collect();
    assert_eq!(new, [1, 1]);
    let text = report::markdown(&apps, &checked);
    assert!(
        text.contains("| One | 1 | 1 |") && text.contains("New in Two:"),
        "{text}"
    );
    assert!(report::html(&apps, &checked).contains("Linux has none."));

    let apps = [app("One", &[])];
    let checked = known.check(&apps, Some(&[]));
    assert!(!checked.is_as_expected());
    let text = report::markdown(&apps, &checked);
    assert!(text.contains("One *.plist: only Xcode: *"), "{text}");
}

#[test]
fn a_rule_is_not_gone_when_its_app_was_not_compared() {
    let known = Known::read("One\ta\tb\tA reason.\n*\tc\td\tA reason.\n").unwrap();
    let gone = |name, others: Option<&[String]>| {
        let apps = [app(name, &[])];
        let lines = known.check(&apps, others).gone.into_iter();
        lines.map(known::Rule::line).collect::<Vec<_>>()
    };
    let others = ["One".to_string()];
    assert_eq!(gone("One", Some(&[])), ["One a: b", "* c: d"]);
    assert_eq!(gone("One", None), ["One a: b"]);
    assert_eq!(gone("Two", Some(&others)), ["* c: d"]);
    assert!(gone("Two", None).is_empty());
    // An app that nobody compares any more, or a wrong name.
    assert_eq!(gone("Two", Some(&[])), ["One a: b", "* c: d"]);
}

#[test]
fn a_file_that_only_one_has_is_a_difference() {
    let folder = std::env::temp_dir().join(format!("paron_compare_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    for (file, text) in [
        ("xcode/same", "a"),
        ("xcode/sub/theirs", "a"),
        ("xcode/other", "a"),
        (
            "xcode/extract.packagedata",
            r#"{"version":1,"includes":[]}"#,
        ),
        ("paron/same", "a"),
        ("paron/ours", "a"),
        ("paron/other", "b"),
        (
            "paron/extract.packagedata",
            r#"{"includes":[],"version":1}"#,
        ),
    ] {
        let path = folder.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let differences = bundles(&folder.join("xcode"), &folder.join("paron")).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    let expected = app(
        "",
        &[
            ("other", "the bytes are different"),
            ("ours", "only Paron has this file"),
            ("sub/theirs", "only Xcode has this file"),
        ],
    );
    assert_eq!(differences, expected.differences);
}

#[test]
fn property_lists_are_compared_by_their_values() {
    let one =
        plist("<dict><key>A</key><array><string>x</string></array><key>B</key><true/></dict>");
    let two =
        plist("<dict><key>B</key><false/><key>A</key><array><string>x</string></array></dict>");
    let differences = compare_facts(&values(&one, ""), &values(&two, ""));
    assert_eq!(differences, ["B: Xcode = true, Paron = false"]);
}

#[test]
fn json_is_compared_by_its_values() {
    let facts = |text: &str| json(text.as_bytes()).unwrap();
    let theirs = facts(
        r#"{"a": {"resolvableInputTypes": [1, {"b": 2}]}, "list": [1, 2], "none": [], "c": "x"}"#,
    );
    let same =
        r#"{"c": "x", "list": [1, 2], "a": {"resolvableInputTypes": [{"b": 2}, 1]}, "none": []}"#;
    assert_eq!(compare_facts(&theirs, &facts(same)), [""; 0]);
    let other = same
        .replace("[1, 2]", "[2, 1]")
        .replace(r#""none": []"#, r#""d": true"#);
    assert_eq!(
        compare_facts(&theirs, &facts(&other)),
        [
            "only Paron: d = true",
            "list / 0: Xcode = 1, Paron = 2",
            "list / 1: Xcode = 2, Paron = 1",
            "only Xcode: none = []",
        ]
    );
    let protocols = facts(r#"{"systemProtocols": ["a", "b", "c"]}"#);
    let same = facts(r#"{"systemProtocols": ["c", "a", "b"]}"#);
    assert_eq!(compare_facts(&protocols, &same), [""; 0]);
    let other = facts(r#"{"systemProtocols": ["c", "a"]}"#);
    assert_eq!(compare_facts(&protocols, &other).len(), 1);
    // The pairs of a key and its value have no order, and the two of a pair have.
    for name in [
        "systemProtocolMetadata",
        "systemProtocolMetadataV2",
        "typeSpecificMetadata",
    ] {
        let list = |values: &str| facts(&format!(r#"{{"{name}": [{values}]}}"#));
        let pairs = list(r#""low", 1, "high", 9"#);
        let same = list(r#""high", 9, "low", 1"#);
        assert_eq!(compare_facts(&pairs, &same), [""; 0]);
        let other = list(r#""low", 9, "high", 1"#);
        assert_eq!(compare_facts(&pairs, &other).len(), 1);
    }
}

#[test]
fn a_signature_is_compared_without_its_hashes() {
    let list = |file: &str, hash: &str| {
        sealed(plist(&format!(
            "<dict><key>files</key><dict><key>{file}</key><data>{hash}</data></dict>\
             <key>files2</key><dict><key>{file}</key><dict><key>hash2</key><data>{hash}</data></dict>\
             </dict><key>rules</key><dict><key>^a</key><true/></dict></dict>"
        )))
    };
    assert_eq!(list("a.png", "AAAA"), list("a.png", "BBBB"));
    let differences = compare_facts(&list("a.png", "AAAA"), &list("b.png", "AAAA"));
    let expected = [
        "files / a.png",
        "files / b.png",
        "files2 / a.png",
        "files2 / b.png",
    ];
    let names: Vec<_> = differences
        .iter()
        .filter_map(|it| it.split(": ").nth(1))
        .collect();
    assert_eq!(names, expected);
}

#[test]
fn an_image_that_is_not_there_is_a_difference() {
    let image = |name: &str, size: u32| {
        serde_json::json!({"AssetType": "Image", "Name": name, "Scale": 2, "PixelWidth": size,
            "SizeOnDisk": size})
    };
    let info = |all: &[serde_json::Value]| {
        catalogue(&serde_json::Value::from(all.to_vec()).to_string()).unwrap()
    };
    let theirs = info(&[image("a", 1), image("a", 2), image("b", 3)]);
    let ours = info(&[image("a", 1), image("b", 4)]);
    assert_eq!(
        compare_facts(&theirs, &ours),
        [
            "only Xcode: Image a 2x again (PixelWidth 2)",
            "Image b 2x: Xcode (PixelWidth 3), Paron (PixelWidth 4)"
        ]
    );
    // Only what differs.
    let facts = |text: &str| Facts::from([("Image a".to_string(), text.to_string())]);
    assert_eq!(
        compare_facts(&facts(" (A 1, B 2, C 3)"), &facts(" (A 1, B 4)")),
        ["Image a: Xcode (B 2, C 3), Paron (B 4)"]
    );
}

#[test]
fn a_nib_is_compared_by_its_objects() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/StoryboardSample/compiled/Labels-view.nib");
    let data = read(&path).unwrap();
    let mut other = data.clone();
    let name = b"UIFontPointSize";
    let at = data.windows(name.len()).position(|it| it == name).unwrap();
    other[at] = b'X';
    let (theirs, ours) = (objects(&data).unwrap(), objects(&other).unwrap());
    let differences = compare_facts(&theirs, &ours);
    assert!(!differences.is_empty());
    for it in &differences {
        assert!(it.contains("IFontPointSize"), "{it}");
    }
}

#[test]
fn entitlements_are_found_in_a_program() {
    let list =
        "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>a</key><true/></dict></plist>";
    let data = [
        b"\xcf\xfa\xed\xfe<?xml ",
        list.as_bytes(),
        b"\0\0",
        list.as_bytes(),
        b"\0<?xml",
    ]
    .concat();
    assert_eq!(property_lists(&data).len(), 2);
}

#[test]
fn one_other_pixel_is_a_difference() {
    let screen = |pixels: &[u8]| Png {
        width: pixels.len() as u32,
        height: 1,
        pixels: pixels.iter().map(|it| [*it, 0, 0, 255]).collect(),
        gray: false,
        srgb: true,
    };
    let compare = |ours: &[u8]| compare_screens(&screen(&[1, 2]), &screen(ours));
    for part in 0..3 {
        let mut ours = screen(&[1, 2]);
        ours.pixels[1][part] += 5;
        let text = compare_screens(&screen(&[1, 2]), &ours).unwrap();
        assert!(text.starts_with("1 of 2 pixels"), "{text}");
    }
    assert_eq!(compare(&[1, 2]), None);
    assert_eq!(compare(&[5, 6]), None);
    let text = compare(&[1, 7]).unwrap();
    assert!(text.starts_with("1 of 2 pixels"), "{text}");
    assert!(compare(&[1, 2, 3]).unwrap().contains("size"));
}

#[test]
fn only_what_xcode_shows_each_time_can_be_different() {
    let screens = |screens: &[&[u8]]| {
        let screen = |pixels: &&[u8]| Png {
            width: 1,
            height: pixels.len() as u32,
            pixels: pixels.iter().map(|it| [*it; 4]).collect(),
            gray: false,
            srgb: true,
        };
        screens.iter().map(screen).collect::<Vec<_>>()
    };
    let compare = |theirs: &[&[u8]], ours: &[&[u8]]| compare_starts(screens(theirs), screens(ours));
    // One start of each is enough.
    assert_eq!(compare(&[&[1, 9], &[1, 50]], &[&[1, 90], &[1, 50]]), "same");
    // The second pixel has another colour in each start of Xcode's app.
    assert_eq!(
        compare(&[&[1, 9], &[1, 50]], &[&[1, 90], &[1, 130]]),
        "no steady difference; 1 pixels not compared: they change between the starts of Xcode's app"
    );
    // One start of Paron's app is enough for the first pixel, and one of Xcode's for the second.
    assert_eq!(
        compare(&[&[1, 9], &[1, 50]], &[&[1, 90], &[20, 130]]),
        "no steady difference; 1 pixels not compared: they change between the starts of Xcode's app"
    );
    assert_eq!(
        compare(&[&[1, 9, 5], &[1, 50, 5]], &[&[1, 9, 70], &[1, 90, 80]]),
        "different: 1 pixels, in the rows 2 to 2; \
         0 pixels not compared: they change between the starts of Xcode's app"
    );
    // The first one has not, so the other colours are a fault, also when they change.
    assert_eq!(
        compare(&[&[1, 9], &[1, 50]], &[&[20, 90], &[30, 130]]),
        "different: 1 pixels, in the rows 0 to 0; \
         1 pixels not compared: they change between the starts of Xcode's app"
    );
    assert!(compare(&[&[1, 2]], &[&[1, 2, 3]]).starts_with("different: "));
    // The order of the starts says nothing.
    let changes = "no steady difference; 1 pixels not compared: they change between the starts of Xcode's app";
    assert_eq!(compare(&[&[1, 4], &[1, 0], &[1, 8]], &[&[1, 50]]), changes);
    assert_eq!(compare(&[&[1, 0], &[1, 4], &[1, 8]], &[&[1, 50]]), changes);
    // An empty screen is no screen.
    let nothing = "not compared: the app of Xcode shows nothing";
    assert_eq!(compare(&[&[7, 7]], &[&[7, 7], &[1, 9]]), nothing);
    assert_eq!(compare(&[], &[&[1, 9]]), nothing);
    let nothing = "not compared: the app of Paron shows nothing";
    assert_eq!(compare(&[&[1, 9]], &[&[7, 7]]), nothing);
    assert_eq!(
        compare(&[&[7, 7], &[1, 9]], &[&[7, 7], &[20, 9]]),
        "different: 1 pixels, in the rows 0 to 0; \
         0 pixels not compared: they change between the starts of Xcode's app"
    );
}

#[test]
fn the_bar_with_the_clock_is_not_a_part_of_the_app() {
    let screen = |rows: [u8; 28]| Png {
        width: 1,
        height: 28,
        pixels: rows.map(|it| [it; 4]).to_vec(),
        gray: false,
        srgb: true,
    };
    let mut rows = [0; 28];
    (rows[0], rows[27]) = (1, 2);
    assert!(is_empty(&screen(rows)));
    let mut other = rows;
    other[1] = 9;
    assert_eq!(compare_screens(&screen(rows), &screen(other)), None);
    other[2] = 9;
    let text = compare_screens(&screen(rows), &screen(other)).unwrap();
    assert!(text.starts_with("1 of 28 pixels"), "{text}");
    // A text directly below the clock, and one directly above the line at the bottom.
    for row in [2, 26] {
        let mut rows = rows;
        rows[row] = 3;
        assert!(!is_empty(&screen(rows)));
    }
}

#[test]
fn an_icon_can_differ_by_rounding() {
    // In blue, green, red and alpha.
    let icon = |pixel: [u8; 4], width: u32| {
        let pixels = vec![pixel; width as usize];
        vector::png(&vector::Bitmap {
            width,
            height: 1,
            pixels,
        })
        .unwrap()
    };
    let one = icon([0, 0, 10, 255], 2);
    let compare = |two: Vec<u8>| compare_icons(&one, &two).unwrap();
    assert_eq!(compare(one.clone()), None);
    assert_eq!(compare(icon([0, 0, 11, 255], 2)), None);
    let other = compare(icon([0, 0, 8, 255], 2)).unwrap();
    assert!(other.contains("differs by 2"));
    assert!(compare(icon([0, 0, 10, 255], 3)).unwrap().contains("form"));
    let mut deep = one.clone();
    deep[24] = 16;
    assert!(compare(deep).unwrap().contains("form"));
    // These are 1 apart where they are drawn, and more in the file.
    for alpha in 1..=255 {
        let [one, two] = [0, 1].map(|green| icon([0, green + alpha / 3, 0, alpha], 2));
        assert_eq!(compare_icons(&one, &two), Ok(None), "{alpha}");
    }
}

/// An app without a line in the list would not be built again, and nobody would see it.
#[test]
fn each_real_app_has_an_expected_result() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../real-apps");
    let files = std::fs::read_dir(&folder).unwrap();
    let files = files.map(|it| it.unwrap().path());
    let scripts = files.filter(|it| it.extension().is_some_and(|it| it == "sh"));
    let names = scripts.map(|it| it.file_stem().unwrap().to_string_lossy().into_owned());
    let mut names: Vec<_> = names.filter(|it| it != "steps").collect();
    names.sort();

    let list = std::fs::read_to_string(folder.join("expected.tsv")).unwrap();
    let lines = list.lines().filter(|it| !it.starts_with('#'));
    let mut expected = Vec::new();
    for line in lines {
        match line.split('\t').collect::<Vec<_>>()[..] {
            [name, "builds"] => expected.push(name.to_string()),
            [name, "stops", why, error] if !why.is_empty() && !error.is_empty() => {
                expected.push(name.to_string());
            }
            _ => panic!("not `builds`, or `stops`, why, and a part of the error: {line}"),
        }
    }
    expected.sort();
    assert_eq!(names, expected);
}

/// A run of the real apps is good only when each result is the one of the list.
#[test]
fn a_real_app_with_another_result_is_an_error() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let results = std::env::temp_dir().join(format!("paron-results-{}", std::process::id()));
    let check = |line: &str| {
        std::fs::write(&results, line).unwrap();
        let run = std::process::Command::new("scripts/check-real-apps.sh")
            .arg(&results)
            .current_dir(&folder)
            .output()
            .unwrap();
        let text = String::from_utf8(run.stdout).unwrap();
        (run.status.success(), text)
    };
    let refused =
        "StandardNotes\tstops\t9\terror: call to consteval function 'fmt::x' is not constant\n";
    for line in ["Bark\tbuilds\t9\t\n", refused] {
        let (is_good, text) = check(line);
        assert!(is_good, "{line}{text}");
    }
    for (line, error) in [
        ("Bark\tstops\t9\tno\n", "says that it builds"),
        ("StandardNotes\tbuilds\t9\t\n", "says that it stops"),
        ("StandardNotes\tstops\t9\tno\n", "with another error"),
        ("NoSuchApp\tbuilds\t9\t\n", "does not have it"),
    ] {
        let (is_good, text) = check(line);
        assert!(!is_good && text.contains(error), "{line}{text}");
    }
    std::fs::remove_file(results).unwrap();
}

/// The name of an app comes from who starts the workflow. Only one of the list gets to the other scripts.
#[test]
fn a_name_that_is_not_in_the_list_is_refused() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = std::env::temp_dir().join(format!("paron-names-{}", std::process::id()));
    let made = out.join("made");
    for name in [
        format!("Bark; touch {}", made.display()),
        format!("$(touch {})", made.display()),
        "Bark\nClendar".to_owned(),
        "../scripts/try-real-app".to_owned(),
        String::new(),
    ] {
        let run = std::process::Command::new("scripts/try-real-app.sh")
            .args([Path::new(&name), &out])
            .env_remove("RUNNER_ENVIRONMENT")
            .current_dir(&folder)
            .output()
            .unwrap();
        assert!(!run.status.success());
        let error = String::from_utf8_lossy(&run.stderr);
        assert!(
            error.contains("has no app with the name"),
            "{name}: {error}"
        );
        assert!(!made.exists(), "{name}");
    }
    std::fs::remove_dir_all(out).unwrap();
}

/// The script goes to the folder of the repository, which also has a folder `docs`.
#[test]
fn the_folder_with_linux_is_looked_for_where_the_person_is() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/try-real-app.sh");
    let here = std::env::temp_dir().join(format!("paron-linux-{}", std::process::id()));
    std::fs::create_dir_all(&here).unwrap();
    let run = std::process::Command::new(script)
        .args(["Bark", "out", "docs"])
        .env_remove("RUNNER_ENVIRONMENT")
        .current_dir(&here)
        .output()
        .unwrap();
    std::fs::remove_dir_all(here).unwrap();
    assert!(!run.status.success());
    let error = String::from_utf8_lossy(&run.stderr);
    assert!(error.contains("docs: No such file or directory"), "{error}");
}

/// The scripts of others must not run on the computer of a person, and their apps must not open there. There
/// is no such app, so that this test starts nothing when a script does not refuse it.
#[test]
fn an_app_of_others_is_not_built_or_opened_here() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let out = std::env::temp_dir().join(format!("paron-of-others-{}", std::process::id()));
    std::fs::create_dir_all(&out).unwrap();
    for (script, first, second) in [
        (
            "build-to-compare.sh",
            out.as_path(),
            Path::new("real-apps/NoSuchApp"),
        ),
        ("open-real-app.sh", Path::new("NoSuchApp"), out.as_path()),
        ("build-real-app.sh", Path::new("NoSuchApp"), out.as_path()),
        (
            "build-real-app-in-linux.sh",
            Path::new("NoSuchApp"),
            out.as_path(),
        ),
    ] {
        let run = std::process::Command::new(Path::new("scripts").join(script))
            .args([first, second])
            .env_remove("RUNNER_ENVIRONMENT")
            .env_remove("REAL_APPS_IMAGE")
            .current_dir(&folder)
            .output()
            .unwrap();
        assert!(!run.status.success());
        let error = String::from_utf8_lossy(&run.stderr);
        assert!(error.contains("is an app of others"), "{script}: {error}");
    }
    std::fs::remove_dir_all(out).unwrap();
}
