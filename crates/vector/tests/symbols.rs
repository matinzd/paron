//! Compares the drawings of a symbol with the ones that `actool` of Xcode 27.2 made of the same
//! template.

use std::fmt::Write;
use std::path::Path;

use vector::symbol::{Error, Symbol};

fn fixture(file: &str) -> String {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/Symbols");
    std::fs::read_to_string(folder.join(file)).expect("the fixture")
}

/// The same text as in the files of `fixtures/Symbols/actool`.
fn describe(symbol: &Symbol) -> String {
    let mut out = format!(
        "version {}, interpolatable {}, multicolor {}, hierarchical {}\n",
        symbol.version,
        symbol.is_interpolatable,
        symbol.has_multicolor_layers,
        symbol.has_hierarchical_layers
    );
    for glyph in &symbol.glyphs {
        writeln!(
            out,
            "\n{:?}-{:?}: baseline {}, capline {}, margins {} {}\n{}",
            glyph.weight,
            glyph.size,
            glyph.baseline,
            glyph.capline,
            glyph.left_margin,
            glyph.right_margin,
            glyph.svg.trim_end()
        )
        .expect("a string takes it");
    }
    out
}

/// A shape of the drawing in `boxes.svg`.
const BOX: &str = "<path d=\"M12 -70h76v62h-76z\"/>";

#[test]
fn symbols_are_the_ones_of_actool() {
    for name in ["variable", "fixed", "boxes"] {
        let template = fixture(&format!("{name}.svg"));
        let symbol = Symbol::read(template.as_bytes()).expect("a symbol");
        assert_eq!(
            describe(&symbol),
            fixture(&format!("actool/{name}.txt")),
            "{name}"
        );
    }
}

/// Read a template of the fixtures after a change of its text.
fn changed(file: &str, from: &str, to: &str) -> Result<Symbol, Error> {
    let template = fixture(file);
    assert!(template.contains(from), "{file} has {from}");
    Symbol::read(template.replace(from, to).as_bytes())
}

#[test]
fn a_drawing_without_margins_has_the_ones_of_a_regular_one() {
    let margins = |symbol: &Symbol| -> Vec<[f32; 2]> {
        let glyphs = symbol.glyphs.iter();
        glyphs
            .map(|glyph| [glyph.left_margin, glyph.right_margin])
            .collect()
    };
    let own = [1.87, 2.04];
    let small = [3.06, 3.91];
    // The same lines, once more, for another drawing.
    let template = fixture("fixed.svg");
    let lines = template.lines().filter(|line| line.contains("-margin-"));
    let lines: String = lines.collect();
    let more = lines.replace("Regular-M", "Regular-S") + "\n</g>\n<g id=\"Symbols\">";
    let symbol = changed("fixed.svg", "</g>\n<g id=\"Symbols\">", &more).expect("a symbol");
    assert_eq!(margins(&symbol), [small, own, own, own]);
    let symbol = changed("fixed.svg", "margin-Regular-M", "margin-Regular-S").expect("a symbol");
    assert_eq!(margins(&symbol), [small; 4]);
    // The lines of Black-S have another name, so its drawing has none.
    let symbol = changed("variable.svg", "margin-Black-S", "margin-Black-X");
    assert!(matches!(symbol, Err(Error::Invalid(_))), "{symbol:?}");
}

#[test]
fn a_template_that_actool_refuses_is_refused() {
    for (file, from, to, why) in [
        (
            "fixed.svg",
            "id=\"Regular-M\"",
            "id=\"Other\"",
            "must have a glyph for Regular weight Medium size",
        ),
        (
            "variable.svg",
            "id=\"Black-S\"",
            "id=\"Other\"",
            "must have a glyph for Regular weight Medium size",
        ),
        (
            "variable.svg",
            "Template v.6.0",
            "Template v.8.0",
            "has template format 8.0, and 7.0 is the newest that is supported",
        ),
        (
            "fixed.svg",
            "id=\"Capline-L\"",
            "id=\"Other\"",
            "is missing a capline guide for Capline-L",
        ),
        (
            "boxes.svg",
            "<g class=\"outer\"><g>",
            "<g class=\"outer\"><g><text>a</text>",
            "contains a text node",
        ),
        (
            "boxes.svg",
            "<g class=\"outer\"><g>",
            "<g class=\"outer\"><g><title>a</title>",
            "has a custom node: `title`",
        ),
        (
            "boxes.svg",
            "id=\"left-margin\"",
            "id=\"Other\"",
            "is missing margin guides: interpolatable margins on Ultralight-S, Regular-S, and \
             Black-S, or fixed margins on Regular-M or Regular-S are required.",
        ),
        (
            "boxes.svg",
            BOX,
            "<path d=\"M0 0h9\"/><path d=\"M0 0v9\"/><path/>",
            "has glyph node Regular-M that is zero size width || height",
        ),
        ("fixed.svg", "</svg>", "", "is not an SVG: "),
    ] {
        match changed(file, from, to) {
            Err(Error::Invalid(message)) => assert!(message.starts_with(why), "{message}"),
            other => panic!("{why}: {other:?}"),
        }
    }
}

#[test]
fn what_a_symbol_here_cannot_have_is_named() {
    for (file, from, to, what) in [
        (
            "boxes.svg",
            BOX,
            "<use href=\"#artboard\"/>",
            "the element `use`",
        ),
        (
            "boxes.svg",
            BOX,
            "<path fill=\"url(#a)\" d=\"M0 0h9v9z\"/>",
            "`url(#a)`",
        ),
        (
            "boxes.svg",
            BOX,
            "<rect width=\"50%\" height=\"4\"/>",
            "the length `50%`",
        ),
        (
            "variable.svg",
            ".monochrome-0 {",
            "path {",
            "a style for `path`",
        ),
        (
            "variable.svg",
            ".monochrome-0 {",
            "text.a path {",
            "a style for `text.a path`",
        ),
        (
            "variable.svg",
            ".monochrome-0 {",
            "textPath {",
            "a style for `textPath`",
        ),
        (
            "variable.svg",
            "opacity:0.5}",
            "opacity:0.5 !important}",
            "the style `fill:#000000;opacity:0.5 !important`",
        ),
    ] {
        let message = format!("{what} is not supported in a symbol");
        assert_eq!(changed(file, from, to), Err(Error::Unsupported(message)));
    }
}

/// As in the templates of <https://github.com/Finb/Bark>.
#[test]
fn a_style_for_the_notes_changes_no_drawing() {
    let style = "text { fill: red } text.bold, text { font-weight: bold } text, .monochrome-0 {";
    let symbol = changed("variable.svg", ".monochrome-0 {", style).expect("a symbol");
    assert_eq!(describe(&symbol), fixture("actool/variable.txt"));
}

/// `actool` stores most damaged paths as they are, so they are no reason to stop.
#[test]
fn a_damaged_path_is_not_supported() {
    for path in ["M0 0h9v9zL5", "M0 0h9v9zX1", "0 0h9v9z", "M0 0h9v9z hello"] {
        let result = changed("boxes.svg", BOX, &format!("<path d=\"{path}\"/>"));
        assert!(
            matches!(&result, Err(Error::Unsupported(why)) if why.contains("a damaged path")),
            "{path}: {result:?}"
        );
    }
}

#[test]
fn a_shape_without_a_width_or_a_height_adds_no_space() {
    let view_box = |more: &str| {
        let symbol = changed("boxes.svg", BOX, &format!("{BOX}{more}")).expect("a symbol");
        let svg = &symbol.glyphs[0].svg;
        let (_, rest) = svg.split_once("viewBox=\"").expect("a view box");
        rest.split_once('"').expect("its end").0.to_string()
    };
    let without = view_box("");
    for shape in [
        r#"<path d="M900 5h50"/>"#,
        r#"<path d="M900 900"/>"#,
        r#"<path d="" stroke="black"/>"#,
        r#"<rect x="900" height="9"/>"#,
        r#"<polygon points="900 900"/>"#,
    ] {
        assert_eq!(view_box(shape), without, "{shape}");
    }
    // The line around it has a size, also around a point, and so has a turned one.
    assert_ne!(view_box(r#"<path d="M900 900" stroke="black"/>"#), without);
    assert_ne!(view_box(r#"<path d="M900 5h50" stroke="black"/>"#), without);
    assert_ne!(
        view_box(r#"<path d="M900 5h50" transform="rotate(5)"/>"#),
        without
    );
}

#[test]
fn only_drawings_of_the_same_structure_can_be_mixed() {
    let is_interpolatable = |from, to| {
        let symbol = changed("variable.svg", from, to).expect("a symbol");
        symbol.is_interpolatable
    };
    // One more line in the path of Ultralight-S.
    assert!(!is_interpolatable("M50 -79", "M50 -70L50 -79"));
    // `actool` does not compare drawings that have not as many shapes.
    let black = "<g id=\"Black-S\" transform=\"matrix(1 0 0 1 2960 696)\">";
    let more = format!("{black}<rect width=\"9\" height=\"9\"/>");
    assert!(is_interpolatable(black, &more));
}
