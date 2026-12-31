//! Draws the first page of a PDF, or an SVG, as `actool` does for an asset catalogue, and
//! reads the SVG of a custom symbol.
//!
//! `resvg` and `hayro` do the drawing. What is here makes the result the one of `actool`:
//! the size of the bitmap, the place of the drawing in it, the colours of a gradient, and
//! edges as smooth as the ones of Core Graphics.

mod gradient;
mod pdf;
mod resize;
mod svg;
pub mod symbol;
mod text;

use std::ops::Range;

use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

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

/// The pixels of a JPEG. One that is damaged or cut short is an error.
pub fn jpeg(bytes: &[u8]) -> Result<Bitmap, String> {
    // The library can make RGB of gray pixels and of ones that are stored as RGB, but not BGRA.
    let options = DecoderOptions::default()
        .set_strict_mode(true)
        .jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    let pixels = decoder.decode().map_err(|error| {
        // Its messages can end with a line break.
        format!("invalid JPEG: {}", error.to_string().trim_end())
    })?;
    let size = decoder.dimensions().ok_or("invalid JPEG: it has no size")?;
    let (pixels, _) = pixels.as_chunks();
    Ok(Bitmap {
        width: size.0 as u32,
        height: size.1 as u32,
        pixels: pixels.iter().map(|&[r, g, b]| [b, g, r, 255]).collect(),
    })
}

/// One picture of an animation: row-major RGBA, alpha not premultiplied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[u8; 4]>,
}

/// The PNG file of a picture in sRGB.
pub fn png(bitmap: &Bitmap) -> Result<Vec<u8>, String> {
    let colors = bitmap.pixels.iter().map(|&[blue, green, red, alpha]| {
        let full = u16::from(alpha.max(1));
        let straight = |color: u8| ((u16::from(color) * 255 + full / 2) / full).min(255) as u8;
        [straight(red), straight(green), straight(blue), alpha]
    });
    let frame = Frame {
        width: bitmap.width,
        height: bitmap.height,
        pixels: colors.collect(),
    };
    animation(&[frame], 0, 0)
}

/// The PNG file of pictures in sRGB that have the same size. More than one of them are an
/// animation, which shows each for `milliseconds` and plays `plays` times, or for ever with 0.
pub fn animation(frames: &[Frame], milliseconds: u16, plays: u32) -> Result<Vec<u8>, String> {
    let first = frames.first().ok_or("there is no picture")?;
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, first.width, first.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
    let write = || {
        if frames.len() > 1 {
            encoder.set_animated(frames.len() as u32, plays)?;
            encoder.set_frame_delay(milliseconds, 1000)?;
        }
        let mut writer = encoder.write_header()?;
        for frame in frames {
            writer.write_image_data(frame.pixels.as_flattened())?;
        }
        writer.finish()
    };
    write().map_err(|error: png::EncodingError| error.to_string())?;
    Ok(file)
}

/// The size of the first page of a PDF, in points.
pub fn pdf_page_size(bytes: Vec<u8>) -> Result<(f64, f64), String> {
    Ok(pdf::Pdf::read(bytes)?.page_size())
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

/// An image in the picture of an Icon Composer file.
#[derive(Debug)]
pub struct Layer {
    svg: svg::Svg,
}

impl Layer {
    pub fn svg(bytes: &[u8]) -> Result<Self, String> {
        let svg = svg::Svg::read(bytes)?;
        Ok(Self { svg })
    }

    /// An SVG that gets another fill, for which only the alpha of the bitmap counts. As with
    /// `actool`, this fills each shape, also one that has no fill or does not show.
    pub fn svg_shapes(bytes: &[u8]) -> Result<Self, String> {
        let svg = svg::Svg::read_shapes(bytes)?;
        Ok(Self { svg })
    }

    /// A PNG or a JPEG, with its size.
    pub fn image(bytes: Vec<u8>, width: u32, height: u32) -> Result<Self, String> {
        let svg = svg::Svg::of_image(bytes, width, height)?;
        Ok(Self { svg })
    }

    /// Draw it with `scale` pixels for each point, on a square with sides of `side` pixels.
    /// Its middle goes to `center`. The columns and the rows of its area come back too.
    pub fn draw(
        &self,
        side: u16,
        scale: f64,
        center: [f64; 2],
    ) -> Result<(Bitmap, [Range<f64>; 2]), String> {
        self.svg.draw_on_square(side, scale, center)
    }

    /// What is not in its bitmap, each one a phrase.
    pub fn warnings(&self) -> &[&'static str] {
        &self.svg.warnings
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
    /// More than any image an app can show, and the libraries count in 16 bits.
    const LONGEST: f64 = 16384.0;

    /// `width` and `height` are in pixels.
    fn new(width: f64, height: f64) -> Result<Self, String> {
        /// Half a gigabyte.
        const MOST_PIXELS: f64 = (1 << 27) as f64;
        const MOST_DRAWN: u64 = 1 << 25;
        if !(width <= Self::LONGEST && height <= Self::LONGEST && width * height <= MOST_PIXELS) {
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
