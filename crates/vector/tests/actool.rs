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

#[test]
fn what_is_not_drawn_is_named() {
    let svg = |content: &str| {
        let text = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="9" height="9">{content}</svg>"#
        );
        Drawing::svg(text.as_bytes()).expect("a drawing").warnings()
    };
    assert_eq!(svg("<path d=\"M0 0h9v9z\"/>"), Vec::<&str>::new());
    assert_eq!(
        svg("<text>A</text>"),
        ["its text is not drawn: turn the text into outlines"]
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
