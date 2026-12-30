//! Reading the template of a custom symbol, as the app SF Symbols exports it.
//!
//! A template is an SVG with one drawing for each weight and size, and with lines that say
//! where the text around a symbol is. `actool` makes a small SVG of each drawing. What is
//! here writes the same one. `docs/CAR.md` has the rules.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use kurbo::{Affine, BezPath, PathEl, Rect, Size as Area};
use svgtypes::{PathParser, PathSegment, PointsParser, SimplePathSegment, SimplifyingPathParser};
use usvg::roxmltree::{Document, Node, ParsingOptions};

/// A template that was read.
#[derive(Debug, Clone, PartialEq)]
pub struct Symbol {
    pub version: f32,
    /// Whether the system can make the other weights and sizes of the ones that are here.
    pub is_interpolatable: bool,
    pub has_multicolor_layers: bool,
    pub has_hierarchical_layers: bool,
    pub glyphs: Vec<Glyph>,
}

/// The drawing for one weight and size, for text of [`Glyph::POINT_SIZE`].
#[derive(Debug, Clone, PartialEq)]
pub struct Glyph {
    pub weight: Weight,
    pub size: Size,
    pub svg: String,
    /// From the bottom of the drawing, upwards.
    pub baseline: f32,
    /// From the baseline, upwards.
    pub capline: f32,
    pub left_margin: f32,
    pub right_margin: f32,
}

impl Glyph {
    pub const POINT_SIZE: u32 = 17;
}

/// The weights, as a catalogue numbers them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Weight {
    Ultralight = 1,
    Thin,
    Light,
    Regular,
    Medium,
    Semibold,
    Bold,
    Heavy,
    Black,
}

impl Weight {
    const ALL: [Self; 9] = [
        Self::Ultralight,
        Self::Thin,
        Self::Light,
        Self::Regular,
        Self::Medium,
        Self::Semibold,
        Self::Bold,
        Self::Heavy,
        Self::Black,
    ];
}

/// The sizes beside a text, as a catalogue numbers them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Size {
    Small = 1,
    Medium,
    Large,
}

impl Size {
    const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    fn letter(self) -> char {
        match self {
            Self::Small => 'S',
            Self::Medium => 'M',
            Self::Large => 'L',
        }
    }
}

type Variant = (Weight, Size);

const REGULAR: Variant = (Weight::Regular, Size::Medium);
/// The three drawings that all the others can be made of.
const SOURCES: [Variant; 3] = [
    (Weight::Ultralight, Size::Small),
    (Weight::Regular, Size::Small),
    (Weight::Black, Size::Small),
];

fn variants() -> impl Iterator<Item = Variant> {
    let sizes = |weight| Size::ALL.map(|size| (weight, size));
    Weight::ALL.into_iter().flat_map(sizes)
}

fn name((weight, size): Variant) -> String {
    format!("{weight:?}-{}", size.letter())
}

/// Why there is no symbol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// `actool` refuses the file too.
    Invalid(String),
    /// `actool` compiles it, and this does not.
    Unsupported(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (Self::Invalid(message) | Self::Unsupported(message)) = self;
        f.write_str(message)
    }
}

impl std::error::Error for Error {}

fn not_svg(error: impl fmt::Display) -> Error {
    Error::Invalid(format!("is not an SVG: {error}"))
}

fn unsupported(what: impl fmt::Display) -> Error {
    Error::Unsupported(format!("{what} is not supported in a symbol"))
}

impl Symbol {
    /// The newest template that `actool` of Xcode 27.2 reads.
    const NEWEST: f32 = 7.0;
    /// The first one with layers, and with drawings that others are made of.
    const WITH_LAYERS: f32 = 3.0;

    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let text = str::from_utf8(bytes).map_err(not_svg)?;
        let options = ParsingOptions {
            allow_dtd: true,
            ..ParsingOptions::default()
        };
        let document = Document::parse_with_options(text, options).map_err(not_svg)?;
        Template::new(&document)?.symbol()
    }
}

/// The groups are read with a function that calls itself, so a damaged file must not use up the
/// stack.
const MAX_DEPTH: usize = 128;

struct Template<'a> {
    by_id: BTreeMap<&'a str, Node<'a, 'a>>,
    rules: Rules<'a>,
    version: f32,
}

impl<'a> Template<'a> {
    fn new(document: &'a Document<'a>) -> Result<Self, Error> {
        let mut by_id = BTreeMap::new();
        let mut rules = Rules::default();
        for node in document.descendants().filter(Node::is_element) {
            if node.ancestors().nth(MAX_DEPTH).is_some() {
                return Err(unsupported("an element inside so many others"));
            }
            if let Some(id) = node.attribute("id") {
                by_id.entry(id).or_insert(node);
            }
            if node.tag_name().name() == "style" {
                rules.read(node.text().unwrap_or_default())?;
            }
        }
        let version: String = by_id
            .get("template-version")
            .into_iter()
            .flat_map(|node| node.descendants().filter(Node::is_text))
            .filter_map(|node| node.text())
            .collect();
        let version = version
            .trim()
            .strip_prefix("Template v.")
            .and_then(|version| version.trim().parse().ok())
            .unwrap_or(0.0);
        if version > Symbol::NEWEST {
            return Err(Error::Invalid(format!(
                "has template format {version:?}, and {:?} is the newest that is supported",
                Symbol::NEWEST
            )));
        }
        Ok(Self {
            by_id,
            rules,
            version,
        })
    }

    fn symbol(&self) -> Result<Symbol, Error> {
        let mut drawings = BTreeMap::new();
        for variant in variants() {
            let name = name(variant);
            let Some(&node) = self.by_id.get(name.as_str()) else {
                continue;
            };
            if node.tag_name().name() != "g" {
                return Err(Error::Invalid(format!(
                    "has glyph node {name} that is not a group"
                )));
            }
            let outline = Outline::of(node)?;
            if outline.is_empty() {
                return Err(Error::Invalid(format!(
                    "has glyph node {name} that contains no content"
                )));
            }
            drawings.insert(variant, (node, outline));
        }
        let sources = SOURCES.map(|variant| drawings.get(&variant));
        let has_layers = self.version >= Symbol::WITH_LAYERS;
        let has_sources = has_layers && sources.iter().all(Option::is_some);
        if !has_sources && !drawings.contains_key(&REGULAR) {
            return Err(Error::Invalid(
                "must have a glyph for Regular weight Medium size".to_string(),
            ));
        }
        let is_interpolatable = match sources {
            [Some((_, light)), Some((_, regular)), Some((_, black))] => {
                has_layers && Outline::can_mix([light, regular, black])
            }
            _ => false,
        };

        let mut rows = BTreeMap::new();
        for size in Size::ALL {
            let height = |line: &str| {
                let id = format!("{line}-{}", size.letter());
                let missing = || {
                    let kind = line.to_lowercase();
                    Error::Invalid(format!("is missing a {kind} guide for {id}"))
                };
                let node = self.by_id.get(id.as_str()).ok_or_else(missing)?;
                Ok(self.bounds(*node, false)?.ok_or_else(missing)?.y0)
            };
            rows.insert(size, (height("Baseline")?, height("Capline")?));
        }
        // One row gives the size of the font for all of them.
        let (baseline, capline) = rows[&Size::Medium];
        let point_size = ((baseline - capline) / CAP_HEIGHT).round();
        if point_size < 1.0 {
            return Err(unsupported("a capline that is not above its baseline"));
        }
        let scale = f64::from(Glyph::POINT_SIZE) / point_size;

        let mut bounds = BTreeMap::new();
        for (&variant, &(node, _)) in &drawings {
            let area = self.bounds(node, true)?.ok_or_else(|| {
                let name = name(variant);
                Error::Invalid(format!(
                    "has glyph node {name} that is zero size width || height"
                ))
            })?;
            bounds.insert(variant, area);
        }
        let margins = self.margins(&bounds, is_interpolatable)?;
        let mut symbol = Symbol {
            version: self.version,
            is_interpolatable,
            has_multicolor_layers: false,
            has_hierarchical_layers: false,
            glyphs: Vec::new(),
        };
        for (&variant, &(node, _)) in &drawings {
            let shapes = node.descendants().filter(Node::is_element);
            for class in shapes.flat_map(classes).filter(|_| has_layers) {
                symbol.has_multicolor_layers |= class.starts_with("multicolor-");
                symbol.has_hierarchical_layers |= class.starts_with("hierarchical-");
            }
            let place = placement(node)?;
            let bounds = bounds[&variant];
            let (baseline, capline) = rows[&variant.1];
            let [left_margin, right_margin] = margins.of(variant)?;
            let mut writer = Writer {
                template: self,
                glyph: node,
                scale,
                place: Affine::translate((-bounds.x0 * scale, -bounds.y0 * scale))
                    * Affine::scale(scale)
                    * place,
                classes: BTreeSet::new(),
                out: String::new(),
            };
            writer.element(node)?;
            let points = |length: f64| (length * scale) as f32;
            symbol.glyphs.push(Glyph {
                weight: variant.0,
                size: variant.1,
                svg: writer.finish(bounds.size() * scale),
                baseline: points(bounds.y1 - baseline),
                capline: points(baseline - capline),
                left_margin: points(left_margin),
                right_margin: points(right_margin),
            });
        }
        Ok(symbol)
    }

    fn margins(
        &self,
        bounds: &BTreeMap<Variant, Rect>,
        is_interpolatable: bool,
    ) -> Result<Margins, Error> {
        let mut own = BTreeMap::new();
        for (&variant, &bounds) in bounds {
            if let Some(pair) = self.margin_pair(&format!("-{}", name(variant)), bounds)? {
                own.insert(variant, pair);
            }
        }
        let medium = own.get(&REGULAR).copied();
        let [light, small, black] = SOURCES.map(|variant| own.get(&variant).copied());
        let general = if !is_interpolatable {
            medium.or(small)
        } else if medium.is_some() || (light.is_none() && black.is_none()) {
            small.or(medium)
        } else {
            None
        };
        // `actool` finds the margins of the others between the ones of the three sources.
        let is_between = is_interpolatable && light.and(small).and(black).is_some();
        let general = match general {
            None if !is_between => Some(self.fixed_margins(bounds.get(&REGULAR))?),
            general => general,
        };
        Ok(Margins { own, general })
    }

    /// The margins that name no drawing. They are the ones of Regular-M.
    fn fixed_margins(&self, regular: Option<&Rect>) -> Result<[f64; 2], Error> {
        let margins = self.margin_pair("", regular.copied().unwrap_or_default())?;
        let margins = margins.ok_or_else(|| {
            Error::Invalid(
                "is missing margin guides: interpolatable margins on Ultralight-S, Regular-S, \
                 and Black-S, or fixed margins on Regular-M or Regular-S are required."
                    .to_string(),
            )
        })?;
        regular.map(|_| margins).ok_or_else(|| {
            Error::Invalid(
                "has fixed margin guides for a glyph which is absent: fixed margins found for \
                 Regular-M but no corresponding glyph exists."
                    .to_string(),
            )
        })
    }

    /// The space between a drawing and the lines at its left and right.
    fn margin_pair(&self, suffix: &str, drawing: Rect) -> Result<Option<[f64; 2]>, Error> {
        let side = |side: &str| {
            let id = format!("{side}-margin{suffix}");
            let Some(&node) = self.by_id.get(id.as_str()) else {
                return Ok(None);
            };
            // Before version 2 a margin was a box, and only its width counts.
            Ok(if self.version < 2.0 {
                self.bounds(node, true)?.map(|line| [line.width(); 2])
            } else {
                let line = self.bounds(node, false)?;
                line.map(|line| [drawing.x0 - line.x0, line.x0 - drawing.x1])
            })
        };
        let (left, right) = (side("left")?, side("right")?);
        Ok(left.zip(right).map(|(left, right)| [left[0], right[1]]))
    }

    /// The area of an element on the page, with the lines around its shapes if they are to
    /// count.
    fn bounds(&self, node: Node<'a, 'a>, with_lines: bool) -> Result<Option<Rect>, Error> {
        let place = placement(node)?;
        let area = self.area(node, with_lines)?;
        Ok(area.map(|area| place.transform_rect_bbox(area)))
    }

    /// The area of an element in its own coordinates. With lines, a shape without a width or a
    /// height does not count.
    fn area(&self, node: Node<'a, 'a>, with_lines: bool) -> Result<Option<Rect>, Error> {
        if node.tag_name().name() == "g" {
            let mut whole: Option<Rect> = None;
            for child in node.children().filter(Node::is_element) {
                let Some(area) = self.area(child, with_lines)? else {
                    continue;
                };
                let area = transform(child)?.transform_rect_bbox(area);
                if with_lines && (area.width() == 0.0 || area.height() == 0.0) {
                    continue;
                }
                whole = Some(whole.map_or(area, |whole| whole.union(area)));
            }
            return Ok(whole);
        }
        let Some(area) = shape_area(node)? else {
            return Ok(None);
        };
        let stroke = self.inherited(node, "stroke").unwrap_or("none");
        if !with_lines || stroke == "none" {
            return Ok(Some(area));
        }
        let width = self
            .inherited(node, "stroke-width")
            .map_or(Ok(1.0), length)?;
        Ok(Some(area.inflate(width / 2.0, width / 2.0)))
    }

    /// The value of a property for an element, which can be the one of a group around it.
    fn inherited(&self, node: Node<'a, 'a>, name: &str) -> Option<&'a str> {
        node.ancestors().find_map(|node| self.property(node, name))
    }

    /// The value of a property that the element itself has.
    fn property(&self, node: Node<'a, 'a>, name: &str) -> Option<&'a str> {
        let in_style = declarations(node.attribute("style").unwrap_or_default())
            .filter(|(key, _)| *key == name)
            .last();
        in_style
            .map(|(_, value)| value)
            .or_else(|| node.attribute(name))
            .or_else(|| {
                let classes: Vec<&str> = classes(node).collect();
                let mut rules = classes
                    .iter()
                    .rev()
                    .filter_map(|class| self.rules.get(class));
                rules.find_map(|rule| rule.get(name).copied())
            })
    }
}

/// The height of a capital letter in the font of the system, of its size.
const CAP_HEIGHT: f64 = 1443.0 / 2048.0;

/// The space at the left and the right of the drawings.
struct Margins {
    own: BTreeMap<Variant, [f64; 2]>,
    /// For a drawing that has none.
    general: Option<[f64; 2]>,
}

impl Margins {
    fn of(&self, variant: Variant) -> Result<[f64; 2], Error> {
        let margins = self.own.get(&variant).copied().or(self.general);
        margins.ok_or_else(|| {
            let name = name(variant);
            unsupported(format!("a {name} without margins beside others with them"))
        })
    }
}

/// The rules of the style sheets, by the class they are for.
#[derive(Default)]
struct Rules<'a> {
    by_class: BTreeMap<&'a str, BTreeMap<&'a str, &'a str>>,
}

impl<'a> Rules<'a> {
    fn get(&self, class: &str) -> Option<&BTreeMap<&'a str, &'a str>> {
        self.by_class.get(class)
    }

    fn read(&mut self, mut text: &'a str) -> Result<(), Error> {
        loop {
            text = text.trim_start();
            if let Some(comment) = text.strip_prefix("/*") {
                text = comment.split_once("*/").map_or("", |(_, rest)| rest);
                continue;
            }
            if text.is_empty() {
                return Ok(());
            }
            let rule = text
                .split_once('{')
                .and_then(|(selectors, rest)| Some((selectors, rest.split_once('}')?)));
            let Some((selectors, (body, rest))) = rule else {
                return Err(unsupported("a style sheet that ends early"));
            };
            text = rest;
            if body.contains("/*") || body.contains('!') {
                return Err(unsupported(format!("the style `{}`", body.trim())));
            }
            // No drawing has a text. Only the notes beside them have, as in the templates that other
            // tools than SF Symbols make. `text.a path` is not for the notes: `actool` applies it to
            // the shapes.
            let is_for_text = |it: &&str| {
                let is_part = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | '.');
                it.strip_prefix("text").is_some_and(|classes| {
                    classes.is_empty() || classes.starts_with('.') && classes.chars().all(is_part)
                })
            };
            let selectors = selectors.split(',').map(str::trim);
            for selector in selectors.filter(|it| !is_for_text(it)) {
                let class = selector.strip_prefix('.').filter(|class| {
                    let is_part = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | ':');
                    class.chars().all(is_part)
                });
                let class =
                    class.ok_or_else(|| unsupported(format!("a style for `{selector}`")))?;
                let properties = self.by_class.entry(class).or_default();
                properties.extend(declarations(body));
            }
        }
    }
}

/// The pairs of a name and a value in a style.
fn declarations(style: &str) -> impl Iterator<Item = (&str, &str)> {
    style
        .split(';')
        .filter_map(|declaration| declaration.split_once(':'))
        .map(|(name, value)| (name.trim(), value.trim()))
}

fn classes<'a>(node: Node<'a, 'a>) -> impl Iterator<Item = &'a str> {
    let classes = node.attribute("class").unwrap_or_default();
    classes.split_ascii_whitespace()
}

/// The structure of a drawing, which has to be the same in the ones that are mixed.
#[derive(Debug, PartialEq, Eq)]
enum Outline {
    Group(Vec<Outline>),
    /// The name of the element, and the kinds of the parts of a path.
    Shape(String, String),
}

impl Outline {
    fn of(node: Node<'_, '_>) -> Result<Self, Error> {
        let name = node.tag_name().name();
        Ok(match name {
            "g" => {
                let children = node.children().filter(Node::is_element);
                Self::Group(children.map(Self::of).collect::<Result<_, _>>()?)
            }
            "path" => {
                let path = path(node)?;
                let kinds = path.iter().map(|element| match element {
                    PathEl::MoveTo(_) => 'M',
                    PathEl::LineTo(_) => 'L',
                    PathEl::QuadTo(..) => 'Q',
                    PathEl::CurveTo(..) => 'C',
                    PathEl::ClosePath => 'Z',
                });
                Self::Shape(name.to_string(), kinds.collect())
            }
            "rect" | "circle" | "ellipse" | "line" | "polygon" | "polyline" => {
                Self::Shape(name.to_string(), String::new())
            }
            "text" => return Err(Error::Invalid("contains a text node".to_string())),
            "title" | "desc" | "metadata" => {
                return Err(Error::Invalid(format!("has a custom node: `{name}`")));
            }
            _ => return Err(unsupported(format!("the element `{name}`"))),
        })
    }

    fn is_empty(&self) -> bool {
        matches!(self, Self::Group(children) if children.iter().all(Self::is_empty))
    }

    fn children(&self) -> &[Self] {
        match self {
            Self::Group(children) => children,
            Self::Shape(..) => &[],
        }
    }

    /// Whether `actool` says that the system can mix the sources. It goes by the regular one,
    /// and does not look into a group that does not have as many children in each of them.
    fn can_mix(sources: [&Self; 3]) -> bool {
        let [light, regular, black] = sources;
        if let Self::Shape(..) = regular {
            return light == regular && black == regular;
        }
        let [light, regular, black] = sources.map(Self::children);
        light.len() != regular.len()
            || black.len() != regular.len()
            || (light.iter().zip(regular).zip(black))
                .all(|((light, regular), black)| Self::can_mix([light, regular, black]))
    }
}

/// `actool` stores most damaged paths as they are, and the system draws them as far as it can. So
/// this is not a reason to stop.
fn invalid_path(error: svgtypes::Error) -> Error {
    unsupported(format!("a damaged path ({error})"))
}

fn path(node: Node<'_, '_>) -> Result<BezPath, Error> {
    let segments = SimplifyingPathParser::from(node.attribute("d").unwrap_or_default());
    let elements = segments.map(|segment| {
        Ok(match segment.map_err(invalid_path)? {
            SimplePathSegment::MoveTo { x, y } => PathEl::MoveTo((x, y).into()),
            SimplePathSegment::LineTo { x, y } => PathEl::LineTo((x, y).into()),
            SimplePathSegment::Quadratic { x1, y1, x, y } => {
                PathEl::QuadTo((x1, y1).into(), (x, y).into())
            }
            SimplePathSegment::CurveTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => PathEl::CurveTo((x1, y1).into(), (x2, y2).into(), (x, y).into()),
            SimplePathSegment::ClosePath => PathEl::ClosePath,
        })
    });
    elements.collect()
}

/// The area that the points of a shape cover. For a curve they are outside of it, and `actool`
/// counts them. An empty path has none.
fn shape_area(node: Node<'_, '_>) -> Result<Option<Rect>, Error> {
    let at = |name: &str| node.attribute(name).map_or(Ok(0.0), length);
    let around = |x: f64, y: f64| {
        Ok(Rect::new(
            at("cx")? - x,
            at("cy")? - y,
            at("cx")? + x,
            at("cy")? + y,
        ))
    };
    Ok(Some(match node.tag_name().name() {
        "rect" => {
            let (x, y) = (at("x")?, at("y")?);
            Rect::new(x, y, x + at("width")?, y + at("height")?)
        }
        "circle" => around(at("r")?, at("r")?)?,
        "ellipse" => around(at("rx")?, at("ry")?)?,
        "line" => Rect::from_points((at("x1")?, at("y1")?), (at("x2")?, at("y2")?)),
        "polygon" | "polyline" => {
            let points = PointsParser::from(node.attribute("points").unwrap_or_default());
            let areas = points.map(|point| Rect::from_points(point, point));
            areas.reduce(|a, b| a.union(b)).unwrap_or_default()
        }
        "path" => {
            let path = path(node)?;
            if path.elements().is_empty() {
                return Ok(None);
            }
            path.control_box()
        }
        name => return Err(unsupported(format!("the element `{name}`"))),
    }))
}

fn length(text: &str) -> Result<f64, Error> {
    let number = text.trim();
    let number = number.strip_suffix("px").unwrap_or(number);
    let number = number
        .parse()
        .ok()
        .filter(|number: &f64| number.is_finite());
    number.ok_or_else(|| unsupported(format!("the length `{text}`")))
}

fn transform(node: Node<'_, '_>) -> Result<Affine, Error> {
    let Some(text) = node.attribute("transform") else {
        return Ok(Affine::IDENTITY);
    };
    let it: svgtypes::Transform = text
        .parse()
        .map_err(|error| unsupported(format!("the transform `{text}` ({error})")))?;
    Ok(Affine::new([it.a, it.b, it.c, it.d, it.e, it.f]))
}

/// Where an element is on the page.
fn placement(node: Node<'_, '_>) -> Result<Affine, Error> {
    node.ancestors()
        .filter(Node::is_element)
        .try_fold(Affine::IDENTITY, |place, node| Ok(transform(node)? * place))
}

/// Writes the SVG of a drawing, in the words that `actool` uses.
struct Writer<'t, 'a> {
    template: &'t Template<'a>,
    glyph: Node<'a, 'a>,
    scale: f64,
    /// From the coordinates of the drawing to the ones of the SVG.
    place: Affine,
    /// The classes of the shapes.
    classes: BTreeSet<&'a str>,
    out: String,
}

/// How the names of the classes begin that show a symbol in an editor. The system does not
/// get them.
const PREVIEW: &str = "SFSymbolsPreview";

/// The order of the attributes. Others follow, by name.
const ORDER: [&str; 36] = [
    "class",
    "clip-path",
    "clip-rule",
    "cx",
    "cy",
    "d",
    "stroke-dasharray",
    "stroke-dashoffset",
    "fill",
    "fill-opacity",
    "fill-rule",
    "height",
    "id",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "opacity",
    "points",
    "r",
    "rx",
    "ry",
    "stroke",
    "stroke-opacity",
    "stroke-width",
    "style",
    "transform",
    "width",
    "x",
    "x1",
    "x2",
    "y",
    "y1",
    "y2",
    "mask",
    "filter",
    "color",
];

/// The properties of a style that are attributes too.
const PROPERTIES: [&str; 16] = [
    "clip-rule",
    "color",
    "display",
    "fill",
    "fill-opacity",
    "fill-rule",
    "opacity",
    "stroke",
    "stroke-dasharray",
    "stroke-dashoffset",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-opacity",
    "stroke-width",
    "visibility",
];

impl<'a> Writer<'_, 'a> {
    fn element(&mut self, node: Node<'a, 'a>) -> Result<(), Error> {
        let name = node.tag_name().name();
        let mut attributes: BTreeMap<&str, String> = node
            .attributes()
            .map(|it| (it.name(), it.value().to_string()))
            .collect();
        for property in PROPERTIES {
            if let Some(value) = self.template.property(node, property) {
                attributes.insert(property, value.to_string());
            }
        }
        if let Some(value) = attributes.values().find(|value| value.contains("url(")) {
            return Err(unsupported(format!("`{value}`")));
        }
        // Not the one of a group, as in `actool`.
        if name != "g"
            && let Some(width) = attributes.get_mut("stroke-width")
        {
            *width = number(length(width)? * self.scale);
        }

        let class = |node: Node<'a, 'a>| {
            node.has_attribute("class").then(|| {
                classes(node)
                    .filter(|class| !class.starts_with(PREVIEW))
                    .collect()
            })
        };
        let mut classes: Option<Vec<&str>> = class(node);
        // The numbers that are always there, and the ones that only some have.
        let (always, sometimes): (&[&str], &[&str]) = match name {
            "rect" => (&["x", "y", "width", "height"], &["rx", "ry"]),
            "circle" => (&["cx", "cy", "r"], &[]),
            "ellipse" => (&["cx", "cy", "rx", "ry"], &[]),
            "line" => (&["x1", "x2", "y1", "y2"], &[]),
            _ => (&[], &[]),
        };
        for name in always {
            let value = attributes
                .get(name)
                .map_or(Ok(0.0), |value| length(value))?;
            attributes.insert(name, number(value));
        }
        for name in sometimes {
            if let Some(value) = attributes.get_mut(name) {
                *value = number(length(value)?);
            }
        }
        match name {
            "g" => {}
            _ => {
                // A shape without a class gets the one of the group around it.
                let mut groups = node.ancestors().skip(1);
                while classes.is_none()
                    && let Some(group) = groups.next()
                {
                    classes = class(group);
                    if group == self.glyph {
                        break;
                    }
                }
                self.classes.extend(classes.iter().flatten());
            }
        }
        match name {
            "path" => {
                attributes.insert("d", path_text(node)?);
            }
            "polygon" | "polyline" => {
                let points = PointsParser::from(node.attribute("points").unwrap_or_default());
                let numbers: Vec<String> = points.flat_map(|(x, y)| [x, y]).map(number).collect();
                attributes.insert("points", numbers.join(" "));
            }
            _ => {}
        }
        if let Some(classes) = classes {
            attributes.insert("class", classes.join(" "));
        }
        if node == self.glyph {
            let place = self.place.as_coeffs().map(number).join(" ");
            attributes.insert("id", "s".to_string());
            attributes.insert("transform", format!("matrix({place})"));
        }

        self.out.push('<');
        self.out.push_str(name);
        let others: Vec<&str> = attributes
            .keys()
            .copied()
            .filter(|name| !ORDER.contains(name))
            .collect();
        for name in ORDER.into_iter().chain(others) {
            if let Some(value) = attributes.get(name) {
                self.attribute(name, value);
            }
        }
        let children: Vec<Node> = node.children().filter(Node::is_element).collect();
        if name != "g" || children.is_empty() {
            self.out.push_str("/>");
            return Ok(());
        }
        self.out.push('>');
        for child in children {
            self.element(child)?;
        }
        self.out.push_str("</g>");
        Ok(())
    }

    fn attribute(&mut self, name: &str, value: &str) {
        self.out.push(' ');
        self.out.push_str(name);
        self.out.push_str("=\"");
        for c in value.chars() {
            match c {
                '&' => self.out.push_str("&amp;"),
                '<' => self.out.push_str("&lt;"),
                '>' => self.out.push_str("&gt;"),
                '"' => self.out.push_str("&quot;"),
                _ => self.out.push(c),
            }
        }
        self.out.push('"');
    }

    fn finish(mut self, size: Area) -> String {
        // It says how the layers of an animation move, and no shape has it.
        self.classes.insert("defaults");
        let mut styles = String::new();
        for class in &self.classes {
            let Some(rule) = self.template.rules.get(class) else {
                continue;
            };
            let (own, standard): (Vec<_>, Vec<_>) =
                rule.iter().partition(|(name, _)| name.starts_with('-'));
            styles.push_str(&format!(".{class}{{"));
            for (name, value) in standard.into_iter().chain(own) {
                styles.push_str(&format!("{name}:{value};"));
            }
            styles.push('}');
        }
        if !styles.is_empty() {
            styles = format!("<defs><style>{styles}</style></defs>");
        }
        let [width, height] = [size.width, size.height].map(number);
        let shapes = self.out;
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg version=\"1.1\" \
             viewBox=\"0 0 {width} {height}\">{styles}{shapes}</svg>\n"
        )
    }
}

/// A path with the commands of the file, but with other numbers and spaces.
fn path_text(node: Node<'_, '_>) -> Result<String, Error> {
    let mut out = String::new();
    for segment in PathParser::from(node.attribute("d").unwrap_or_default()) {
        let segment = segment.map_err(invalid_path)?;
        let flag = |flag: bool| f64::from(u8::from(flag));
        let (abs, command, numbers) = match segment {
            PathSegment::MoveTo { abs, x, y } => (abs, 'M', vec![x, y]),
            PathSegment::LineTo { abs, x, y } => (abs, 'L', vec![x, y]),
            PathSegment::HorizontalLineTo { abs, x } => (abs, 'H', vec![x]),
            PathSegment::VerticalLineTo { abs, y } => (abs, 'V', vec![y]),
            PathSegment::CurveTo {
                abs,
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => (abs, 'C', vec![x1, y1, x2, y2, x, y]),
            PathSegment::SmoothCurveTo { abs, x2, y2, x, y } => (abs, 'S', vec![x2, y2, x, y]),
            PathSegment::Quadratic { abs, x1, y1, x, y } => (abs, 'Q', vec![x1, y1, x, y]),
            PathSegment::SmoothQuadratic { abs, x, y } => (abs, 'T', vec![x, y]),
            PathSegment::EllipticalArc {
                abs,
                rx,
                ry,
                x_axis_rotation,
                large_arc,
                sweep,
                x,
                y,
            } => {
                let flags = [large_arc, sweep].map(flag);
                let numbers = vec![rx, ry, x_axis_rotation, flags[0], flags[1], x, y];
                (abs, 'A', numbers)
            }
            PathSegment::ClosePath { abs } => (abs, 'Z', vec![]),
        };
        out.push(if abs {
            command
        } else {
            command.to_ascii_lowercase()
        });
        for (index, &value) in numbers.iter().enumerate() {
            if index > 0 && value >= 0.0 {
                out.push(' ');
            }
            out.push_str(&number(value));
        }
    }
    Ok(out)
}

/// A number with six digits, as `%g` of C writes it.
fn number(value: f64) -> String {
    const DIGITS: i32 = 6;
    let trimmed = |number: &str| {
        let number = if number.contains('.') {
            number.trim_end_matches('0').trim_end_matches('.')
        } else {
            number
        };
        number.to_string()
    };
    let scientific = format!("{value:.*e}", DIGITS as usize - 1);
    let (digits, exponent) = scientific.split_once('e').expect("it has an exponent");
    let exponent: i32 = exponent.parse().expect("the exponent is a number");
    if (-4..DIGITS).contains(&exponent) {
        return trimmed(&format!("{value:.*}", (DIGITS - 1 - exponent) as usize));
    }
    let sign = if exponent < 0 { '-' } else { '+' };
    format!("{}e{sign}{:02}", trimmed(digits), exponent.abs())
}
