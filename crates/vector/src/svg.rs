//! Drawing an SVG with `resvg`.

use std::ops::Range;
use std::sync::Arc;

use resvg::tiny_skia::{Pixmap, Transform};
use usvg::roxmltree::{Document, ParsingOptions};
use usvg::{ImageHrefResolver, ImageKind, Options, Resolvers, Tree, WriteOptions};

use crate::text::Fonts;
use crate::{Bitmap, Canvas, gradient};

#[derive(Debug)]
pub struct Svg {
    tree: Tree,
    pub warnings: Vec<&'static str>,
}

impl Svg {
    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        Self::read_with(bytes, None)
    }

    /// Read it with each shape filled.
    pub fn read_shapes(bytes: &[u8]) -> Result<Self, String> {
        // White, because a mask shows what is white in it.
        let style = "* { fill: #fff !important; fill-opacity: 1 !important; \
                     stroke-opacity: 1 !important; opacity: 1 !important; \
                     display: inline !important }";
        Self::read_with(bytes, Some(style.to_string()))
    }

    fn read_with(bytes: &[u8], style_sheet: Option<String>) -> Result<Self, String> {
        let text = str::from_utf8(bytes).map_err(|error| error.to_string())?;
        let options = Options {
            // `actool` takes a point as the unit, so an inch has 72.
            dpi: 72.0,
            // The size of text that has none, as in `actool` and in browsers.
            font_size: 16.0,
            style_sheet,
            ..Options::default()
        };
        let fonts = Fonts::default();
        let resolvers = Resolvers {
            font: &fonts,
            image_href: ImageHrefResolver {
                // Not a file of the computer that builds the app.
                resolve_string: Box::new(|_, _, _| None),
                ..ImageHrefResolver::default()
            },
        };
        let xml = ParsingOptions {
            allow_dtd: true,
            ..ParsingOptions::default()
        };
        let document =
            Document::parse_with_options(text, xml).map_err(|error| error.to_string())?;
        let mut tree = Tree::from_xmltree(&document, &options, &resolvers)
            .map_err(|error| error.to_string())?;
        if !tree.linear_gradients().is_empty() || !tree.radial_gradients().is_empty() {
            let text = gradient::with_apple_colors(&tree.to_string(&WriteOptions::default()));
            tree =
                Tree::from_str(&text, &options, &resolvers).map_err(|error| error.to_string())?;
        }

        let mut warnings: Vec<_> = fonts.warnings().collect();
        let elements = || document.descendants().filter(|node| node.is_element());
        if elements().any(|node| match node.tag_name().name() {
            "tspan" => ["x", "y", "dx", "dy"]
                .iter()
                .any(|it| node.has_attribute(*it)),
            "textPath" => true,
            _ => false,
        }) {
            warnings
                .push("Xcode ignores the place of a line in its text, and may draw it elsewhere");
        }
        if elements().any(|node| {
            let is_link = |name: &str| name == "href";
            node.tag_name().name() == "image"
                && node
                    .attributes()
                    .any(|it| is_link(it.name()) && !it.value().trim().starts_with("data:"))
        }) {
            warnings.push("an image that is in another file is not drawn");
        }
        Ok(Self { tree, warnings })
    }

    /// An SVG with nothing but this PNG or JPEG.
    pub fn of_image(bytes: Vec<u8>, width: u32, height: u32) -> Result<Self, String> {
        let bytes = Arc::new(bytes);
        let resolvers = Resolvers {
            image_href: ImageHrefResolver {
                resolve_string: Box::new(move |_, _, _| {
                    let bytes = Arc::clone(&bytes);
                    Some(if bytes.starts_with(b"\x89PNG") {
                        ImageKind::PNG(bytes)
                    } else {
                        ImageKind::JPEG(bytes)
                    })
                }),
                ..ImageHrefResolver::default()
            },
            ..Resolvers::default()
        };
        let size = format!(r#"width="{width}" height="{height}""#);
        let text = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" {size}><image {size} href="it"/></svg>"#
        );
        let tree = Tree::from_str(&text, &Options::default(), &resolvers)
            .map_err(|error| error.to_string())?;
        Ok(Self {
            tree,
            warnings: Vec::new(),
        })
    }

    pub fn draw_on_square(
        &self,
        side: u16,
        scale: f64,
        center: [f64; 2],
    ) -> Result<(Bitmap, [Range<f64>; 2]), String> {
        let canvas = Canvas::new(side.into(), side.into())?;
        let mut drawn = Pixmap::new(canvas.drawn_width(), canvas.drawn_height())
            .ok_or("the drawing is too large")?;
        // `actool` makes whole pixels of the size, and of the place.
        let size = self.tree.size();
        let [width, height] =
            [size.width(), size.height()].map(|points| whole(f64::from(points) * scale));
        let left = (center[0] - width / 2.0).floor();
        let top = (center[1] - height / 2.0).floor();
        // The library stops the program for a shape that is much too large.
        let fits = |length: f64| length.abs() <= Canvas::LONGEST;
        if !(scale > 0.0 && [width, height, left, top].into_iter().all(fits)) {
            return Err("its size or its place cannot be drawn".to_string());
        }
        let detail = f64::from(canvas.detail);
        let [scale, x, y] = [scale, left, top].map(|value| (value * detail) as f32);
        let transform = Transform::from_row(scale, 0.0, 0.0, scale, x, y);
        resvg::render(&self.tree, transform, &mut drawn.as_mut());
        let mut bitmap = canvas.bitmap(drawn.data());
        // What is outside of the drawing's own area does not show.
        let (columns, rows) = (left..left + width, top..top + height);
        for (index, pixel) in bitmap.pixels.iter_mut().enumerate() {
            let [x, y] = [index % usize::from(side), index / usize::from(side)]
                .map(|place| f64::from(place as u32));
            if !columns.contains(&x) || !rows.contains(&y) {
                *pixel = [0; 4];
            }
        }
        Ok((bitmap, [columns, rows]))
    }

    pub fn draw(&self, scale: u16) -> Result<Bitmap, String> {
        let size = self.tree.size();
        let pixels = |points: f32| whole(f64::from(points) * f64::from(scale));
        let canvas = Canvas::new(pixels(size.width()), pixels(size.height()))?;
        let mut drawn = Pixmap::new(canvas.drawn_width(), canvas.drawn_height())
            .ok_or("the drawing is too large")?;
        let scale = f64::from(scale) * f64::from(canvas.detail);
        // Core Graphics counts from the bottom, so a part of a pixel is left over at the top.
        let top = f64::from(canvas.drawn_height()) - f64::from(size.height()) * scale;
        let transform = Transform::from_row(scale as f32, 0.0, 0.0, scale as f32, 0.0, top as f32);
        resvg::render(&self.tree, transform, &mut drawn.as_mut());
        Ok(canvas.bitmap(drawn.data()))
    }
}

/// The pixels that a length needs.
fn whole(pixels: f64) -> f64 {
    /// For a length that is a whole number but for its rounding.
    const NOTHING: f64 = 1e-3;
    (pixels - NOTHING).ceil()
}
