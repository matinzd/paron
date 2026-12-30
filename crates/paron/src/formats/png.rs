//! PNG images, decoded to 8-bit RGBA.
//!
//! Reads every colour type, bit depth and interlacing the format has, and says
//! whether the numbers mean sRGB. [`decode_as_srgb`] converts them when they do not.

use moxcms::{
    Chromaticity, ColorPrimaries, ColorProfile, DataColorSpace, Layout, ToneReprCurve,
    TransformOptions, Xyzd,
};

use crate::formats::inflate::inflate;

/// A decoded image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Png {
    pub width: u32,
    pub height: u32,
    /// Row-major RGBA, eight bits a channel, alpha not premultiplied.
    pub pixels: Vec<[u8; 4]>,
    /// Whether the samples are grey levels rather than colours.
    pub gray: bool,
    /// Whether the colours are sRGB, which is also what an image that says
    /// nothing is taken for.
    pub srgb: bool,
}

/// What a PNG file starts with.
pub const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// The most pixels an image may have: 16384 by 16384, past what iOS can draw.
const MAX_PIXELS: u64 = 1 << 28;

/// The primaries and white point of sRGB as `cHRM` stores them.
const SRGB_CHROMATICITIES: [u32; 8] = [31270, 32900, 64000, 33000, 30000, 60000, 15000, 6000];

struct Header {
    width: usize,
    height: usize,
    depth: usize,
    color: u8,
    interlaced: bool,
}

/// What a file says about its colours.
#[derive(Default)]
struct Declared {
    srgb: bool,
    profile: Option<Vec<u8>>,
    gamma: Option<u32>,
    chromaticities: Option<[u32; 8]>,
    is_gray: bool,
    /// Whether the colours are in a palette that has no transparency.
    is_solid_palette: bool,
}

impl Declared {
    fn is_srgb(&self) -> bool {
        if self.srgb {
            return true;
        }
        if let Some(profile) = &self.profile {
            return names_srgb(profile);
        }
        // `actool` does not look at the chromaticities of a file without a gamma.
        let Some(gamma) = self.gamma else {
            return true;
        };
        // A gamma of 1/2.2, give or take what editors round it to.
        let is_near = |value: u32, expected| value.abs_diff(expected) < 1000;
        let gamma = is_near(gamma, 45455);
        let chromaticities = self.chromaticities.unwrap_or(SRGB_CHROMATICITIES);
        let mut pairs = chromaticities.into_iter().zip(SRGB_CHROMATICITIES);
        gamma && pairs.all(|(value, expected)| is_near(value, expected))
    }

    /// The profile of the picture, or none when it is for pictures of another kind, such as print
    /// colours. `actool` ignores such a one.
    fn profile(&self) -> Result<Option<ColorProfile>, String> {
        if let Some(profile) = &self.profile {
            let profile = ColorProfile::new_from_slice(profile).map_err(named)?;
            let expected = match self.is_gray {
                true => DataColorSpace::Gray,
                false => DataColorSpace::Rgb,
            };
            return Ok(Some(profile).filter(|it| it.color_space == expected));
        }
        let mut profile = ColorProfile::new_srgb();
        if let Some(values) = self.chromaticities {
            let [white, red, green, blue] = [0, 2, 4, 6].map(|at| {
                let part = |at: usize| (f64::from(values[at]) / 100_000.0) as f32;
                Chromaticity::new(part(at), part(at + 1))
            });
            let primaries = ColorPrimaries { red, green, blue };
            profile.update_rgb_colorimetry(white.to_xyyb(), primaries);
        }
        if let Some(gamma) = self.gamma.filter(|it| *it > 0) {
            let curve = ToneReprCurve::Parametric(vec![(100_000.0 / f64::from(gamma)) as f32]);
            profile.cicp = None;
            profile.red_trc = Some(curve.clone());
            profile.green_trc = Some(curve.clone());
            profile.blue_trc = Some(curve);
        }
        Ok(Some(profile))
    }
}

/// Decode a PNG file.
pub fn decode(data: &[u8]) -> Result<Png, String> {
    Ok(read(data)?.0)
}

/// Decode a PNG file and convert its colours to sRGB. The second value says what is not as with
/// `actool`.
pub fn decode_as_srgb(data: &[u8]) -> Result<(Png, Option<String>), String> {
    let (mut image, declared) = read(data)?;
    if image.srgb {
        return Ok((image, None));
    }
    image.srgb = true;
    let converted = declared.profile().and_then(|profile| match profile {
        Some(profile) => convert(&mut image.pixels, &profile),
        None => Ok(false),
    });
    let warning = match converted {
        // `actool` has no picture for a wide screen of one with such a palette.
        Ok(is_wide) => (is_wide && !declared.is_solid_palette).then(|| WIDE_COLOURS.to_string()),
        Err(error) => Some(format!("{error}, so the colours are read as sRGB")),
    };
    Ok((image, warning))
}

/// What to say about an image with colours that only a wide screen shows.
const WIDE_COLOURS: &str = "some colours are outside sRGB, and look less bright than with Xcode";

/// Convert pixels to sRGB, and say whether a colour was outside it. Such a colour becomes the nearest
/// one.
fn convert(pixels: &mut [[u8; 4]], from: &ColorProfile) -> Result<bool, String> {
    let layout = if from.color_space == DataColorSpace::Gray {
        Layout::GrayAlpha
    } else {
        Layout::Rgba
    };
    let transform = |from: &ColorProfile, from_layout, to: &ColorProfile, to_layout| {
        let options = TransformOptions {
            prefer_fixed_point: false,
            ..TransformOptions::default()
        };
        from.create_transform_f32(from_layout, to, to_layout, options)
            .map_err(named)
    };
    let srgb = ColorProfile::new_srgb();
    let there = transform(from, layout, &srgb, Layout::Rgba)?;
    // A colour outside sRGB is another one after the way back.
    let back = match layout == Layout::Rgba && shown_area(from) > shown_area(&srgb) * 1.05 {
        true => Some(transform(&srgb, Layout::Rgba, from, layout)?),
        false => None,
    };
    let mut is_wide = false;
    for part in pixels.chunks_mut(1 << 12) {
        // A grey level is in each of the three colours.
        let skipped = 4 - layout.channels();
        let numbers: Vec<_> = part
            .iter()
            .flat_map(|pixel| &pixel[skipped..])
            .map(|&it| f32::from(it) / 255.0)
            .collect();
        let mut converted = vec![0.0; part.len() * 4];
        there.transform(&numbers, &mut converted).map_err(named)?;
        if let Some(back) = &back {
            let mut returned = vec![0.0; numbers.len()];
            back.transform(&converted, &mut returned).map_err(named)?;
            let pairs = numbers.as_chunks().0.iter().zip(returned.as_chunks().0);
            is_wide |= pairs
                .filter(|(old, _): &(&[f32; 4], &[f32; 4])| old[3] > 0.0)
                .any(|(old, new)| {
                    old.iter()
                        .zip(new)
                        .any(|(a, b)| (a - b).abs() > 1.0 / 255.0)
                });
        }
        for (pixel, color) in part.iter_mut().zip(converted.as_chunks::<4>().0) {
            for (old, new) in pixel.iter_mut().zip(&color[..3]) {
                *old = (new * 255.0).round() as u8;
            }
        }
    }
    Ok(is_wide)
}

fn named(error: impl std::fmt::Display) -> String {
    format!("the colour profile: {error}")
}

/// The size of the triangle of colours that a profile can show, in the chart of all colours.
fn shown_area(profile: &ColorProfile) -> f64 {
    let place = |color: Xyzd| {
        let sum = color.x + color.y + color.z;
        [color.x / sum, color.y / sum]
    };
    let [red, green, blue] = [
        profile.red_colorant,
        profile.green_colorant,
        profile.blue_colorant,
    ]
    .map(place);
    let side = |to: [f64; 2]| [to[0] - red[0], to[1] - red[1]];
    let (one, two) = (side(green), side(blue));
    (one[0] * two[1] - one[1] * two[0]).abs() / 2.0
}

fn read(data: &[u8]) -> Result<(Png, Declared), String> {
    let mut rest = data.strip_prefix(SIGNATURE).ok_or("not a PNG file")?;
    let mut header = None;
    let mut palette: &[u8] = &[];
    let mut transparency: &[u8] = &[];
    let mut compressed = Vec::new();
    let mut declared = Declared::default();
    loop {
        let (length, tail) = rest.split_first_chunk().ok_or("the file is cut short")?;
        let (kind, tail) = tail
            .split_first_chunk::<4>()
            .ok_or("the file is cut short")?;
        let (body, tail) = tail
            .split_at_checked(u32::from_be_bytes(*length) as usize)
            .ok_or("the file is cut short")?;
        match kind {
            b"IHDR" => header = Some(read_header(body)?),
            b"PLTE" => palette = body,
            b"tRNS" => transparency = body,
            b"IDAT" => compressed.extend_from_slice(body),
            // Only one of the two should be there. `actool` takes the first one.
            b"sRGB" => declared.srgb = declared.profile.is_none(),
            b"iCCP" => declared.profile = Some(profile(body)),
            b"gAMA" => declared.gamma = numbers(body).next(),
            b"cHRM" => {
                declared.chromaticities = numbers(body).collect::<Vec<_>>().try_into().ok();
            }
            b"IEND" => break,
            // An upper-case first letter marks a chunk no reader may ignore.
            [b'A'..=b'Z', ..] => {
                let kind = String::from_utf8_lossy(kind);
                return Err(format!("the critical chunk {kind} is not known"));
            }
            _ => {}
        }
        // Four bytes of checksum follow the body.
        rest = tail.get(4..).ok_or("the file is cut short")?;
    }
    let header = header.ok_or("the file has no header")?;
    declared.is_gray = matches!(header.color, 0 | 4);
    declared.is_solid_palette = header.color == 3 && transparency.is_empty();
    let image = Png {
        width: header.width as u32,
        height: header.height as u32,
        pixels: read_pixels(&header, &compressed, palette, transparency)?,
        gray: declared.is_gray,
        srgb: declared.is_srgb(),
    };
    Ok((image, declared))
}

fn numbers(body: &[u8]) -> impl Iterator<Item = u32> {
    let (numbers, _) = body.as_chunks();
    numbers.iter().map(|bytes| u32::from_be_bytes(*bytes))
}

fn read_header(body: &[u8]) -> Result<Header, String> {
    let &[
        w0,
        w1,
        w2,
        w3,
        h0,
        h1,
        h2,
        h3,
        depth,
        color,
        0,
        0,
        interlace,
    ] = body
    else {
        return Err("the header is not a PNG header".to_string());
    };
    let width = u32::from_be_bytes([w0, w1, w2, w3]);
    let height = u32::from_be_bytes([h0, h1, h2, h3]);
    let area = u64::from(width) * u64::from(height);
    if area == 0 || area > MAX_PIXELS {
        return Err(format!("an image of {width}x{height} is not supported"));
    }
    if !matches!(
        (color, depth),
        (0, 1 | 2 | 4 | 8 | 16) | (3, 1 | 2 | 4 | 8) | (2 | 4 | 6, 8 | 16)
    ) || interlace > 1
    {
        return Err(format!("colour type {color} at {depth} bits is not PNG"));
    }
    Ok(Header {
        width: width as usize,
        height: height as usize,
        depth: depth as usize,
        color,
        interlaced: interlace == 1,
    })
}

/// The colour profile in an `iCCP` chunk. An empty one is damaged.
fn profile(body: &[u8]) -> Vec<u8> {
    /// More than any display profile needs.
    const LARGEST: usize = 1 << 22;
    let name = body.iter().position(|&byte| byte == 0);
    // The name, its end, and a compression method come before the zlib stream.
    name.and_then(|name| body.get(name + 4..))
        .and_then(|deflated| inflate(deflated, LARGEST).ok())
        .unwrap_or_default()
}

/// Whether a colour profile is the one of sRGB, by its description.
pub(super) fn names_srgb(profile: &[u8]) -> bool {
    let says = |text: &[u8]| profile.windows(text.len()).any(|window| window == text);
    says(b"sRGB") || says(b"s\0R\0G\0B")
}

fn read_pixels(
    header: &Header,
    compressed: &[u8],
    palette: &[u8],
    transparency: &[u8],
) -> Result<Vec<[u8; 4]>, String> {
    let channels = match header.color {
        0 | 3 => 1,
        4 => 2,
        2 => 3,
        _ => 4,
    };
    let bits = channels * header.depth;
    // Each pass: where it starts and how far apart its pixels are.
    let passes: &[[usize; 4]] = if header.interlaced {
        &[
            [0, 0, 8, 8],
            [4, 0, 8, 8],
            [0, 4, 4, 8],
            [2, 0, 4, 4],
            [0, 2, 2, 4],
            [1, 0, 2, 2],
            [0, 1, 1, 2],
        ]
    } else {
        &[[0, 0, 1, 1]]
    };
    let size = |[x, y, dx, dy]: [usize; 4]| {
        (
            header.width.saturating_sub(x).div_ceil(dx),
            header.height.saturating_sub(y).div_ceil(dy),
        )
    };
    let row_length = |columns: usize| (columns * bits).div_ceil(8);
    let expected = passes
        .iter()
        .map(|&pass| size(pass))
        .filter(|&(columns, _)| columns > 0)
        .map(|(columns, rows)| rows * (1 + row_length(columns)))
        .sum();

    // The two bytes before the deflate stream are the zlib header.
    let deflated = compressed.get(2..).ok_or("the image has no pixels")?;
    let data = inflate(deflated, expected)?;
    if data.len() < expected {
        return Err("the image has fewer pixels than its size says".to_string());
    }

    let mut pixels = vec![[0; 4]; header.width * header.height];
    let mut data = data.as_slice();
    let step = bits.div_ceil(8);
    for &pass in passes {
        let (columns, rows) = size(pass);
        if columns == 0 {
            continue;
        }
        let [x, y, dx, dy] = pass;
        let mut previous = vec![0; row_length(columns)];
        for row in 0..rows {
            let (line, tail) = data.split_at(1 + previous.len());
            data = tail;
            let mut current = line[1..].to_vec();
            unfilter(line[0], &mut current, &previous, step)?;
            for column in 0..columns {
                pixels[(y + row * dy) * header.width + x + column * dx] =
                    pixel(header, channels, &current, column, palette, transparency)?;
            }
            previous = current;
        }
    }
    Ok(pixels)
}

/// Undo the prediction a row was stored with.
fn unfilter(filter: u8, row: &mut [u8], above: &[u8], step: usize) -> Result<(), String> {
    for index in 0..row.len() {
        let left = if index < step { 0 } else { row[index - step] };
        let up = above[index];
        let corner = if index < step { 0 } else { above[index - step] };
        let predicted = match filter {
            0 => return Ok(()),
            1 => left,
            2 => up,
            3 => left.midpoint(up),
            4 => paeth(left, up, corner),
            _ => return Err(format!("row filter {filter} is not known")),
        };
        row[index] = row[index].wrapping_add(predicted);
    }
    Ok(())
}

/// The neighbour closest to `left + up - corner`.
fn paeth(left: u8, up: u8, corner: u8) -> u8 {
    let estimate = i16::from(left) + i16::from(up) - i16::from(corner);
    let distance = |value: u8| (estimate - i16::from(value)).abs();
    if distance(left) <= distance(up) && distance(left) <= distance(corner) {
        left
    } else if distance(up) <= distance(corner) {
        up
    } else {
        corner
    }
}

fn pixel(
    header: &Header,
    channels: usize,
    row: &[u8],
    column: usize,
    palette: &[u8],
    transparency: &[u8],
) -> Result<[u8; 4], String> {
    let sample = |channel: usize| -> u16 {
        let index = column * channels + channel;
        match header.depth {
            16 => u16::from_be_bytes([row[index * 2], row[index * 2 + 1]]),
            8 => u16::from(row[index]),
            depth => {
                let shift = 8 - depth - (index * depth) % 8;
                u16::from(row[index * depth / 8] >> shift) & ((1 << depth) - 1)
            }
        }
    };
    // To eight bits: the high byte of sixteen, a full scale for fewer.
    let level = |value: u16| match header.depth {
        16 => (value >> 8) as u8,
        8 => value as u8,
        depth => (value * 255 / ((1 << depth) - 1)) as u8,
    };
    // `tRNS` names the one colour that is transparent.
    let alpha = |samples: &[u16]| {
        let (key, _) = transparency.as_chunks();
        let key = key.iter().map(|bytes| u16::from_be_bytes(*bytes));
        if !transparency.is_empty() && key.eq(samples.iter().copied()) {
            0
        } else {
            255
        }
    };
    Ok(match header.color {
        0 => {
            let gray = sample(0);
            let shown = level(gray);
            [shown, shown, shown, alpha(&[gray])]
        }
        2 => {
            let rgb = [sample(0), sample(1), sample(2)];
            [level(rgb[0]), level(rgb[1]), level(rgb[2]), alpha(&rgb)]
        }
        3 => {
            let index = sample(0) as usize;
            let color = palette
                .get(index * 3..index * 3 + 3)
                .ok_or("a pixel is not in the palette")?;
            let alpha = transparency.get(index).copied().unwrap_or(255);
            [color[0], color[1], color[2], alpha]
        }
        4 => {
            let gray = level(sample(0));
            [gray, gray, gray, level(sample(1))]
        }
        _ => [
            level(sample(0)),
            level(sample(1)),
            level(sample(2)),
            level(sample(3)),
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PNG file, its pixel data in a stored (uncompressed) deflate block.
    fn file(header: [u8; 13], chunks: &[(&[u8], &[u8])], rows: &[u8]) -> Vec<u8> {
        let mut zlib = vec![0x78, 0x01, 0x01];
        zlib.extend_from_slice(&(rows.len() as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(rows.len() as u16)).to_le_bytes());
        zlib.extend_from_slice(rows);
        let mut out = SIGNATURE.to_vec();
        let mut all: Vec<(&[u8], &[u8])> = vec![(b"IHDR", &header)];
        all.extend_from_slice(chunks);
        all.push((b"IDAT", &zlib));
        all.push((b"IEND", &[]));
        for (kind, body) in all {
            out.extend_from_slice(&(body.len() as u32).to_be_bytes());
            out.extend_from_slice(kind);
            out.extend_from_slice(body);
            out.extend_from_slice(&[0; 4]);
        }
        out
    }

    fn header(width: u8, height: u8, depth: u8, color: u8, interlace: u8) -> [u8; 13] {
        [
            0, 0, 0, width, 0, 0, 0, height, depth, color, 0, 0, interlace,
        ]
    }

    #[test]
    fn a_fixture_decodes() {
        let path = crate::test_fixtures::fixture(
            "AssetsSample/Sources/Assets.xcassets/Sample.imageset/sample.png",
        );
        let image = decode(&std::fs::read(path).unwrap()).expect("decodes");
        assert_eq!((image.width, image.height), (4, 4));
        assert_eq!(image.pixels, vec![[0, 0, 255, 255]; 16]);
        assert!(image.srgb && !image.gray);
    }

    #[test]
    fn every_row_filter_is_undone() {
        // Grey levels, three to a row; each row uses the next filter.
        let rows = [
            0, 10, 20, 30, 1, 10, 10, 10, 2, 1, 1, 1, 3, 1, 1, 1, 4, 1, 1, 1,
        ];
        let image = decode(&file(header(3, 5, 8, 0, 0), &[], &rows)).expect("decodes");
        let levels: Vec<u8> = image.pixels.iter().map(|pixel| pixel[0]).collect();
        assert_eq!(
            levels,
            [10, 20, 30, 10, 20, 30, 11, 21, 31, 6, 14, 23, 7, 15, 24]
        );
        assert!(image.gray);
    }

    #[test]
    fn a_palette_carries_its_own_transparency() {
        let image = decode(&file(
            header(4, 1, 2, 3, 0),
            &[
                (b"PLTE", &[255, 0, 0, 0, 255, 0, 0, 0, 255]),
                (b"tRNS", &[9]),
            ],
            // The indices 0, 1, 2, 1 in two bits each.
            &[0, 0b0001_1001],
        ))
        .expect("decodes");
        assert_eq!(
            image.pixels,
            [
                [255, 0, 0, 9],
                [0, 255, 0, 255],
                [0, 0, 255, 255],
                [0, 255, 0, 255]
            ]
        );
    }

    #[test]
    fn sixteen_bit_samples_keep_their_high_byte() {
        let rows = [0, 1, 2, 3, 4, 5, 6, 7, 8];
        let image = decode(&file(header(1, 1, 16, 6, 0), &[], &rows)).expect("decodes");
        assert_eq!(image.pixels, [[1, 3, 5, 7]]);
    }

    #[test]
    fn an_interlaced_image_is_put_back_together() {
        // 3x3 grey levels 0..9, in the order the seven passes store them.
        let rows = [
            0, 0, // pass 1: (0, 0)
            0, 2, // pass 4: (2, 0)
            0, 6, 8, // pass 5: row 2
            0, 1, 0, 7, // pass 6: column 1 of rows 0 and 2
            0, 3, 4, 5, // pass 7: row 1
        ];
        let image = decode(&file(header(3, 3, 8, 0, 1), &[], &rows)).expect("decodes");
        let levels: Vec<u8> = image.pixels.iter().map(|pixel| pixel[0]).collect();
        assert_eq!(levels, [0, 1, 2, 3, 4, 5, 6, 7, 8]);
    }

    const P3_CHROMATICITIES: [u32; 8] = [31270, 32900, 68000, 32000, 26500, 69000, 15000, 6000];

    /// The body of an `iCCP` chunk, stored rather than compressed.
    fn profile(profile: &[u8]) -> Vec<u8> {
        let mut body = b"ICC Profile\0\0\x78\x01\x01".to_vec();
        body.extend_from_slice(&(profile.len() as u16).to_le_bytes());
        body.extend_from_slice(&(!(profile.len() as u16)).to_le_bytes());
        body.extend_from_slice(profile);
        body
    }

    #[test]
    fn colours_become_those_of_actool_in_srgb() {
        let p3 = profile(&ColorProfile::new_display_p3().encode().unwrap());
        let adobe = profile(&ColorProfile::new_adobe_rgb().encode().unwrap());
        let gray = profile(&ColorProfile::new_gray_with_gamma(1.0).encode().unwrap());
        let linear = 100_000u32.to_be_bytes().to_vec();
        let bright = [
            [255, 0, 0, 255],
            [0, 255, 0, 255],
            [0, 0, 255, 255],
            [128, 128, 128, 255],
        ];
        // Each with its chunk, a color, what `actool` makes of it, and whether that color is
        // also there for a wide screen.
        let mut cases = vec![
            (
                b"iCCP",
                &p3,
                [192, 128, 64, 255],
                [203, 124, 48, 255],
                false,
            ),
            (b"iCCP", &p3, [128, 96, 80, 255], [134, 94, 77, 255], false),
            (b"iCCP", &p3, [255, 0, 0, 0], [255, 0, 0, 0], false),
            (
                b"iCCP",
                &adobe,
                [192, 128, 64, 255],
                [212, 129, 57, 255],
                false,
            ),
            (b"iCCP", &adobe, [0, 255, 0, 255], [0, 255, 0, 255], true),
            (
                b"gAMA",
                &linear,
                [128, 96, 80, 255],
                [188, 165, 152, 255],
                false,
            ),
        ];
        // A pure color is outside sRGB, and becomes the nearest one. A grey never is.
        for color in bright {
            cases.push((b"iCCP", &p3, color, color, color != bright[3]));
        }
        for (kind, body, color, expected, wide) in cases {
            let rows = [&[0], &color[..]].concat();
            let png = file(header(1, 1, 8, 6, 0), &[(kind, body)], &rows);
            let (image, warning) = decode_as_srgb(&png).expect("decodes");
            let is_wide = warning.is_some();
            let differs = image.pixels[0]
                .iter()
                .zip(expected)
                .any(|(one, other)| one.abs_diff(other) > 1);
            assert!(!differs, "{color:?}: {:?}, not {expected:?}", image.pixels);
            assert_eq!((image.srgb, is_wide), (true, wide), "{color:?}");
        }
        // The profile of a grey picture is for grey levels.
        let png = file(header(1, 1, 8, 0, 0), &[(b"iCCP", &gray)], &[0, 128]);
        let (image, warning) = decode_as_srgb(&png).expect("decodes");
        assert_eq!((image.pixels, warning), (vec![[188, 188, 188, 255]], None));
        // With a palette, `actool` has a picture for a wide screen only when it has transparency.
        let chunks: [(&[u8], &[u8]); 3] =
            [(b"iCCP", &p3), (b"PLTE", &[255, 0, 0]), (b"tRNS", &[255])];
        for (count, is_wide) in [(2, false), (3, true)] {
            let png = file(header(1, 1, 8, 3, 0), &chunks[..count], &[0, 0]);
            let (image, warning) = decode_as_srgb(&png).expect("decodes");
            let result = (image.pixels, warning.is_some());
            assert_eq!(result, (vec![[255, 0, 0, 255]], is_wide));
        }
    }

    #[test]
    fn a_profile_that_does_not_fit_changes_no_colour() {
        let p3 = profile(&ColorProfile::new_display_p3().encode().unwrap());
        let gray = profile(&ColorProfile::new_gray_with_gamma(1.0).encode().unwrap());
        let color: &[u8] = &[0, 192, 128, 64];
        for (kind, chunk, rows, has_warning) in [
            (2, &gray, color, false),
            (0, &p3, &[0, 100], false),
            (2, &b"x".to_vec(), color, true),
            (2, &profile(b"cut short"), color, true),
        ] {
            let header = header(1, 1, 8, kind, 0);
            let png = file(header, &[(b"iCCP", chunk)], rows);
            let (image, warning) = decode_as_srgb(&png).expect("decodes");
            assert_eq!(image, decode(&file(header, &[], rows)).unwrap());
            assert_eq!(warning.is_some(), has_warning, "{warning:?}");
        }
        let chunks: [(&[u8], &[u8]); 2] = [(b"gAMA", &45455u32.to_be_bytes()), (b"cHRM", &[0; 32])];
        let png = file(header(1, 1, 8, 2, 0), &chunks, color);
        let (image, warning) = decode_as_srgb(&png).expect("decodes");
        assert_eq!(image.pixels, [[192, 128, 64, 255]]);
        assert!(warning.is_some());
    }

    #[test]
    fn a_profile_that_is_a_little_wider_than_srgb_has_no_wide_colours() {
        let gamma = 45455u32.to_be_bytes();
        let warning = |chromaticities: [u32; 8]| {
            let chromaticities = chromaticities.map(u32::to_be_bytes).concat();
            let chunks: [(&[u8], &[u8]); 2] = [(b"gAMA", &gamma), (b"cHRM", &chromaticities)];
            let png = file(header(1, 1, 8, 2, 0), &chunks, &[0, 255, 0, 0]);
            decode_as_srgb(&png).expect("decodes").1
        };
        let mut wider = SRGB_CHROMATICITIES;
        wider[2] = 65500;
        assert_eq!(warning(wider), None);
        assert_eq!(warning(P3_CHROMATICITIES).as_deref(), Some(WIDE_COLOURS));
    }

    #[test]
    fn colours_that_are_not_srgb_are_reported() {
        let srgb = |chunks: &[(&[u8], &[u8])]| {
            decode(&file(header(1, 1, 8, 0, 0), chunks, &[0, 0]))
                .expect("decodes")
                .srgb
        };
        let linear = 100_000u32.to_be_bytes();
        assert!(srgb(&[]));
        assert!(srgb(&[(b"gAMA", &45455u32.to_be_bytes())]));
        assert!(!srgb(&[(b"gAMA", &linear)]));
        // The chromaticities count only with a gamma.
        let wide = P3_CHROMATICITIES.map(u32::to_be_bytes).concat();
        assert!(srgb(&[(b"cHRM", &wide)]));
        assert!(!srgb(&[
            (b"gAMA", &45455u32.to_be_bytes()),
            (b"cHRM", &wide)
        ]));
        assert!(srgb(&[(b"gAMA", &linear), (b"sRGB", &[0])]));
        let p3 = profile(b"desc Display P3");
        assert!(srgb(&[(b"sRGB", &[0]), (b"iCCP", &p3)]));
        assert!(!srgb(&[(b"iCCP", &p3), (b"sRGB", &[0])]));
        // A profile wins over a gamma.
        assert!(srgb(&[(b"iCCP", &profile(b"desc sRGB IEC61966-2.1"))]));
        assert!(!srgb(&[(b"iCCP", &p3), (b"gAMA", &45455u32.to_be_bytes())]));
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let whole = file(header(2, 2, 8, 0, 0), &[], &[0, 1, 2, 0, 3, 4]);
        decode(&whole).expect("the whole file decodes");
        // The checksum that ends the file is not needed.
        for cut in 0..whole.len() - 4 {
            assert!(decode(&whole[..cut]).is_err(), "accepted {cut} bytes");
        }
        // Too few rows, a size nothing can hold, and a depth that is not PNG.
        decode(&file(header(2, 2, 8, 0, 0), &[], &[0, 1, 2])).unwrap_err();
        decode(&file(header(0, 2, 8, 0, 0), &[], &[])).unwrap_err();
        decode(&file(header(1, 1, 4, 6, 0), &[], &[0, 0, 0])).unwrap_err();
        // A palette index with no colour.
        decode(&file(header(1, 1, 8, 3, 0), &[], &[0, 5])).unwrap_err();
    }
}
