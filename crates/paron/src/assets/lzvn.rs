//! The compression `Assets.car` keeps large bitmaps in.
//!
//! LZFSE streams are a sequence of tagged blocks, and one kind of block, `bvxn`,
//! holds LZVN: byte-aligned literals and matches, with no entropy coding. That is
//! the kind written here, because it is small to write and every LZFSE decoder
//! reads it.

/// The furthest back a match can reach.
const MAX_DISTANCE: usize = 0xffff;

/// Matches shorter than this, a pixel, are left as literals.
const MIN_MATCH: usize = 4;

/// Compress `data` into an LZFSE stream.
pub fn compress(data: &[u8]) -> Vec<u8> {
    let payload = lzvn(data);
    let mut out = Vec::with_capacity(payload.len() + 16);
    out.extend_from_slice(b"bvxn");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(&payload);
    out.extend_from_slice(b"bvx$");
    out
}

fn lzvn(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    // Where each four bytes were last seen, by their hash.
    let mut seen = vec![usize::MAX; 1 << 14];
    let mut position = 0;
    let mut literals = 0;
    let mut last_distance = 0;
    while let Some(next) = data[position..].first_chunk::<MIN_MATCH>() {
        let hash = (u32::from_le_bytes(*next).wrapping_mul(0x9e37_79b1) >> 18) as usize;
        let candidate = std::mem::replace(&mut seen[hash], position);
        let length = |start: usize| {
            let same = data[start..].iter().zip(&data[position..]);
            same.take_while(|(a, b)| a == b).count()
        };
        // Repeating the last distance costs less, so it wins a tie.
        let repeated = match last_distance {
            0 => 0,
            distance => length(position - distance),
        };
        let found = if candidate < position && position - candidate <= MAX_DISTANCE {
            length(candidate)
        } else {
            0
        };
        let (matched, distance) = if found > repeated {
            (found, position - candidate)
        } else {
            (repeated, last_distance)
        };
        if matched < MIN_MATCH {
            position += 1;
            continue;
        }
        put_literals(&mut out, &data[literals..position]);
        put_match(&mut out, matched, distance, distance == last_distance);
        last_distance = distance;
        position += matched;
        literals = position;
    }
    put_literals(&mut out, &data[literals..]);
    // The end of the stream.
    out.extend_from_slice(&[6, 0, 0, 0, 0, 0, 0, 0]);
    out
}

fn put_literals(out: &mut Vec<u8>, literals: &[u8]) {
    for run in literals.chunks(271) {
        put_length(out, 0xe0, run.len());
        out.extend_from_slice(run);
    }
}

/// A length of up to 271: in the opcode, or in the byte after it from 16 on.
fn put_length(out: &mut Vec<u8>, opcode: u8, length: usize) {
    if length < 16 {
        out.push(opcode | length as u8);
    } else {
        out.extend_from_slice(&[opcode, (length - 16) as u8]);
    }
}

fn put_match(out: &mut Vec<u8>, length: usize, distance: usize, repeated: bool) {
    let mut rest = length;
    if !repeated {
        let short = length.min(10);
        let low = distance as u8;
        if distance < 1536 {
            out.extend_from_slice(&[((short - 3) << 3 | distance >> 8) as u8, low]);
            rest -= short;
        } else if distance < 16384 {
            let long = length.min(34) - 3;
            out.extend_from_slice(&[
                (0xa0 | long >> 2) as u8,
                (distance << 2 | long & 3) as u8,
                (distance >> 6) as u8,
            ]);
            rest -= long + 3;
        } else {
            out.extend_from_slice(&[((short - 3) << 3 | 7) as u8, low, (distance >> 8) as u8]);
            rest -= short;
        }
    }
    // What the opcode had no room for repeats the distance.
    while rest > 0 {
        let run = rest.min(271);
        put_length(out, 0xf0, run);
        rest -= run;
    }
}

/// Decompress what [`compress`] writes.
#[cfg(test)]
pub fn decompress(stream: &[u8]) -> Vec<u8> {
    let word = |at: usize| u32::from_le_bytes(stream[at..at + 4].try_into().unwrap()) as usize;
    assert_eq!(&stream[..4], b"bvxn");
    assert_eq!(&stream[12 + word(8)..], b"bvx$");
    let mut input = stream[12..12 + word(8)].iter().map(|&byte| byte as usize);
    let mut out = Vec::new();
    let mut distance = 0;
    loop {
        let opcode = input.next().unwrap();
        let mut next = || input.next().unwrap();
        let length = match opcode {
            6 => break,
            0xe0..=0xff => {
                let length = match opcode & 15 {
                    0 => next() + 16,
                    length => length,
                };
                if opcode < 0xf0 {
                    out.extend((0..length).map(|_| next() as u8));
                    continue;
                }
                length
            }
            0xa0..=0xbf => {
                let pair = next() | next() << 8;
                distance = pair >> 2;
                (opcode & 7) << 2 | pair & 3
            }
            _ => {
                distance = match opcode & 7 {
                    7 => next() | next() << 8,
                    high => high << 8 | next(),
                };
                opcode >> 3
            }
        };
        let length = if opcode < 0xe0 { length + 3 } else { length };
        for _ in 0..length {
            out.push(out[out.len() - distance]);
        }
    }
    assert_eq!(out.len(), word(4), "the length the block declares");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bytes with no pattern worth matching.
    fn noise(length: usize) -> Vec<u8> {
        let mut state = 1u32;
        std::iter::repeat_with(|| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state as u8
        })
        .take(length)
        .collect()
    }

    #[test]
    fn what_is_compressed_decompresses() {
        let pattern = noise(700);
        let far = |gap: usize| [pattern.clone(), vec![7; gap], pattern.clone()].concat();
        for data in [
            Vec::new(),
            vec![1, 2, 3],
            vec![9; 4],
            vec![0; 100_000],
            noise(5000),
            b"abcdabcdabcdabcdabcdefghefgh".to_vec(),
            // A match at each of the three ranges a distance is written in, and
            // one that is out of reach.
            far(100),
            far(5000),
            far(40_000),
            far(70_000),
        ] {
            assert_eq!(decompress(&compress(&data)), data);
        }
    }

    #[test]
    fn a_flat_image_becomes_small() {
        assert!(compress(&vec![200; 40_000]).len() < 400);
    }

    #[test]
    fn a_stream_is_the_bytes_an_lzfse_decoder_was_shown() {
        // Decompressed on macOS with `compression_decode_buffer`.
        assert_eq!(
            compress(b"abcdabcdabcdabcdX"),
            b"bvxn\x11\0\0\0\x12\0\0\0\xe4abcd\x38\x04\xf2\xe1X\x06\0\0\0\0\0\0\0bvx$"
        );
    }
}
