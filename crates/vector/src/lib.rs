//! Draws the first page of a PDF, or an SVG, as `actool` does for an asset catalogue.
//!
//! `resvg` and `hayro` do the drawing. What is here makes the result the one of `actool`:
//! the size of the bitmap, the place of the drawing in it, the colours of a gradient, and
//! edges as smooth as the ones of Core Graphics.

mod gradient;
mod pdf;
mod svg;

/// A drawing that was read, and can be drawn at any scale.
#[derive(Debug)]
pub struct Drawing {
    source: Source,
}

#[derive(Debug)]
enum Source {
    Svg(Box<svg::Svg>),
    Pdf(pdf::Pdf),
}

/// Row-major BGRA, alpha premultiplied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[u8; 4]>,
}

impl Drawing {
    pub fn svg(bytes: &[u8]) -> Result<Self, String> {
        let source = Source::Svg(Box::new(svg::Svg::read(bytes)?));
        Ok(Self { source })
    }

    pub fn pdf(bytes: Vec<u8>) -> Result<Self, String> {
        let source = Source::Pdf(pdf::Pdf::read(bytes)?);
        Ok(Self { source })
    }

    /// Draw it with `scale` pixels for each point.
    pub fn draw(&self, scale: u16) -> Result<Bitmap, String> {
        match &self.source {
            Source::Svg(svg) => svg.draw(scale),
            Source::Pdf(pdf) => pdf.draw(scale),
        }
    }

    /// Whether a program that follows the PDF standard draws it turned. `actool` does not.
    pub fn is_turned(&self) -> bool {
        match &self.source {
            Source::Svg(_) => false,
            Source::Pdf(pdf) => pdf.is_turned(),
        }
    }

    /// What is not in the bitmaps drawn so far, each one a phrase.
    pub fn warnings(&self) -> Vec<&'static str> {
        match &self.source {
            Source::Svg(svg) => svg.warnings.clone(),
            Source::Pdf(pdf) => pdf.warnings(),
        }
    }
}

/// The size of a bitmap, and how much larger the drawing for it is.
#[derive(Debug, Clone, Copy)]
struct Canvas {
    width: u32,
    height: u32,
    /// How many times wider and higher the drawing is made. Core Graphics finds how much of a
    /// pixel a shape covers more exactly than the libraries do: the average of small pixels
    /// comes close to it.
    detail: u32,
}

impl Canvas {
    const MOST_DETAIL: u32 = 4;

    /// `width` and `height` are in pixels.
    fn new(width: f64, height: f64) -> Result<Self, String> {
        /// More than any image an app can show, and the libraries count in 16 bits.
        const LONGEST: f64 = 16384.0;
        /// Half a gigabyte.
        const MOST_PIXELS: f64 = (1 << 27) as f64;
        const MOST_DRAWN: u64 = 1 << 25;
        if !(width <= LONGEST && height <= LONGEST && width * height <= MOST_PIXELS) {
            return Err(format!("{width}×{height} pixels are too many"));
        }
        let (width, height) = ((width as u32).max(1), (height as u32).max(1));
        let fits = |detail: &u32| {
            let pixels = u64::from(width * detail) * u64::from(height * detail);
            pixels <= MOST_DRAWN && u16::try_from(width.max(height) * detail).is_ok()
        };
        let detail = (1..=Self::MOST_DETAIL).rev().find(fits).unwrap_or(1);
        Ok(Self {
            width,
            height,
            detail,
        })
    }

    fn drawn_width(self) -> u32 {
        self.width * self.detail
    }

    fn drawn_height(self) -> u32 {
        self.height * self.detail
    }

    /// Make the bitmap of a drawing, which is RGBA with premultiplied alpha.
    fn bitmap(self, drawn: &[u8]) -> Bitmap {
        let (drawn, _) = drawn.as_chunks::<4>();
        let detail = self.detail as usize;
        let count = self.detail * self.detail;
        let row = self.width as usize * detail;
        let pixels = drawn
            .chunks(row * detail)
            .flat_map(|rows| {
                (0..self.width as usize).map(move |x| {
                    let mut sum = [0; 4];
                    for row in rows.chunks(row) {
                        for pixel in &row[x * detail..][..detail] {
                            for (sum, part) in sum.iter_mut().zip(pixel) {
                                *sum += u32::from(*part);
                            }
                        }
                    }
                    let [red, green, blue, alpha] =
                        sum.map(|sum| ((sum + count / 2) / count) as u8);
                    [blue, green, red, alpha]
                })
            })
            .collect();
        Bitmap {
            width: self.width,
            height: self.height,
            pixels,
        }
    }
}
