//! The deflate decompressor PNG needs.

/// The base length or distance of each code, and how many bits extend it.
const LENGTHS: [(u16, u8); 29] = [
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 0),
    (7, 0),
    (8, 0),
    (9, 0),
    (10, 0),
    (11, 1),
    (13, 1),
    (15, 1),
    (17, 1),
    (19, 2),
    (23, 2),
    (27, 2),
    (31, 2),
    (35, 3),
    (43, 3),
    (51, 3),
    (59, 3),
    (67, 4),
    (83, 4),
    (99, 4),
    (115, 4),
    (131, 5),
    (163, 5),
    (195, 5),
    (227, 5),
    (258, 0),
];

/// The order the code-length code's own lengths come in.
const LENGTH_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// Decompress a raw deflate stream, stopping once `limit` bytes are out.
pub fn inflate(data: &[u8], limit: usize) -> Result<Vec<u8>, String> {
    let mut input = Bits { data, position: 0 };
    let mut out = Vec::new();
    loop {
        let last = input.take(1)? == 1;
        match input.take(2)? {
            0 => stored(&mut input, &mut out)?,
            1 => {
                let mut lengths = [8; 288];
                lengths[144..256].fill(9);
                lengths[256..280].fill(7);
                let codes = [Huffman::new(&lengths), Huffman::new(&[5; 30])];
                compressed(&mut input, &codes, &mut out, limit)?;
            }
            2 => {
                let codes = dynamic(&mut input)?;
                compressed(&mut input, &codes, &mut out, limit)?;
            }
            _ => return Err("a deflate block of an unknown kind".to_string()),
        }
        if last || out.len() >= limit {
            out.truncate(limit);
            return Ok(out);
        }
    }
}

struct Bits<'a> {
    data: &'a [u8],
    /// In bits.
    position: usize,
}

impl Bits<'_> {
    fn take(&mut self, count: u8) -> Result<usize, String> {
        let mut value = 0;
        for bit in 0..count {
            let byte = self
                .data
                .get(self.position / 8)
                .ok_or("the deflate stream is cut short")?;
            value |= ((byte >> (self.position % 8)) as usize & 1) << bit;
            self.position += 1;
        }
        Ok(value)
    }
}

/// A canonical Huffman code: how many codes each length has, and the symbols in
/// code order.
struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Huffman {
        let mut counts = [0; 16];
        let mut symbols = Vec::new();
        for length in 1..16 {
            for (symbol, _) in lengths.iter().enumerate().filter(|(_, l)| **l == length) {
                counts[length as usize] += 1;
                symbols.push(symbol as u16);
            }
        }
        Huffman { counts, symbols }
    }

    fn decode(&self, input: &mut Bits<'_>) -> Result<usize, String> {
        let (mut code, mut first, mut index) = (0, 0, 0);
        for &count in &self.counts[1..] {
            code |= input.take(1)?;
            let count = count as usize;
            if code < first + count {
                return Ok(self.symbols[index + code - first] as usize);
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err("a deflate code that names nothing".to_string())
    }
}

fn stored(input: &mut Bits<'_>, out: &mut Vec<u8>) -> Result<(), String> {
    input.position = input.position.next_multiple_of(8);
    let length = input.take(16)?;
    if input.take(16)? != !length & 0xffff {
        return Err("a stored deflate block whose length is damaged".to_string());
    }
    let start = input.position / 8;
    let bytes = input
        .data
        .get(start..start + length)
        .ok_or("the deflate stream is cut short")?;
    out.extend_from_slice(bytes);
    input.position += length * 8;
    Ok(())
}

fn dynamic(input: &mut Bits<'_>) -> Result<[Huffman; 2], String> {
    let literals = input.take(5)? + 257;
    let distances = input.take(5)? + 1;
    let count = input.take(4)? + 4;
    let mut lengths = [0; 19];
    for &index in &LENGTH_ORDER[..count] {
        lengths[index] = input.take(3)? as u8;
    }
    let code = Huffman::new(&lengths);
    let mut lengths = Vec::with_capacity(literals + distances);
    while lengths.len() < literals + distances {
        let (value, repeat) = match code.decode(input)? {
            16 => {
                let previous = *lengths.last().ok_or("a repeated length with none before")?;
                (previous, 3 + input.take(2)?)
            }
            17 => (0, 3 + input.take(3)?),
            18 => (0, 11 + input.take(7)?),
            length => (length as u8, 1),
        };
        lengths.resize(lengths.len() + repeat, value);
    }
    if lengths.len() > literals + distances {
        return Err("more code lengths than the deflate block has codes".to_string());
    }
    let (literals, distances) = lengths.split_at(literals);
    Ok([Huffman::new(literals), Huffman::new(distances)])
}

fn compressed(
    input: &mut Bits<'_>,
    [literals, distances]: &[Huffman; 2],
    out: &mut Vec<u8>,
    limit: usize,
) -> Result<(), String> {
    while out.len() < limit {
        let symbol = literals.decode(input)?;
        if symbol < 256 {
            out.push(symbol as u8);
            continue;
        }
        if symbol == 256 {
            break;
        }
        let &(length, extra) = LENGTHS
            .get(symbol - 257)
            .ok_or("a deflate length that is not one")?;
        let length = length as usize + input.take(extra)?;
        let symbol = distances.decode(input)?;
        // Two codes to each number of extra bits, after the first four.
        let distance = match symbol {
            0..4 => symbol + 1,
            4..30 => {
                let extra = symbol / 2 - 1;
                1 + ((2 + symbol % 2) << extra) + input.take(extra as u8)?
            }
            _ => return Err("a deflate distance that is not one".to_string()),
        };
        let start = out
            .len()
            .checked_sub(distance)
            .ok_or("a deflate match before the start")?;
        // One byte at a time: a match may overlap what it writes.
        for index in start..start + length {
            out.push(out[index]);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Streams zlib wrote, without its header and checksum.
    /// `b"abcabcabcabcabcabc"` with the fixed code.
    const FIXED: &[u8] = &[0x4b, 0x4c, 0x4a, 0x4e, 0x44, 0x45, 0x00];

    #[test]
    fn a_fixed_code_and_an_overlapping_match_decode() {
        assert_eq!(inflate(FIXED, 100).unwrap(), b"abcabcabcabcabcabc");
        assert_eq!(inflate(FIXED, 5).unwrap(), b"abcab", "stops at the limit");
    }

    #[test]
    fn a_dynamic_code_decodes() {
        // zlib's stream for the squares below, modulo 251.
        let expected: Vec<u8> = (0..600u32).map(|n| (n * n % 251 % 16) as u8).collect();
        let stream = include_bytes!("../../../../fixtures/AssetsSample/squares.deflate");
        assert_eq!(stream[0] >> 1 & 3, 2, "a dynamic block");
        assert_eq!(inflate(stream, 1000).unwrap(), expected);
    }

    #[test]
    fn a_damaged_stream_is_an_error_or_other_bytes() {
        let whole = include_bytes!("../../../../fixtures/AssetsSample/squares.deflate");
        for cut in 0..whole.len() - 1 {
            inflate(&whole[..cut], 1000).unwrap_err();
        }
        for index in 0..whole.len() {
            for value in [0x00, 0x7f, 0x80, 0xff] {
                let mut copy = whole.to_vec();
                copy[index] = value;
                if let Ok(out) = inflate(&copy, 1000) {
                    assert!(out.len() <= 1000);
                }
            }
        }
        // A match that reaches before the first byte.
        inflate(&[0x4b, 0x04, 0x12, 0x00], 100).unwrap_err();
    }
}
