//! Sprite atlases, `.spriteatlas`: images that share a few large pictures.
//!
//! `docs/CAR.md` has what `actool` stores for one. Where it puts an image in a picture is
//! its own choice, and the one here is another: an app only follows the link from an image to
//! its place.

use std::collections::BTreeMap;

use crate::assets::car_writer::{self, Direction, Part, Variant};
use crate::assets::rendition::{self, Picture, Place};
use vector::Bitmap;

/// The columns and rows without color around each image, so that none shows a part of
/// another one when the system draws it larger.
pub(super) const GAP: u32 = 2;

/// The longest side of a picture, unless one image is longer.
const LONGEST: u32 = 2048;

/// One image of an atlas.
#[derive(Debug)]
pub struct Sprite {
    pub name: String,
    pub variant: Variant,
    pub picture: Picture,
}

/// The renditions of the atlas `name` and those of its images, each with the name of its asset.
/// `identifiers` are the ones of the catalogue, by the name of an asset.
pub fn compile(
    name: &str,
    sprites: &[Sprite],
    identifiers: &BTreeMap<&str, u16>,
) -> Vec<(String, Variant, Vec<u8>)> {
    let mut out = Vec::new();
    // An atlas for each scale, device and look. The directions of the language share one.
    let mut groups: BTreeMap<Variant, Vec<&Sprite>> = BTreeMap::new();
    for sprite in sprites {
        let group = Variant {
            direction: Direction::Any,
            ..sprite.variant
        };
        groups.entry(group).or_default().push(sprite);
    }
    for (variant, mut sprites) in groups {
        // `actool` lists them in this order too.
        sprites.sort_by_key(|sprite| (sprite.variant.direction, identifiers[sprite.name.as_str()]));
        for (page, (bitmap, places)) in (0..).zip(draw(&sprites)) {
            let atlas = Variant {
                part: Part::Atlas,
                page,
                ..variant
            };
            let link = car_writer::reference(identifiers[name], atlas);
            let mut keys = Vec::new();
            for (index, place) in places {
                let sprite = sprites[index];
                keys.push(car_writer::reference(
                    identifiers[sprite.name.as_str()],
                    sprite.variant,
                ));
                let chunk = rendition::sprite(&sprite.picture, place, &link);
                out.push((sprite.name.clone(), sprite.variant, chunk));
            }
            let chunk = rendition::atlas(&bitmap, variant.scale.into(), &keys);
            out.push((name.to_string(), atlas, chunk));
        }
    }
    out
}

/// The pictures with all of these images, and which images are where in each.
fn draw(sprites: &[&Sprite]) -> Vec<(Bitmap, Vec<(usize, Place)>)> {
    let boxes: Vec<[[u32; 2]; 2]> = sprites
        .iter()
        .map(|sprite| visible(&sprite.picture.bitmap))
        .collect();
    let sizes: Vec<[u32; 2]> = boxes.iter().map(|[_, size]| *size).collect();
    let drawn = pack(&sizes, LONGEST).into_iter().map(|page| {
        let [width, height] = page.size;
        let mut bitmap = Bitmap {
            width,
            height,
            pixels: vec![[0; 4]; width as usize * height as usize],
        };
        let mut places = Vec::new();
        for (index, [left, top]) in page.places {
            let [cut, size] = boxes[index];
            let from = &sprites[index].picture.bitmap;
            copy(from, cut, size, &mut bitmap, [left, top]);
            let at = [left, height - top - size[1]];
            places.push((index, Place { cut, size, at }));
        }
        (bitmap, places)
    });
    drawn.collect()
}

/// The first column and row of the smallest area with all that shows, and its size. An image
/// that shows nothing keeps one pixel.
pub(super) fn visible(bitmap: &Bitmap) -> [[u32; 2]; 2] {
    let (mut first, mut last) = ([u32::MAX; 2], [0; 2]);
    for (y, row) in (0..).zip(bitmap.pixels.chunks(bitmap.width as usize)) {
        for (x, pixel) in (0..).zip(row) {
            if pixel[3] > 0 {
                first = [first[0].min(x), first[1].min(y)];
                last = [last[0].max(x), last[1].max(y)];
            }
        }
    }
    if first[0] == u32::MAX {
        return [[0, 0], [1, 1]];
    }
    [first, [last[0] - first[0] + 1, last[1] - first[1] + 1]]
}

/// Copy the area of `size` that begins at the column and the row `first` to `at`.
pub(super) fn copy(from: &Bitmap, first: [u32; 2], size: [u32; 2], to: &mut Bitmap, at: [u32; 2]) {
    let [width, height] = size;
    for row in 0..height {
        let start = |bitmap: &Bitmap, [x, y]: [u32; 2]| {
            (y + row) as usize * bitmap.width as usize + x as usize
        };
        let (source, target) = (start(from, first), start(to, at));
        let length = width as usize;
        to.pixels[target..target + length].copy_from_slice(&from.pixels[source..source + length]);
    }
}

/// One picture of an atlas.
#[derive(Debug, Default)]
pub(super) struct Page {
    pub(super) size: [u32; 2],
    /// The images on it, by their index, with their first column and row.
    pub(super) places: Vec<(usize, [u32; 2])>,
}

/// Put images of these sizes next to each other in rows, the highest ones first, and begin a
/// new page when one has a side of `longest`.
pub(super) fn pack(sizes: &[[u32; 2]], longest: u32) -> Vec<Page> {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|&index| {
        let [width, height] = sizes[index];
        (std::cmp::Reverse([height, width]), index)
    });
    // About a square.
    let area: u64 = sizes
        .iter()
        .map(|[width, height]| u64::from(width + GAP) * u64::from(height + GAP))
        .sum();
    let side = (area.isqrt() as u32 + GAP).min(longest);

    let mut pages = vec![Page::default()];
    // Where the next image goes, and where the next row begins.
    let (mut at, mut below) = ([GAP; 2], GAP);
    for index in order {
        let [width, height] = sizes[index];
        if at[0] > GAP && at[0] + width + GAP > side {
            at = [GAP, below];
        }
        if at[1] > GAP && at[1] + height + GAP > longest {
            pages.push(Page::default());
            (at, below) = ([GAP; 2], GAP);
        }
        let page = pages.last_mut().expect("there is always a page");
        page.places.push((index, at));
        at[0] += width + GAP;
        below = below.max(at[1] + height + GAP);
        page.size = [page.size[0].max(at[0]), page.size[1].max(below)];
    }
    for page in &mut pages {
        page.places.sort_unstable();
    }
    pages
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::rendition::{Intent, Origin};

    /// An image of one colour, with `edge` empty columns and rows around it.
    fn sprite(name: &str, [width, height]: [u32; 2], edge: u32, color: u8) -> Sprite {
        let is_inside = |at: u32, length: u32| (edge..length - edge).contains(&at);
        let pixels = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| {
                if is_inside(x, width) && is_inside(y, height) {
                    [color, 0, 0, 255]
                } else {
                    [0; 4]
                }
            })
            .collect();
        Sprite {
            name: name.to_string(),
            variant: Variant {
                scale: 1,
                ..Variant::default()
            },
            picture: Picture {
                bitmap: Bitmap {
                    width,
                    height,
                    pixels,
                },
                intent: Intent::Automatic,
                origin: Origin::default(),
                scale: 1,
                source: format!("{name}.png"),
            },
        }
    }

    #[test]
    fn a_place_leads_to_the_pixels_of_its_image() {
        let sprites = [
            sprite("Ball", [6, 4], 1, 10),
            sprite("Flag", [3, 9], 0, 20),
            sprite("Star", [5, 5], 0, 30),
        ];
        let drawn = draw(&sprites.each_ref());
        let [(picture, places)] = &*drawn else {
            panic!("one picture is enough");
        };
        assert_eq!(places.len(), 3);
        for (index, place) in places {
            let sprite = &sprites[*index];
            let ([x, y], [width, height]) = (place.at, place.size);
            // The rows count from below, as iOS counts them.
            let top = picture.height - y - height;
            let color = |x: u32, y: u32| picture.pixels[(y * picture.width + x) as usize][0];
            let own = |x: u32, y: u32| {
                let [left, above] = place.cut;
                let from = &sprite.picture.bitmap;
                from.pixels[((y + above) * from.width + x + left) as usize][0]
            };
            assert_ne!(own(0, 0), 0);
            for row in 0..height {
                for column in 0..width {
                    assert_eq!(color(x + column, top + row), own(column, row));
                }
                // Around it nothing shows.
                assert_eq!(
                    [color(x - 1, top + row), color(x + width, top + row)],
                    [0, 0]
                );
            }
            for column in 0..width {
                assert_eq!(
                    [color(x + column, top - 1), color(x + column, top + height)],
                    [0, 0]
                );
            }
        }
    }

    #[test]
    fn only_what_shows_goes_into_the_atlas() {
        assert_eq!(
            visible(&sprite("Ball", [6, 4], 1, 10).picture.bitmap),
            [[1, 1], [4, 2]]
        );
        assert_eq!(
            visible(&sprite("Empty", [6, 4], 2, 10).picture.bitmap),
            [[0, 0], [1, 1]]
        );
    }

    #[test]
    fn images_have_a_gap_between_them_and_begin_new_pages() {
        let sizes: Vec<[u32; 2]> = (0..300)
            .map(|number| [number * 37 % 200 + 1, number * 91 % 300 + 1])
            .chain([[3000, 20], [20, 3000]])
            .collect();
        let pages = pack(&sizes, LONGEST);
        assert!(pages.len() > 2);
        let mut seen = vec![0; sizes.len()];
        for page in &pages {
            let area = |&(index, [x, y]): &(usize, [u32; 2])| {
                let [width, height] = sizes[index];
                (x..x + width, y..y + height)
            };
            for (number, one) in page.places.iter().enumerate() {
                seen[one.0] += 1;
                let (columns, rows) = area(one);
                assert!(columns.start >= GAP && columns.end + GAP <= page.size[0]);
                assert!(rows.start >= GAP && rows.end + GAP <= page.size[1]);
                for (other_columns, other_rows) in page.places[number + 1..].iter().map(area) {
                    assert!(
                        columns.end + GAP <= other_columns.start
                            || other_columns.end + GAP <= columns.start
                            || rows.end + GAP <= other_rows.start
                            || other_rows.end + GAP <= rows.start
                    );
                }
            }
            // Only an image that is longer itself makes a page longer.
            for (side, length) in page.size.iter().enumerate() {
                let mut own = page.places.iter().map(|(index, _)| sizes[*index][side]);
                assert!(*length <= LONGEST || own.any(|own| own + 2 * GAP == *length));
            }
        }
        assert_eq!(seen, vec![1; sizes.len()]);
    }
}
