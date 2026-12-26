//! Compares the drawings with the ones `actool` of Xcode 27.2 made of the same files.

use std::path::{Path, PathBuf};

use resvg::tiny_skia::Pixmap;
use vector::{Bitmap, Drawing};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/VectorImages")
}

fn read(file: &str) -> Drawing {
    let bytes = std::fs::read(fixtures().join(file)).expect("the fixture");
    let drawing = if file.ends_with(".svg") {
        Drawing::svg(&bytes)
    } else {
        Drawing::pdf(bytes)
    };
    drawing.expect("a drawing")
}

fn draw(file: &str, scale: u16) -> Bitmap {
    read(file).draw(scale).expect("a bitmap")
}

/// The most that a channel of a pixel differs, and the average of that over the pixels.
fn difference(file: &str, scale: u16) -> (u8, f64) {
    let name = file.replace('.', "-");
    let theirs = std::fs::read(fixtures().join(format!("actool/{name}@{scale}x.png")));
    let theirs = Pixmap::decode_png(&theirs.expect("the picture")).expect("a PNG");
    let ours = draw(file, scale);
    assert_eq!(
        (ours.width, ours.height),
        (theirs.width(), theirs.height()),
        "{file} at {scale}x"
    );
    let differences: Vec<u8> = ours
        .pixels
        .iter()
        .zip(theirs.pixels())
        .map(|(ours, theirs)| {
            let theirs = [theirs.blue(), theirs.green(), theirs.red(), theirs.alpha()];
            let channels = ours.iter().zip(theirs).map(|(a, b)| a.abs_diff(b));
            channels.max().unwrap_or_default()
        })
        .collect();
    let sum: f64 = differences.iter().copied().map(f64::from).sum();
    let most = differences.iter().copied().max().unwrap_or_default();
    (most, sum / f64::from(ours.width * ours.height))
}

#[test]
fn drawings_look_like_the_ones_of_actool() {
    let mut files: Vec<String> = std::fs::read_dir(fixtures())
        .expect("the fixtures")
        .map(|entry| entry.expect("an entry").file_name().into_string().unwrap())
        .filter(|file| file.contains('.'))
        .collect();
    files.sort();
    assert!(files.len() >= 30, "{files:?}");
    let mut wrong = Vec::new();
    for file in &files {
        // Of 255.
        let (most, average) = match file.as_str() {
            // Core Graphics has a colour profile for print colours, and `hayro` another one.
            "cmyk.pdf" => (24, 14.0),
            // Shapes that end within a pixel.
            "fraction.svg" => (70, 6.0),
            "stroke.svg" => (85, 1.5),
            // Other fonts, whose letters have the same widths. Without the text, it is 20 or more.
            "text.svg" | "text-default.svg" | "text-monospace.svg" => (255, 11.5),
            _ => (32, 3.5),
        };
        for scale in 1..=3 {
            let (found_most, found_average) = difference(file, scale);
            if found_most > most || found_average > average {
                wrong.push(format!(
                    "{file} at {scale}x: {found_most} {found_average:.2}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The first and the last column and row that have a colour, in points.
fn area(bitmap: &Bitmap, scale: u16) -> [f64; 4] {
    let places = (0u32..).zip(&bitmap.pixels);
    let (columns, rows): (Vec<_>, Vec<_>) = places
        .filter(|(_, pixel)| pixel[3] > 64)
        .map(|(place, _)| (place % bitmap.width, place / bitmap.width))
        .unzip();
    [
        columns.iter().min(),
        columns.iter().max(),
        rows.iter().min(),
        rows.iter().max(),
    ]
    .map(|end| f64::from(*end.expect("a colour")) / f64::from(scale))
}

#[test]
fn text_has_the_place_and_the_size_of_the_one_of_actool() {
    for name in ["text-default", "text-monospace"] {
        let theirs = std::fs::read(fixtures().join(format!("actool/{name}-svg@3x.png")));
        let theirs = Pixmap::decode_png(&theirs.expect("the picture")).expect("a PNG");
        let theirs = Bitmap {
            width: theirs.width(),
            height: theirs.height(),
            pixels: theirs
                .pixels()
                .iter()
                .map(|it| [0, 0, 0, it.alpha()])
                .collect(),
        };
        let (ours, theirs) = (area(&draw(&format!("{name}.svg"), 3), 3), area(&theirs, 3));
        let is_near = ours.iter().zip(theirs).all(|(a, b)| (a - b).abs() <= 1.5);
        assert!(is_near, "{name}: {ours:?} and {theirs:?}");
    }
}

/// An SVG with the size 120×60 and `content`.
fn svg(content: &str) -> Drawing {
    let text = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="60">{content}</svg>"#
    );
    Drawing::svg(text.as_bytes()).expect("a drawing")
}

#[test]
fn text_follows_the_standard_where_actool_does_not() {
    let is_same = |one: &str, other: &str| {
        let [one, other] = [one, other].map(|it| svg(it).draw(1).expect("a bitmap"));
        assert!(
            one.pixels.iter().any(|pixel| pixel[3] > 0),
            "nothing is drawn"
        );
        one == other
    };
    // Figma and Sketch write lines like this.
    assert!(is_same(
        r#"<text><tspan x="9" y="20">Line</tspan><tspan x="30" y="44">two</tspan></text>"#,
        r#"<text x="9" y="20">Line</text><text x="30" y="44">two</text>"#
    ));
    let text = |attributes: &str| format!(r#"<text x="9" y="20" {attributes}>Line</text>"#);
    let plain = text("");
    assert!(is_same(&plain, &text(r#"font-size="16""#)));
    assert!(is_same(
        &text(r#"font-weight="bold""#),
        &text(r#"font-weight="700""#)
    ));
    assert!(!is_same(&text(r#"font-weight="bold""#), &plain));
    assert!(!is_same(&text(r#"font-style="italic""#), &plain));
    // The first name that `paron` has a font for.
    assert!(is_same(
        &text(r#"font-family="Georgia, 'Courier New'""#),
        &text(r#"font-family="monospace""#)
    ));
}

#[test]
fn text_that_looks_different_is_named() {
    let warnings = |content: &str| svg(content).warnings();
    for font in ["Helvetica", "Arial, Georgia", "'Times New Roman'", "serif"] {
        let text = format!(r#"<text font-family="{font}" x="9" y="20">Été 25%</text>"#);
        assert_eq!(warnings(&text), Vec::<&str>::new(), "{font}");
    }
    for font in ["Georgia", "Inter, sans-serif", "cursive"] {
        let text = format!(r#"<text font-family="{font}" x="9" y="20">A</text>"#);
        assert_eq!(
            warnings(&text),
            [
                "its text is not in Helvetica, Times or Courier, and is drawn in one of them: \
              turn the text into outlines"
            ],
            "{font}"
        );
    }
    assert_eq!(
        warnings(r#"<text><tspan x="9" y="20">A</tspan></text>"#),
        ["Xcode ignores the place of a line in its text, and may draw it elsewhere"]
    );
}

#[test]
fn what_is_not_drawn_is_named() {
    let svg = |content: &str| svg(content).warnings();
    assert_eq!(svg("<path d=\"M0 0h9v9z\"/>"), Vec::<&str>::new());
    assert_eq!(
        svg("<text>日</text>"),
        ["a character of its text is not drawn: turn the text into outlines"]
    );
    assert_eq!(
        svg("<image href=\"a.png\" width=\"9\" height=\"9\"/>"),
        ["an image that is in another file is not drawn"]
    );
}

/// A PDF whose pages have the size 20×10 and `content`.
fn pdf(pages: usize, content: &str) -> Drawing {
    let kids = ["3 0 R", "5 0 R"][..pages].join(" ");
    let fonts = "<</Font<</F<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>>>>>";
    let page =
        format!("<</Type/Page/Parent 2 0 R/MediaBox[0 0 20 10]/Resources{fonts}/Contents 4 0 R>>");
    let length = content.len();
    let file = format!(
        "%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n\
         2 0 obj<</Type/Pages/Kids[{kids}]/Count {pages}>>endobj\n\
         3 0 obj{page}endobj\n5 0 obj{page}endobj\n4 0 obj<</Length {length}>>stream\n{content}\nendstream endobj\n\
         trailer<</Root 1 0 R>>\n%%EOF\n"
    );
    Drawing::pdf(file.into_bytes()).expect("a drawing")
}

#[test]
fn what_is_not_drawn_of_a_pdf_is_named() {
    let drawing = pdf(1, "0 0 5 5 re f");
    drawing.draw(1).expect("a bitmap");
    assert_eq!(drawing.warnings(), Vec::<&str>::new());

    let drawing = pdf(2, "0 0 5 5 re f");
    assert_eq!(drawing.warnings(), ["only its first page is used"]);

    let drawing = pdf(1, "BT /F 9 Tf (Hello) Tj ET");
    drawing.draw(1).expect("a bitmap");
    assert_eq!(
        drawing.warnings(),
        ["text in a font that is not in the PDF is not drawn"]
    );
}

#[test]
fn a_drawing_that_is_too_large_is_refused() {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="6000" height="1"><path d="M0 0h9v9z"/></svg>"#;
    let drawing = Drawing::svg(svg.as_bytes()).expect("a drawing");
    assert_eq!(drawing.draw(2).expect("a bitmap").width, 12000);
    drawing.draw(3).unwrap_err();
}
