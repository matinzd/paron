//! Drawing an Icon Composer file, `.icon`, as one flat picture.
//!
//! The file is a folder with an `icon.json` and the images of its layers. `actool` gives
//! iOS 26 the layers, and older systems a picture of them. This draws such a picture, without
//! the glass: the background, and on it the layers with their fills and blending.

use std::fs;
use std::ops::Range;
use std::path::Path;

use vector::Layer;

use crate::assets::catalog::{list, text};
use crate::formats::json::{self, Json};
use crate::formats::{jpeg, png};

/// The points and the pixels of a side.
pub const SIDE: u16 = 1024;

#[derive(Debug)]
pub struct Picture {
    /// BGRA, opaque.
    pub pixels: Vec<[u8; 4]>,
    /// What is not in it, each one a sentence.
    pub warnings: Vec<String>,
}

/// Red, green, blue and alpha, from 0 to 1, or outside of that for a colour that sRGB does
/// not have. The alpha is not in the colours.
type Color = [f32; 4];

/// The same, with the alpha multiplied into the colours.
type Premultiplied = [f32; 4];

const WHITE: Color = [1.0; 4];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Fill {
    /// Of a layer: the colours of its image.
    Own,
    Solid(Color),
    /// From the top to the bottom, or from one place to another.
    Linear([Color; 2], Option<[[f32; 2]; 2]>),
    /// The two colours, and whether the second one is the one in the file.
    Automatic([Color; 2], bool),
}

/// Draw the icon at `path`.
pub fn draw(path: &Path) -> Result<Picture, String> {
    let file = path.join("icon.json");
    let named = |error: String| format!("{}: {error}", file.display());
    let icon = fs::read_to_string(&file).map_err(|error| named(error.to_string()))?;
    let icon = json::parse(&icon).map_err(named)?;
    if icon.get("groups").is_none() {
        return Err(named("it has no groups".to_string()));
    }

    let mut warnings = Vec::new();
    let background = match fill(&icon) {
        Ok(None) => Fill::Solid(WHITE),
        Ok(Some(Fill::Own)) => Fill::Linear([WHITE, [0.92, 0.92, 0.92, 1.0]], None),
        Ok(Some(fill)) => fill,
        Err(error) => {
            warnings.push(format!("{error}: the background is white"));
            Fill::Solid(WHITE)
        }
    };
    let side = usize::from(SIDE);
    let mut canvas: Vec<Premultiplied> = (0..side * side)
        .map(|index| {
            let [red, green, blue, _] = background_color(background, index / side);
            [red, green, blue, 1.0]
        })
        .collect();

    // The first one is at the top.
    let groups: Vec<&Json> = list(&icon, "groups").collect();
    for group in groups.into_iter().rev() {
        if is_hidden(group) {
            continue;
        }
        let mut drawn = vec![[0.0; 4]; canvas.len()];
        let layers: Vec<&Json> = list(group, "layers").collect();
        for layer in layers.into_iter().rev().filter(|layer| !is_hidden(layer)) {
            let name = value(layer, "image-name").and_then(Json::as_str);
            let name = name.or_else(|| text(layer, "name")).unwrap_or("a layer");
            match draw_layer(path, group, layer, &mut warnings) {
                Ok(pixels) => blend(&mut drawn, &pixels, layer, &mut warnings),
                Err(error) => warnings.push(format!("{name}: {error}: the icon is without it")),
            }
        }
        blend(&mut canvas, &drawn, group, &mut warnings);
    }
    let pixels = canvas
        .into_iter()
        .map(|[red, green, blue, _]| {
            let [blue, green, red] =
                [blue, green, red].map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8);
            [blue, green, red, 255]
        })
        .collect();
    Ok(Picture { pixels, warnings })
}

fn draw_layer(
    icon: &Path,
    group: &Json,
    json: &Json,
    warnings: &mut Vec<String>,
) -> Result<Vec<Premultiplied>, String> {
    let name = value(json, "image-name").and_then(Json::as_str);
    let name = name.ok_or("it has no image")?;
    let bytes = fs::read(icon.join("Assets").join(name)).map_err(|error| error.to_string())?;
    let fill = fill(json).unwrap_or_else(|error| {
        warnings.push(format!("{name}: {error}: it keeps its colours"));
        None
    });
    let fill = fill.unwrap_or(Fill::Own);
    let layer = if bytes.starts_with(png::SIGNATURE) {
        let image = png::decode(&bytes)?;
        if !image.srgb {
            warnings.push(format!("the colours of {name} are read as sRGB"));
        }
        Layer::image(bytes, image.width, image.height)?
    } else if bytes.starts_with(jpeg::SIGNATURE) {
        let image = jpeg::inspect(&bytes)?;
        Layer::image(bytes, image.width, image.height)?
    } else {
        let read = if fill == Fill::Own {
            Layer::svg
        } else {
            Layer::svg_shapes
        };
        read(&bytes).map_err(|error| format!("it is no SVG, PNG or JPEG image: {error}"))?
    };
    warnings.extend(layer.warnings().iter().map(|it| format!("{name}: {it}")));

    let (inner, [x, y]) = position(json);
    let (outer, [group_x, group_y]) = position(group);
    let middle = f64::from(SIDE) / 2.0;
    let center = [middle + x * outer + group_x, middle + y * outer + group_y];
    let (bitmap, [columns, rows]) = layer.draw(SIDE, inner * outer, center)?;
    let side = usize::from(SIDE);
    let pixels = bitmap.pixels.into_iter().enumerate();
    let pixels = pixels.map(|(index, pixel)| {
        let [blue, green, red, alpha] = pixel.map(|part| f32::from(part) / 255.0);
        if alpha == 0.0 {
            return [0.0; 4];
        }
        let part = |at: usize, area: &Range<f64>| {
            ((f64::from(at as u32) + 0.5 - area.start) / (area.end - area.start)) as f32
        };
        let at = [part(index % side, &columns), part(index / side, &rows)];
        match layer_color(fill, at) {
            None => [red, green, blue, alpha],
            Some([red, green, blue, opacity]) => {
                let alpha = alpha * opacity;
                [red * alpha, green * alpha, blue * alpha, alpha]
            }
        }
    });
    Ok(pixels.collect())
}

/// The scale, and how far the middle is from the middle of what it is in.
fn position(json: &Json) -> (f64, [f64; 2]) {
    let number = |json: &Json| json.as_str()?.parse::<f64>().ok();
    let position = value(json, "position");
    let scale = position.and_then(|it| number(it.get("scale")?));
    let mut moved = position
        .into_iter()
        .flat_map(|it| list(it, "translation-in-points"))
        .map(|it| number(it).unwrap_or(0.0));
    let mut next = || moved.next().unwrap_or(0.0);
    (scale.unwrap_or(1.0), [next(), next()])
}

fn is_hidden(json: &Json) -> bool {
    value(json, "hidden") == Some(&Json::Bool(true))
}

/// The value of a property for an iPhone and an iPad in light mode. One without
/// variants comes before the variants, as in `actool`. A `null` counts too, and
/// takes the value of the others away.
fn value<'a>(json: &'a Json, key: &str) -> Option<&'a Json> {
    if let Some(value) = json.get(key) {
        return Some(value);
    }
    let mut best = None;
    for variant in list(json, &format!("{key}-specializations")) {
        let device = match text(variant, "idiom") {
            None => 0,
            Some("square") => 2,
            Some("iOS") => 4,
            Some(_) => continue,
        };
        let appearance = match text(variant, "appearance") {
            None => 0,
            Some("light") => 1,
            Some(_) => continue,
        };
        let Some(value) = variant.get("value") else {
            continue;
        };
        let rank = device + appearance;
        if best.is_none_or(|(other, _)| rank > other) {
            best = Some((rank, value));
        }
    }
    best.map(|(_, value)| value)
}

fn fill(json: &Json) -> Result<Option<Fill>, String> {
    let Some(fill) = value(json, "fill") else {
        return Ok(None);
    };
    let read = |json: &Json| color(json.as_str().unwrap_or_default());
    if let Some(solid) = fill.get("solid") {
        return Ok(Some(Fill::Solid(read(solid)?)));
    }
    if let Some(base) = fill.get("automatic-gradient") {
        let (colors, is_last) = automatic(read(base)?);
        return Ok(Some(Fill::Automatic(colors, is_last)));
    }
    let mut colors = list(fill, "linear-gradient");
    if let (Some(first), Some(last)) = (colors.next(), colors.next()) {
        let place = |name| {
            let place = fill.get("orientation")?.get(name)?;
            let part = |axis| text(place, axis)?.parse::<f32>().ok();
            Some([part("x")?, part("y")?])
        };
        let line = place("start").zip(place("stop")).map(<[_; 2]>::from);
        return Ok(Some(Fill::Linear([read(first)?, read(last)?], line)));
    }
    if *fill == Json::Null {
        return Ok(Some(Fill::Own));
    }
    match fill.as_str() {
        Some("automatic" | "none" | "system-light") => Ok(Some(Fill::Own)),
        Some("system-dark") => {
            let gray = |white| [white, white, white, 1.0];
            Ok(Some(Fill::Linear([gray(0.192), gray(0.078)], None)))
        }
        _ => Err("its fill is not supported".to_string()),
    }
}

/// Read a colour such as `display-p3:0.2,0.4,1,1`, as sRGB.
fn color(text: &str) -> Result<Color, String> {
    let unknown = || format!("the colour `{text}` is not supported");
    let (space, parts) = text.split_once(':').ok_or_else(unknown)?;
    let parts = parts.split(',').map(|part| part.trim().parse().ok());
    let parts: Vec<f32> = parts.collect::<Option<_>>().ok_or_else(unknown)?;
    Ok(match (space, parts.as_slice()) {
        ("srgb" | "extended-srgb", &[red, green, blue, alpha]) => [red, green, blue, alpha],
        ("display-p3", &[red, green, blue, alpha]) => from_p3([red, green, blue], alpha),
        ("gray" | "extended-gray", &[white, alpha]) => [white, white, white, alpha],
        _ => return Err(unknown()),
    })
}

/// The light of a part of an sRGB colour.
fn linear(part: f32) -> f32 {
    if part.abs() <= 0.04045 {
        part / 12.92
    } else {
        ((part.abs() + 0.055) / 1.055).powf(2.4).copysign(part)
    }
}

fn encoded(light: f32) -> f32 {
    if light.abs() <= 0.003_130_8 {
        light * 12.92
    } else {
        (1.055 * light.abs().powf(1.0 / 2.4) - 0.055).copysign(light)
    }
}

fn mix(from: Color, to: Color, part: f32) -> Color {
    std::array::from_fn(|index| from[index] + (to[index] - from[index]) * part)
}

fn from_p3(color: [f32; 3], alpha: f32) -> Color {
    let [red, green, blue] = color.map(linear);
    let mix = |[r, g, b]: [f32; 3]| encoded(r * red + g * green + b * blue);
    [
        mix([1.2249, -0.2249, 0.0]),
        mix([-0.0421, 1.0421, 0.0]),
        mix([-0.0196, -0.0786, 1.0982]),
        alpha,
    ]
}

fn to_p3([red, green, blue, _]: Color) -> [f32; 3] {
    let [red, green, blue] = [red, green, blue].map(linear);
    let mix = |[r, g, b]: [f32; 3]| encoded(r * red + g * green + b * blue);
    [
        mix([0.8225, 0.1774, 0.0]),
        mix([0.0332, 0.9669, 0.0]),
        mix([0.0171, 0.0724, 0.9108]),
    ]
}

/// The two colours of an automatic gradient, and whether the second one is the given one.
/// A light colour gets darker, and another one starts lighter. The numbers were found with the
/// pictures of 50 colours, and the result is at most 2 of 255 off.
fn automatic(base: Color) -> ([Color; 2], bool) {
    let brightness = |[red, green, blue]: [f32; 3]| 0.229 * red + 0.6917 * green + 0.0793 * blue;
    let color = to_p3(base);
    let white = match brightness(color) {
        light if light <= 0.255 => 0.2,
        light if light <= 0.505 => 0.25,
        light if light <= 0.755 => 0.3,
        _ => 0.0,
    };
    let is_light = white == 0.0;
    let other = color.map(|part| {
        if is_light {
            part * 0.9
        } else {
            part + (1.0 - part) * white
        }
    });
    // With stronger colours.
    let gray = brightness(other);
    let other = from_p3(other.map(|part| gray + (part - gray) * 1.2), base[3]);
    if is_light {
        ([base, other], false)
    } else {
        ([other, base], true)
    }
}

fn background_color(fill: Fill, row: usize) -> Color {
    let at = (f32::from(row as u16) + 0.5) / f32::from(SIDE);
    let (colors, start, end) = match fill {
        Fill::Own => return WHITE,
        Fill::Solid(color) => return color,
        // Icon Composer does not look at the direction of a background.
        Fill::Linear(colors, _) => (colors, 0.1, 0.9),
        Fill::Automatic(colors, true) => (colors, 0.1, 0.65),
        Fill::Automatic(colors, false) => (colors, 0.35, 0.9),
    };
    mix(
        colors[0],
        colors[1],
        ((at - start) / (end - start)).clamp(0.0, 1.0),
    )
}

/// The colour at a place of a layer, whose area is from 0 to 1.
fn layer_color(fill: Fill, [x, y]: [f32; 2]) -> Option<Color> {
    let (colors, [start, stop]) = match fill {
        Fill::Own => return None,
        Fill::Solid(color) => return Some(color),
        Fill::Linear(colors, line) => (colors, line.unwrap_or([[0.5, 0.0], [0.5, 1.0]])),
        Fill::Automatic(colors, true) => (colors, [[0.5, 0.0], [0.5, 0.7]]),
        Fill::Automatic(colors, false) => (colors, [[0.5, 0.3], [0.5, 1.0]]),
    };
    let (dx, dy) = (stop[0] - start[0], stop[1] - start[1]);
    let length = (dx * dx + dy * dy).max(f32::EPSILON);
    let part = (((x - start[0]) * dx + (y - start[1]) * dy) / length).clamp(0.0, 1.0);
    // Slower at both ends.
    Some(mix(colors[0], colors[1], part * part * (3.0 - 2.0 * part)))
}

/// Draw `source` over `canvas`, with the opacity and the blend mode in `json`.
fn blend(
    canvas: &mut [Premultiplied],
    source: &[Premultiplied],
    json: &Json,
    warnings: &mut Vec<String>,
) {
    let opacity = value(json, "opacity").and_then(Json::as_str);
    let opacity = opacity.and_then(|it| it.parse::<f32>().ok());
    let opacity = opacity.unwrap_or(1.0).clamp(0.0, 1.0);
    let mode = value(json, "blend-mode").and_then(Json::as_str);
    let mode = mode.unwrap_or("normal");
    let mode = Blend::read(mode).unwrap_or_else(|| {
        warnings.push(format!(
            "the blend mode `{mode}` is not supported: `normal` is used"
        ));
        Blend::Parts(|_, over| over)
    });
    for (under, over) in canvas.iter_mut().zip(source) {
        let over = over.map(|part| part * opacity);
        if over[3] > 0.0 {
            *under = mode.apply(*under, over);
        }
    }
}

enum Blend {
    /// How a part of a colour looks with another one over it.
    Parts(fn(f32, f32) -> f32),
    PlusLighter,
    PlusDarker,
}

impl Blend {
    fn apply(&self, under: Premultiplied, over: Premultiplied) -> Premultiplied {
        let (under_alpha, over_alpha) = (under[3], over[3]);
        let alpha = match self {
            Blend::Parts(_) => under_alpha + over_alpha - under_alpha * over_alpha,
            _ => (under_alpha + over_alpha).min(1.0),
        };
        std::array::from_fn(|index| {
            if index == 3 {
                return alpha;
            }
            let (under, over) = (under[index], over[index]);
            match self {
                Blend::Parts(_) if under_alpha == 0.0 => over,
                Blend::Parts(function) => {
                    let both = function(under / under_alpha, over / over_alpha);
                    over * (1.0 - under_alpha)
                        + under * (1.0 - over_alpha)
                        + both * under_alpha * over_alpha
                }
                Blend::PlusLighter => (under + over).min(1.0),
                Blend::PlusDarker => (alpha - (under_alpha - under) - (over_alpha - over)).max(0.0),
            }
        })
    }

    fn read(mode: &str) -> Option<Blend> {
        fn screen(under: f32, over: f32) -> f32 {
            under + over - under * over
        }
        fn hard_light(under: f32, over: f32) -> f32 {
            if over <= 0.5 {
                under * 2.0 * over
            } else {
                screen(under, 2.0 * over - 1.0)
            }
        }
        Some(Blend::Parts(match mode {
            "normal" => |_, over| over,
            "multiply" => |under, over| under * over,
            "screen" => screen,
            "overlay" => |under, over| hard_light(over, under),
            "darken" => f32::min,
            "lighten" => f32::max,
            // Not the formula of the web, but the one that the pictures of `actool` have.
            "soft-light" => |under, over| (1.0 - 2.0 * over) * under * under + 2.0 * over * under,
            "hard-light" => hard_light,
            "plus-lighter" => return Some(Blend::PlusLighter),
            "plus-darker" => return Some(Blend::PlusDarker),
            _ => return None,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_fixtures::fixture;

    /// Icons that differ in one thing have this around it, and a red square of 400 points.
    fn draw_with(name: &str, icon: &str) -> Picture {
        let path = std::env::temp_dir().join(format!("paron_icon_{name}.icon"));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(path.join("Assets")).unwrap();
        fs::write(path.join("icon.json"), icon).unwrap();
        let square = r##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="400">
            <path d="M0 0h400v400H0z" fill="#f00"/></svg>"##;
        fs::write(path.join("Assets/a.svg"), square).unwrap();
        let outline = r##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="400">
            <circle cx="200" cy="200" r="150" fill="none" stroke="#f00" opacity="0.5"/></svg>"##;
        fs::write(path.join("Assets/outline.svg"), outline).unwrap();
        draw(&path).unwrap()
    }

    /// Red, green and blue at a place.
    fn at(picture: &Picture, x: usize, y: usize) -> [u8; 3] {
        let [blue, green, red, _] = picture.pixels[y * usize::from(SIDE) + x];
        [red, green, blue]
    }

    #[test]
    fn an_icon_looks_like_the_one_of_actool() {
        /// The picture of `actool` has light at its edge. A pixel of it is the average of 8 × 8.
        const EDGE: usize = 18;
        let ours = draw(&fixture("IconComposer/AppIcon.icon")).unwrap();
        assert_eq!(ours.warnings, [""; 0]);
        let theirs = png::decode(&fs::read(fixture("IconComposer/actool.png")).unwrap()).unwrap();
        let mut sum = 0;
        for y in EDGE..128 - EDGE {
            for x in EDGE..128 - EDGE {
                let theirs = theirs.pixels[y * 128 + x];
                for (part, theirs) in theirs.into_iter().take(3).enumerate() {
                    let block = (0..64).map(|it| at(&ours, x * 8 + it % 8, y * 8 + it / 8)[part]);
                    let ours = block.map(u32::from).sum::<u32>().div_ceil(64);
                    let difference = ours.abs_diff(theirs.into());
                    assert!(difference <= 9, "{difference} at {x}, {y}");
                    sum += difference;
                }
            }
        }
        let count = (128 - 2 * EDGE).pow(2) * 3;
        assert!(sum as usize <= count, "{sum} in {count}");
    }

    #[test]
    fn a_variant_for_another_device_or_dark_mode_is_not_used() {
        let picture = draw_with(
            "variants",
            r#"{"fill-specializations":[
                {"value":{"solid":"gray:0.2,1"}},
                {"idiom":"iOS","value":{"solid":"gray:0.4,1"}},
                {"idiom":"square","appearance":"light","value":{"solid":"gray:0.6,1"}},
                {"idiom":"macOS","value":{"solid":"gray:0.8,1"}},
                {"appearance":"dark","value":{"solid":"gray:0,1"}}],
              "groups":[]}"#,
        );
        assert_eq!(at(&picture, 0, 0), [102; 3]);
        // Without a background, it is white.
        let picture = draw_with(
            "dark",
            r#"{"groups":[],"fill-specializations":[
                {"appearance":"dark","value":{"solid":"gray:0,1"}}]}"#,
        );
        assert_eq!(at(&picture, 0, 0), [255; 3]);
    }

    #[test]
    fn a_variant_can_take_a_fill_away() {
        let draw = |name, variant: &str| {
            let fill = format!(
                r#""fill-specializations":[{{"value":{{"solid":"gray:0.2,1"}}}},{variant}]"#
            );
            let layer = format!(r#"{{"image-name":"a.svg",{fill}}}"#);
            draw_with(
                name,
                &format!(r#"{{{fill},"groups":[{{"layers":[{layer}]}}]}}"#),
            )
        };
        // The background is then the one of `automatic`, and the layer has its colours.
        let picture = draw("null", r#"{"idiom":"square","value":null}"#);
        assert_eq!(picture.warnings, [""; 0]);
        assert_eq!(at(&picture, 0, 0), [255; 3]);
        assert_eq!(at(&picture, 0, 1023), [235; 3]);
        assert_eq!(at(&picture, 512, 512), [255, 0, 0]);
        let picture = draw_with(
            "plain_null",
            r#"{"fill":null,"groups":[],"fill-specializations":[
                {"value":{"solid":"gray:0.2,1"}}]}"#,
        );
        assert_eq!(at(&picture, 0, 1023), [235; 3]);
        // One without a value does not count.
        let picture = draw("no_value", r#"{"idiom":"square"}"#);
        assert_eq!(picture.warnings, [""; 0]);
        assert_eq!(at(&picture, 0, 0), [51; 3]);
        assert_eq!(at(&picture, 512, 512), [51; 3]);
    }

    #[test]
    fn a_fill_goes_into_an_outline_too() {
        let layer = |fill| {
            let groups = format!(r#"[{{"layers":[{{"image-name":"outline.svg"{fill}}}]}}]"#);
            draw_with("outline", &format!(r#"{{"groups":{groups}}}"#))
        };
        assert_eq!(at(&layer(""), 512, 512), [255; 3]);
        let filled = layer(r#","fill":{"solid":"srgb:0,0,1,0.5"}"#);
        assert_eq!(at(&filled, 512, 512), [128, 128, 255]);
        assert_eq!(at(&filled, 512, 320), [255; 3]);
    }

    #[test]
    fn a_layer_of_any_size_and_place_does_not_stop_the_build() {
        for position in [
            r#"{"scale":0}"#,
            r#"{"scale":-1}"#,
            r#"{"scale":1e-30}"#,
            r#"{"scale":1e30}"#,
            r#"{"scale":1e300,"translation-in-points":[1e300,-1e300]}"#,
            r#"{"scale":1,"translation-in-points":[1e30,0]}"#,
            r#"{"scale":1e999}"#,
            r#"{"scale":"NaN","translation-in-points":["NaN","inf"]}"#,
        ] {
            for file in ["a.svg", "outline.svg"] {
                let layer = format!(
                    r#"{{"image-name":"{file}","position":{position},
                         "fill":{{"automatic-gradient":"srgb:1e30,0,0,1"}}}}"#
                );
                draw_with(
                    "places",
                    &format!(r#"{{"groups":[{{"layers":[{layer}]}}]}}"#),
                );
            }
        }
    }

    #[test]
    fn what_an_icon_cannot_show_is_named() {
        let picture = draw_with(
            "warnings",
            r#"{"fill":{"solid":"lab:1,1,1,1"},"groups":[{"layers":[
                {"image-name":"none.svg"},
                {"name":"Empty"},
                {"image-name":"icon.json"},
                {"image-name":"a.svg","blend-mode":"hue","fill":"striped"}]}]}"#,
        );
        assert_eq!(at(&picture, 512, 512), [255, 0, 0]);
        assert_eq!(at(&picture, 0, 0), [255; 3]);
        let starts = [
            "the colour `lab:1,1,1,1` is not supported: the background is white",
            "a.svg: its fill is not supported: it keeps its colours",
            "the blend mode `hue` is not supported: `normal` is used",
            "icon.json: ",
            "Empty: it has no image: the icon is without it",
            "none.svg: ",
        ];
        assert_eq!(
            picture.warnings.len(),
            starts.len(),
            "{:?}",
            picture.warnings
        );
        for (warning, start) in picture.warnings.iter().zip(starts) {
            assert!(warning.starts_with(start), "{warning}");
        }
        draw(Path::new("no.icon")).unwrap_err();
    }
}
