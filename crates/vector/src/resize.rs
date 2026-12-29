//! Makes a picture smaller, as Core Graphics does at its high quality.

use std::f64::consts::PI;

use crate::Bitmap;

/// How far the filter reaches to each side, in pixels of the result.
const REACH: f64 = 2.0;

/// A pixel of the source, and its share in one of the result.
type Share = (usize, f32);

impl Bitmap {
    /// The same picture with another size. Measured with `actool`, the filter is Lanczos with two
    /// lobes, over the stored values with premultiplied alpha. It goes across first, to whole
    /// numbers, and then down. The results differ by 1 of 255 at most.
    #[must_use]
    pub fn resized(&self, width: u32, height: u32) -> Self {
        let columns = shares(self.width, width);
        let rows = shares(self.height, height);
        let across: Vec<[u8; 4]> = self
            .pixels
            .chunks(self.width as usize)
            .flat_map(|row| columns.iter().map(|shares| sum(shares, |x| row[x])))
            .collect();
        let row = width as usize;
        let pixels = rows.iter().flat_map(|shares| {
            let across = &across;
            (0..row).map(move |x| {
                let [blue, green, red, alpha] = sum(shares, |y| across[y * row + x]);
                // A colour with its alpha in it cannot be more than the alpha.
                [blue, green, red, alpha.max(blue).max(green).max(red)]
            })
        });
        Self {
            width,
            height,
            pixels: pixels.collect(),
        }
    }
}

fn sum(shares: &[Share], color: impl Fn(usize) -> [u8; 4]) -> [u8; 4] {
    let sum = shares.iter().fold([0.0; 4], |sum, &(place, share)| {
        let color = color(place);
        std::array::from_fn(|part| sum[part] + f32::from(color[part]) * share)
    });
    sum.map(|part| part.round().clamp(0.0, 255.0) as u8)
}

/// For each pixel of a side with `to` pixels, what it takes from the ones of a side with `from`. The
/// first pixels of both sides are at the same place, and so are the last ones.
fn shares(from: u32, to: u32) -> Vec<Vec<Share>> {
    let last = f64::from(from - 1);
    let step = last / f64::from(to - 1);
    // A larger picture takes from its nearest pixels.
    let unit = step.max(1.0);
    let side = 0..to;
    side.map(|place| {
        let center = f64::from(place) * step;
        let first = (center - REACH * unit).ceil() as i32;
        let end = (center + REACH * unit).floor() as i32;
        // Past its sides, the picture goes on with its outer pixels.
        let weights = (first..=end).map(|it| {
            let distance = (f64::from(it) - center) / unit;
            let inside = f64::from(it).clamp(0.0, last) as usize;
            (inside, lanczos(distance))
        });
        let weights: Vec<(usize, f64)> = weights.collect();
        let total: f64 = weights.iter().map(|(_, weight)| weight).sum();
        let shares = weights.into_iter();
        shares
            .map(|(it, weight)| (it, (weight / total) as f32))
            .collect()
    })
    .collect()
}

fn lanczos(x: f64) -> f64 {
    let sinc = |x: f64| {
        if x == 0.0 {
            1.0
        } else {
            (PI * x).sin() / (PI * x)
        }
    };
    if x.abs() < REACH {
        sinc(x) * sinc(x / REACH)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture with one colour up to the column `edge`, and another one after it.
    fn edge(edge: usize, left: [u8; 4], right: [u8; 4]) -> Bitmap {
        let row = (0..1024).map(|x| if x < edge { left } else { right });
        let row: Vec<[u8; 4]> = row.collect();
        Bitmap {
            width: 1024,
            height: 1024,
            pixels: row.repeat(1024),
        }
    }

    /// Where the edge is, a column, and the pixels from there on.
    const EDGES: [(usize, usize, [u8; 9]); 8] = [
        (8, 0, [59, 144, 197, 192, 192, 192, 192, 192, 192]),
        (212, 21, [64, 64, 63, 68, 173, 194, 192, 192, 192]),
        (502, 56, [64, 61, 88, 191, 192, 192, 192, 192, 192]),
        (509, 56, [64, 64, 59, 109, 197, 192, 192, 192, 192]),
        (516, 56, [64, 64, 64, 58, 132, 198, 192, 192, 192]),
        (527, 56, [64, 64, 64, 64, 60, 98, 195, 192, 192]),
        (811, 90, [64, 64, 64, 60, 94, 193, 192, 192, 192]),
        (1000, 111, [64, 64, 64, 64, 60, 96, 194, 192, 192]),
    ];

    /// The numbers are the ones of `actool`, in the file for the home screen of an iPhone.
    #[test]
    fn a_sharp_edge_is_as_smooth_as_with_actool() {
        let gray = |level: u8| [level, level, level, 255];
        for (place, first, expected) in EDGES {
            let small = edge(place, gray(64), gray(192)).resized(120, 120);
            assert_eq!((small.width, small.height), (120, 120));
            assert_eq!(small.pixels.len(), 120 * 120);
            for y in [0, 60, 119] {
                let row = &small.pixels[y * 120..][first..][..expected.len()];
                for (pixel, expected) in row.iter().zip(expected) {
                    assert_eq!(*pixel, gray(pixel[0]));
                    let difference = pixel[0].abs_diff(expected);
                    assert!(difference <= 1, "{place}: {row:?}");
                }
            }
        }
    }

    #[test]
    fn a_flat_picture_keeps_its_colour() {
        let color = [12, 200, 77, 255];
        let small = edge(0, color, color).resized(152, 152);
        assert!(small.pixels.iter().all(|pixel| *pixel == color));
    }

    /// Between the two directions, `actool` keeps no more than 255 and no less than 0.
    #[test]
    fn a_corner_is_as_with_actool() {
        let [black, white] = [[0, 0, 0, 255], [255; 4]];
        let row = |one, two| edge(515, one, two).pixels[..1024].to_vec();
        let corner = Bitmap {
            width: 1024,
            height: 1024,
            pixels: [
                row(black, white).repeat(515),
                row(white, black).repeat(1024 - 515),
            ]
            .concat(),
        };
        let small = corner.resized(120, 120);
        let around = |y: usize| [59, 60, 61].map(|x| small.pixels[y * 120 + x][0]);
        let rows = [59, 60, 61].map(around);
        assert_eq!(rows, [[0, 168, 255], [165, 116, 90], [255, 87, 0]]);
    }

    /// Beside an edge, the filter gives more than there was: here a colour above its alpha.
    #[test]
    fn the_alpha_is_never_less_than_a_colour() {
        let small = edge(515, [0, 0, 0, 255], [0, 128, 128, 128]).resized(120, 120);
        let beside = [60, 61, 62].map(|x| small.pixels[60 * 120 + x]);
        let expected = [[0, 83, 83, 173], [0, 133, 133, 133], [0, 128, 128, 128]];
        assert_eq!(beside, expected);
    }

    #[test]
    fn a_picture_can_become_larger() {
        let small = Bitmap {
            width: 1,
            height: 2,
            pixels: vec![[0, 0, 0, 255], [255; 4]],
        };
        let large = small.resized(3, 8);
        assert_eq!(large.pixels.len(), 24);
        assert_eq!((large.pixels[0][0], large.pixels[23][0]), (0, 255));
    }
}
