# The compiled asset catalogue (`Assets.car`)

`actool` compiles `.xcassets` into one `Assets.car`. This note records what the
file actually is, decoded from `actool` output, so the catalogue can be written
without a Mac.

## Container: an Apple BOM archive

The file is a `BOMStore` — Apple's binary object archive, the same family as the
`.bom` files `mkbom` writes. Its header, big-endian:

| offset | size | field |
|---|---|---|
| 0 | 8 | magic `BOMStore` |
| 8 | 4 | version, always 1 |
| 12 | 4 | number of non-null blocks |
| 16 | 4 | `indexOffset` — where the block table lives |
| 20 | 4 | `indexLength` — block table + free list; `indexOffset + indexLength == file length` |
| 24 | 4 | `varsOffset` |
| 28 | 4 | `varsLength` |

At `indexOffset`:

```
u32 count;                 // capacity of the table, not the number in use
{ u32 address; u32 length; }[count];   // block 0 is always null
u32 freeCount; { u32 address; u32 length; }[freeCount];
```

At `varsOffset`: a variable tree mapping names to block indices, so a reader can
find a chunk by name:

```
u32 count;
{ u32 blockIndex; u8 nameLength; char name[nameLength]; }[count];
```

A catalogue's variables are `CARHEADER`, `RENDITIONS`, `FACETKEYS`,
`APPEARANCEKEYS`, `KEYFORMAT`, `EXTENDED_METADATA` and `BITMAPKEYS`.

## Blocks

Each variable names a block, and the blocks are the archive's objects:

| block | content |
|---|---|
| `CARHEADER` | the catalogue's header |
| `RENDITIONS` | a BOM tree: the list of renditions |
| tree / leaf | `BOMTree` (`tree`, version, child, blockSize 4096, pathCount) and its leaves: a versioned path structure indexing renditions |
| `RATC` | the rendition archive: the rendition descriptors themselves |
| `FACETKEYS`, `APPEARANCEKEYS`, `KEYFORMAT`, `BITMAPKEYS` | key tables |
| `META` | the catalogue's metadata, tagged `META`; empty for a catalogue without extended attributes |
| unnamed blocks | the rendition data (PNG/JPEG blobs, one per rendition) |

A tree block is `{ u32 count; { u32 blockIndex; u8 nameLength; char name[]; }[count]; }`
— the same shape as the variables area, which is what makes `dumpbom`-style
navigation possible.

## How the layout was established

Two things: a real catalogue kept as `fixtures/AssetsSample/Assets.car`, and
variant studies — compile catalogues that differ in exactly one property and see
which byte ranges move.

| variant | size | bytes that differ from the one-image baseline |
|---|---|---|
| rename the image set | 18248 | 1026 … 16268 (the name reaches the tree and the descriptors) |
| 4×4 → 8×8 image | 18248 | 13548 … 13881 (the descriptor's size field and the data) |
| two image sets | 19064 | 15 … 17204 (a second descriptor, block table and index) |

A one-image catalogue is the same size whatever the image is or is called, so the
container is paged and padded rather than tight — which is why a writer can keep
allocations simple.

## The rendition's own blocks

Nothing in the file is a PNG or a JPEG. A one-image catalogue holds, besides the
container and the index:

| block | tag | content |
|---|---|---|
| descriptor payload | — | `scale` and `idiom` as small integers a few bytes apart (changing 1x to 2x flips one byte, universal to iphone flips the next), plus references into the key tables |
| image metadata | `ISTC` | `bitDepth, width, height, length` as four `u32`s, then `BGRA` and a flag, then the source file name (`sample.png`) |
| image data | `MLEC` | the pixels, compressed — the only place they exist in the file |
| catalogue metadata | `META` | build strings (`Xcode 27.2 (27B52) via AssetCatalogAgent-AssetRuntime`) and the catalogue's own info |

`MLEC` sits **inside** the `ISTC` block, not beside it: the image's metadata and
its pixel stream are one chunk, and the byte ranges the variant study found are
inside that chunk, not in the block table.

The pixel stream is very close to raw. Compiling the same 4×4 catalogue in blue
and in red produces payloads that differ in **four bytes** — the colour — with
everything else identical:

```
blue: … 15 00 00 00 e4 ff 00 00 ff 38 04 f0 1f e3 00 00 ff 06 …
red : … 15 00 00 00 e4 00 00 ff ff 38 04 f0 1f e3 00 00 ff 06 …
```

So the stream is a header (`dmp2`, dimensions, lengths) followed by pixels in
`BGRA` order. Small images come out of the compiler **uncompressed** (`dmp2` +
`01 01 0a 04`, then width and height as little-endian `u16`, then the pixels);
larger ones use the same tag with `03 01 0a 04` and a predictor. An encoder
reproducing the uncompressed frame was checked against the compiler's own bytes
for 1×1, 2×1 and 2×2 catalogues and matched exactly.

## The rendition chunk, decoded

An `ISTC` chunk is not metadata followed by pixels: it has three parts, and the
middle one describes the third. Everything in it is **little-endian**, the
prologue included. For a 4×4 image `actool` emits:

| offset | bytes | meaning |
|---|---|---|
| `0x00` | `ISTC` | tag |
| `0x04` | `1` | version |
| `0x08` | `16` | alpha class: `16` opaque, `8` when the source has alpha |
| `0x0c` | `4` | width |
| `0x10` | `4` | height |
| `0x14` | `100` | constant in every catalogue compiled here |
| `0x18` | `BGRA` | pixel order |
| `0x1c` | `1` | premultiplied alpha |
| `0x20` | `0` | — |
| `0x24` | `12` | source file name length, rounded up to four |
| `0x28` | `sample.png` | the source file name, then zero padding |
| `0xa8` | table | the attribute table below |
| … | `MLEC` | the pixel payload below |

The prologue is a fixed 168 bytes (`0xa8`), whatever the name is.

### The attribute table

At `0xa8` comes a 16-byte header and then a stream of records. Each record is an
identifier, a payload length in bytes, and that many bytes of payload — all
little-endian `u32`s:

| offset | field | for the 4×4 sample |
|---|---|---|
| `0xa8` | table length in bytes | `104` |
| `0xac` | `1` | `1` |
| `0xb0` | `0` | `0` |
| `0xb4` | **length of the `MLEC` chunk** | `69` |
| `0xb8` | record `1001`, length 20 | `1, 0, 0, width, height` |
| `0xd4` | record `1003`, length 28 | `1, 0, 0, 0, 0, width, height` |
| `0xf8` | record `1004`, length 8 | `0, 1.0` |
| `0x108` | record `1006`, length 4 | `1` |
| `0x114` | record `1007`, length 4 | **row stride**: `ceil(width*4 / 32) * 32` |
| `0x11c` | end of the table | `MLEC` begins |

Compiling catalogues that differ in one property at a time gives the fields that
move, and they are exactly three: the `MLEC` length at `0xb4`, the two pairs of
width/height inside records `1001` and `1003`, and the stride in record `1007`
(`4×4` → 32, `9×9` → 64 because `36` rounds up to a multiple of 32, `20×4` → 96).
The record identifiers and the `1, 0, 0` prefixes never change.

### The pixel payload

`MLEC` is a 32-byte header then the frame: `MLEC`, a version (`2` opaque, `0` when
the source has alpha), `11`, **payload length = frame length + 16**, `1`, `4`,
**frame length**, `0`. The frame is the `dmp2` chunk described above. Because the
lengths nest — `ISTC` length, `MLEC` length, frame length, table length — a writer
has to recompute all four, which is why replacing pixels without touching the
table produced a catalogue that loaded and drew black.

`fixtures/AssetsSample/actool/` keeps `actool`'s own chunks for 1×1, 2×2 and 4×4
images, so the encoder is tested against the compiler rather than itself:
`encode_rendition` reproduces the 1×1 and 2×2 chunks byte for byte. Those two
sizes are the ones `actool` stores uncompressed (`01`); at 3×3 and above it
switches to the predicted variant (`03`, `04` further up). A writer here emits the
uncompressed frame at any size, and a 4×4 catalogue rewritten that way draws
correctly in the simulator — so the uncompressed variant is not limited to the
sizes the compiler happens to choose it for.

## Rewriting an archive

`Car::rewrite` writes the container back out: a 32-byte header, the first block at
512, every block on a 16-byte boundary, then the variable table, then the block
index (a capacity of 256, the pointers, a zero free count, 16 reserved bytes).
`actool` leaves a 48-byte unreferenced region between the blocks and the
variables; a rewrite zero-fills it, and the result loads.

## What a whole catalogue still needs

A `RATC` chunk holds the tool string and one descriptor per rendition; the
`RENDITIONS`, `FACETKEYS`, `APPEARANCEKEYS` and `BITMAPKEYS` trees index them, and
the `RATC` descriptors and per-rendition key records carry a **16-bit key for the
image set's name** (`0x4820` for `Sample`, `0x764d` for `LongerName`). The system
computes that key from the name it is asked for and looks it up, so a catalogue
renamed without recomputing it is not found: writing the name string and leaving
the key alone makes `imageNamed:` return nil. That key is the one piece of the format still unaccounted for. What the compiler
was made to tell us about it, by compiling catalogues that differ in one name:

| name | key | name | key |
|---|---|---|---|
| `A` | `0xaa16` | `AAAA` | `0xeb38` |
| `B` | `0x0ba3` | `AAAAA` | `0x7331` |
| `AA` | `0xe4fa` | `AAB` | `0x72bb` |
| `AB` | `0x4587` | `ABA` | `0x9247` |
| `BA` | `0x6513` | `BAA` | `0xb257` |
| `Sample` | `0x4820` | `sample` | `0x4820` |
| `Sample1` | `0xe945` | `Hello` / `hello` | `0x5865` |

The name is **case-folded** before hashing — `Hello` and `hello` give the same key,
which is why a case-sensitive hash could not have matched. Order matters (`AB` and
`BA` differ), and the key is a function of the name alone: the same name keeps its
key across catalogues with different layouts, scales and image sizes.

Ruled out so far, each checked against all of the names above: every CRC‑16
polynomial (all 65536, with both reflections, four initial values, both final
xors, and the case-folded bytes), every multiplicative-add and multiplicative-xor
16‑bit hash over the whole multiplier range, djb2/djb2-xor/sdbm/Java/Berkeley
families, FNV‑1 and FNV‑1a (also with all 65536 seeds), Jenkins one-at-a-time and
lookup3, SuperFastHash, Murmur 2 and 3 (all seeds), xxHash32, Adler‑32, CRC‑32 and
CRC‑32C, the CoreFoundation string hash (`CFHash`/`NSString.hash`), and digest
prefixes of MD5/SHA‑1/SHA‑256/SHA‑512/BLAKE2 — with and without length prefixes,
NUL terminators, case folding, five‑bit masking and UTF‑16 encodings. Several of
those were also tried with a final avalanche (`fmix32`, the xxHash avalanche,
Murmur2's mix, Wang's and splitmix's finalisers).

What that leaves is a hash with a strong final mix and an unknown state size, or
something outside this family entirely. It is worth noting how the value is used
rather than how it is computed: a catalogue renamed without recomputing it is not
found (`imageNamed:` returns nil), so the key must match what the system derives at
runtime.

So the writer is complete for the container and the rendition, and a whole
catalogue can be produced once that key is known. Until then `xcp` ships a
catalogue's images as loose files, which the system also reads (see the README).

`fixtures/AssetsSample/Assets.car` is a real three-file catalogue — one 4×4 PNG —
kept precisely so the reader and the writer can be tested against what `actool`
actually produces.

`fixtures/AssetsSample/Assets.car` is a real three-file catalogue — one 4×4 PNG —
kept precisely so the reader (and later the writer) can be tested against what
`actool` actually produces.

## Storyboards

`.storyboardc` is a directory: an `Info.plist` mapping controller identifiers to
nib names, and one `NIBArchive` per scene — not a keyed archive, despite the
extension. Writing those means reproducing Interface Builder's UIKit object
graph; [`STORYBOARDS.md`](STORYBOARDS.md) records the format and how far the
decode has gone.
