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
| unnamed blocks | the rendition data (`ISTC` chunks, one per rendition; see below) |

A tree block is `tree`, then four big-endian `u32`s: version, the block index of the
first leaf, block size, and path count. A leaf is `{ u16 isLeaf; u16 count;
u32 forward; u32 backward; { u32 index0; u32 index1; }[count]; }`.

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
| image metadata | `ISTC` | version, rendering intent, width and height, then `BGRA` and a flag, then the source file name (`sample.png`); decoded in full below |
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
| `0x08` | `16` | `template-rendering-intent`: `0` original, `8` template, `16` automatic; `0` in an icon. Added to it: `4` for pixels that were drawn from a vector, `256` for an image that also has a vector the system may draw |
| `0x0c` | `4` | width |
| `0x10` | `4` | height |
| `0x14` | `100` | scale, in hundredths: `200` for 2x |
| `0x18` | `BGRA` | pixel order; `GEPJ` for a JPEG file, `FIEH` for a HEIC file, ` GVS` for an SVG file, ` FDP` for a PDF file |
| `0x1c` | `1` | colour space: `1` sRGB, `0` when the payload says |
| `0x20` | `0` | — |
| `0x24` | `12` | layout: `9` a vector, `12` an image, `1003` a part of an atlas, `1004` an atlas, `1009` a colour, `1010` the sizes of an icon |
| `0x28` | `sample.png` | the source file name, in 128 bytes that end with a zero |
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

`MLEC` is a 32-byte header then the frame: `MLEC`, a flag (`2` for an opaque image,
`0` for one with alpha), the compression, here `11`, **payload length = frame length +
16**, `1`, `4`, **frame length**, `0`. The frame is the `dmp2` chunk described above. Because the
lengths nest — `ISTC` length, `MLEC` length, frame length, table length — a writer
has to recompute all four, which is why replacing pixels without touching the
table produced a catalogue that loaded and drew black.

`fixtures/AssetsSample/actool/` keeps `actool`'s own chunks for 1×1, 2×2 and 4×4
images, so the encoder is tested against the compiler rather than itself:
`rendition::bitmap` reproduces the 1×1 and 2×2 chunks byte for byte. Those two
sizes are the ones `actool` stores uncompressed (`01`); at 3×3 and above it
switches to the predicted variant (`03`, `04` further up), which is not decoded.
The uncompressed frame is read at any size.

A larger image is written here the way `actool` does it for iOS 9 to 12, and for app
icons still: compression `4`, which is LZFSE, and `1` added to the flag. The header is
then four words, the last one the number of blocks. Each block is `KCBC`, eight zero
bytes, the number of rows, the length, and an LZFSE stream of those rows, padded to
the stride. `actool` cuts an image in thirds. The streams here are of the simplest kind
(`bvxn`), and with those iOS 27 drew the end of a block black when it held 2 MB that
hardly compressed. Blocks of 1 MB were right, so the limit is 512 KB.

A JPEG file is kept as it is: `DWAR`, `0`, its length, and the file. The prologue has no
width and height, the table has no stride, and record `1006` is the EXIF orientation.

A HEIC file is the same, with the format `FIEH`. Its size is the one after a crop
(`clap`) and before a turn (`irot`) and a mirror (`imir`), which give the orientation. The
EXIF data of the file does not count. `actool` writes the file again with other brands at
its start, and adds a bitmap of the image: the file has the number 2 in attribute `25` of
its key and the bitmap has 0. Here the file is alone, without that attribute, and
unchanged. The iOS 27.2 simulator draws the same pixels.

### A vector

A PDF or an SVG has a bitmap for each scale, like any image, and one more rendition with the file:
layout `9`, `DWAR` as for a JPEG, no size and the scale `0`. Its table has only the records `1004`
and `1006`. `actool` compresses an SVG, and writes a PDF again with only its first page. Here
both are unchanged.

* **Without `preserves-vector-representation`**, the file has part `181` and the scale `0` in its
  key. There is one for each device and appearance: the one for the largest scale.
* **With it**, each file has part `42` and its own scale, or `1`.

A set can have a file for some scales only. `actool` then draws another file of the set for the ones
that are missing: the one for 1x or without a scale, or else the one for the largest scale.

iOS does not draw a vector alone: `imageNamed:` raises an exception when the bitmaps are not there.

The size of a bitmap is the one of the drawing times the scale, rounded up for an SVG and to the
nearest number for a PDF. The drawing is not stretched to that size: it starts at the bottom left. A
length in an SVG is in points, so `1in` is 72. The size of a PDF is its crop box, and `actool` does
not look at `Rotate` and `UserUnit`. The colours of a gradient in an SVG are mixed in the profile
"Generic RGB", as `crates/vector/src/gradient.rs` explains.

## Rewriting an archive

`Car::rewrite` writes the container back out: a 32-byte header, the first block at
512, every block on a 16-byte boundary, then the variable table, then the block
index (a capacity of 256, the pointers, a zero free count, 16 reserved bytes).
`actool` leaves a 48-byte unreferenced region between the blocks and the
variables; a rewrite zero-fills it, and the result loads.

## The tables

`car_writer` writes these; its test compares each block with the one in
`fixtures/AssetsSample/Assets.car`.

`KEYFORMAT` lists the attributes that make up a rendition's key, by number: `7`
appearance, `13` language, `12` scale, `15` device (`0` any, `1` iPhone,
`2` iPad, `4` CarPlay, `6` the App Store), `16` screen size, `9` icon size (only when
there is an icon), `24` gamut (`1` Display P3, only when there is such a rendition), `17`
identifier, `1` element (`85`) and `2` part (`181` an image, `42` a vector, `217` a colour, `220` an
icon, `218` the sizes of an icon).

* `RENDITIONS`: from a key, one 16-bit value for each attribute, to an `ISTC` chunk.
* `FACETKEYS`: from a name to its element, part and identifier.
* `APPEARANCEKEYS`: from the names of the appearances to their numbers. `UIAppearanceAny`
  is 0 and always there. The others are there when a rendition has them:
  `UIAppearanceDark` 1, `UIAppearanceHighContrastAny` 2, `UIAppearanceHighContrastDark`
  3, `UIAppearanceLight` 4, `UIAppearanceHighContrastLight` 5.
* `BITMAPKEYS`: from an identifier to a mask, for each attribute, of the values it has
  among the renditions. The keys are in the entries themselves, not in blocks.

A tree's head has, after the path count, a byte that is `1` for keys in the entries, and
the length of a key, or `0xffffffff` when they differ. When they are all as long, each
page ends with four zero bytes and **a copy of its keys**. The system reads that copy: a
key changed only in its block is not found.

A page holds up to 256 entries here (64 in `BITMAPKEYS`, whose pages are 1024 bytes).
When there are more, a page of pages has `isLeaf` 0, a pair of child and key for each
page but the last, where the key is the last one in that page, and then the last child.

### The identifier

`actool` makes the identifier of `Sample`, `0x2048`, from the name, and how is not
known. It does not have to be: the system finds the identifier in `FACETKEYS` and looks
for it in `RENDITIONS`, and never computes it. This was checked in the simulator with
the fixture. Changed to another value in both tables, the copy of the keys included, the
image loads; changed in only one, `imageNamed:` returns nil. So `car_writer` numbers the
assets from 1, and two names never share an identifier. An image set and a colour set of
the same name are one name with one identifier, and its part in `FACETKEYS` is `181`.

### App icons

Every image of an icon is a rendition of part `220`. Its icon size is the place of its
size among all the sizes in the set, from 1. For each device there is also a rendition
of part `218`, scale 1 and icon size 0, with layout `1010`: `SISM`, `1`, a count, and
the width, height and number of each size. An icon for any device, such as a single
1024×1024 one, is there once for iPhone and once for iPad.

`actool` also leaves two loose files for the home screen, `AppIcon60x60@2x.png` and
`AppIcon76x76@2x~ipad.png`. The iOS 27.2 simulator shows the icon without them.

### Colours

A colour is a rendition of part `217`, scale 1, with layout `1009`. Its chunk has the
name of the set, no size, scale or format, and the attributes `1004` (two zeros) and
`1006` (1). The payload is `RLOC`, 1, the colour space, the number of components, and each
as a 64-bit float. The last one is the alpha.

| Colour space | Number |
|---|---|
| sRGB | 1 |
| Gray Gamma 2.2 | 2 |
| Display P3 | 3 |
| Extended Range sRGB | 4 |
| Extended Range Linear sRGB | 5 |
| Extended Gray | 6 |

`actool` converts nothing: it stores the components of the set, and the system converts
them. A number with a point is read in single precision. `0x80` is 128 of 255, or of the
most that as many digits can say, and `128` is 128 of 255 too. A component that is
missing is 0, also the alpha.

A system colour has `0x100` added to the colour space, and after the components a second
`RLOC`, 1, the length of its name, and the name, such as `systemBlueColor`. The system
looks the name up and does not read the components. This was checked with other ones in
their place. So `paron` writes the ones `actool` has for a name it does not know.

`actool --accent-color` also puts the name of the set in the app's `Info.plist`, as
`NSAccentColorName`, and `--widget-background-color` as `NSWidgetBackgroundColorName`. Without
a colour in the set, or without the set, there is no key.

`fixtures/AssetsSample/Assets.car` is a real three-file catalogue — one 4×4 PNG —
kept precisely so the reader and the writer can be tested against what `actool`
actually produces.

## Storyboards

`.storyboardc` is a directory: an `Info.plist` mapping controller identifiers to
nib names, and one `NIBArchive` per scene — not a keyed archive, despite the
extension. Writing those means reproducing Interface Builder's UIKit object
graph; [`STORYBOARDS.md`](STORYBOARDS.md) records the format and how far the
decode has gone.
