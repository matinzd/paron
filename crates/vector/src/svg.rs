//! Drawing an SVG with `resvg`.

use resvg::tiny_skia::{Pixmap, Transform};
use usvg::roxmltree::{Document, ParsingOptions};
use usvg::{ImageHrefResolver, Options, Resolvers, Tree, WriteOptions};

use crate::{Bitmap, Canvas, gradient};

#[derive(Debug)]
pub struct Svg {
    tree: Tree,
    pub warnings: Vec<&'static str>,
}

impl Svg {
    pub fn read(bytes: &[u8]) -> Result<Self, String> {
        let text = str::from_utf8(bytes).map_err(|error| error.to_string())?;
        let options = Options {
            // `actool` takes a point as the unit, so an inch has 72.
            dpi: 72.0,
            ..Options::default()
        };
        let resolvers = Resolvers {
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

        let mut warnings = Vec::new();
        let elements = || document.descendants().filter(|node| node.is_element());
        if elements().any(|node| node.tag_name().name() == "text") {
            warnings.push("its text is not drawn: turn the text into outlines");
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

    pub fn draw(&self, scale: u16) -> Result<Bitmap, String> {
        /// For a size that is a whole number but for its rounding.
        const NOTHING: f64 = 1e-3;
        let size = self.tree.size();
        let pixels = |points: f32| (f64::from(points) * f64::from(scale) - NOTHING).ceil();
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
