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

The pixels are sRGB. `actool` converts a PNG with another colour profile, or with a `gAMA` chunk for other
colours, which can have a `cHRM` chunk beside it. A colour outside sRGB becomes the nearest one. A profile
that cannot be read, or that is for another kind of picture, such as one for print colours, changes
nothing. `paron` does the same. In twelve
pictures (Display P3 with 8 and 16 bits, Adobe RGB, Generic RGB, a linear one, and grey ones), a
pixel differed from the one of `actool` by 2 of 255 at most in the iOS 27.2 simulator. When a colour is
outside sRGB and the profile shows more than sRGB does, `actool` adds a second rendition: gamut `1`,
the format `RGBW` (stored `WBGR`), colour space 4 and a frame with `0a 14`. Its pixels are half floats
of extended sRGB, where a pure red of Display P3 is `1.093, -0.227, -0.150`. `paron` does not write this one
([issue 341](https://github.com/matinzd/paron/issues/341)), and prints a warning. `actool` has none for a PNG
with a palette and no `tRNS` chunk, and `paron` then prints no warning. For a colour at the edge of sRGB, or one that is
almost transparent, the warning can be there without a second rendition, or the other way round.

## The rendition chunk, decoded

An `ISTC` chunk is not metadata followed by pixels: it has three parts, and the
middle one describes the third. Everything in it is **little-endian**, the
prologue included. For a 4×4 image `actool` emits:

| offset | bytes | meaning |
|---|---|---|
| `0x00` | `ISTC` | tag |
| `0x04` | `1` | version |
| `0x08` | `16` | `template-rendering-intent`: `0` original, `8` template, `16` automatic; `0` in an icon. Added to it: `4` for pixels that were drawn from a vector, `64` for an image or a symbol that the system turns around for the other direction, `256` for an image that also has a vector the system may draw |
| `0x0c` | `4` | width |
| `0x10` | `4` | height |
| `0x14` | `100` | scale, in hundredths: `200` for 2x |
| `0x18` | `BGRA` | pixel order; `GEPJ` for a JPEG file, `FIEH` for a HEIC file, ` GVS` for an SVG file, ` FDP` for a PDF file |
| `0x1c` | `1` | colour space: `1` sRGB, `0` when the payload says |
| `0x20` | `0` | — |
| `0x24` | `12` | layout: `9` a vector, `12` an image, `1003` a part of an atlas, `1004` an atlas, `1005` the names in an atlas, `1009` a colour, `1000` a data file, `1010` the sizes of an icon, `1017` a drawing of a symbol |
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

### A data file

A data set has files for the app to read. Each one is a rendition with layout `1000`, format `DATA`
(`ATAD` in the file), no size, the scale `100` and the colour space `0`. The name is
`CoreStructuredImage` for each one, and the payload is `DWAR`, not compressed. Its key is the one of
an image at 1x, so an image set of the same name must not have one: `actool` stops, and so does
`paron`.

Between the records `1004` and `1006` is `1005`, the type of the file: its length with a zero at the
end, `0`, the text, and the zero. The type is `universal-type-identifier` in `Contents.json`, whatever
it says. Without one it comes from the extension. The table
[`file-types.tsv`](../crates/paron/src/assets/file-types.tsv) has what `actool` answers for the 795
extensions that macOS and Xcode know, and `inventory types` writes it. For another extension, macOS
makes a type from the text `1=<extension>`: `dyn.a`, and then a letter for every five bits. The letters
are `abcdefghkmnpqrstuvwxyz0123456789`. `actool` also asks the other apps of the Mac for their types,
which `paron` cannot know.

Only the device, the memory, the graphics feature set and the display gamut choose a file. `actool`
does not look at an appearance, a scale or a language. Of two files for the same case it takes the
first one. A HEIC file is there twice, with `2` for attribute `25` in the second key, which is the same
in everything else. `paron` writes it once.

### A sprite atlas

The images of an atlas share one picture for each scale, device and appearance. There are three kinds
of rendition:

* **The picture**: layout `1004`, element `9`, part `181`, and the name
  `ZZZZExplicitlyPackedAsset-<scale>.0.0-gamut0`. Its payload is the one of an image. Record `1012`
  has the number of images, `0`, and for each image six zeros, `1.0`, the length of its key in bytes,
  and the key. A key is a list of pairs, an attribute and its value as `u16`, and ends with a pair of
  zeros. The records `1020`, `1021` and `1022` have the number of images and the same bytes for each.
* **The names**: layout `1005`, element `9`, part `127`, scale 1, and no payload. Record `1013` has
  the number of names, `0`, and each name after its length. The order does not look at capital
  letters. An image of the atlas that is not in the picture, such as a HEIC, has its name here too.
  `actool` leaves this rendition out when an image set or a data set has the name of the atlas.
* **An image**: layout `1003` and the key of any image, but no payload. Record `1010` leads to the
  picture: `KLNI`, `0`, the column, the row, the width and the height as `u32`, then `12` as `u16`, the
  length of the key of the picture, and that key. **The rows count from below.** Columns and rows at
  the edges that show nothing are not in the picture. The size in the prologue is the one that is
  left, record `1001` has the whole size, and record `1011` has `1011`, `0`, the whole size, the columns cut
  off at the left, the rows cut off at the top, and the size that is left.

When the images need more than one picture, attribute `8` numbers them from 0. It comes after `9` in
`KEYFORMAT`. There are two empty pixels around each image. Where an image goes and when a new picture
begins is free, and `paron` does it in its own way: rows of images, the highest ones first, and no side
over 2048 pixels unless an image is longer itself. `actool` decodes a JPEG for the picture, and
leaves a HEIC outside, as an image by itself. For a target before iOS 13 it writes everything twice,
with attribute `25`, which `paron` does not.

### A symbol

A symbol set has templates. A template is one SVG with a drawing for each weight and size: a group with
an id such as `Regular-M`. Each drawing is a rendition of its own, with layout `1017`, format
` GVS`, no size, the scale `100` and the colour space `0`. The payload is a small SVG, in `DWAR`
as above. `actool` compresses it. These rules were measured with about 290 templates that `actool` of
Xcode 27.2 compiled. `crates/vector/src/symbol.rs` follows them.

After the records `1004` and `1006`, the table has two more:

| Record | Values |
|---|---|
| `1018` | flags (`3`, and `4` more when the system can mix the drawings), the size of the font (`17`), the baseline above the bottom of the drawing, the capline above the baseline, the version of the template, the left margin, 1.162109375, the right margin, 1.162109375, and the number of pictures. For each picture follow an index and a size of a font |
| `1019` | `1`, the rendering mode (`1` template, `2` multicolor, `3` hierarchical, `4` palette, `0` any other), and the layers (`1` multicolor, `2` hierarchical) |

* **The size.** The distance between `Baseline-M` and `Capline-M`, divided by 1443/2048 and rounded, is
  the size of the font in the template. The drawing is scaled from that to 17 points.
* **The margins** are the distances from the drawing to the lines `left-margin-Regular-M` and
  `right-margin-Regular-M`, for each drawing with its own name. In a template before version 2 they are
  boxes, and only the width counts. A drawing without margins has the ones of Regular-M, or else of
  Regular-S. When the drawings can be mixed, Regular-S comes first.
* **Mixing.** With Ultralight-S, Regular-S and Black-S, and from version 3 on, the system makes the
  other drawings from these three. They need the same shapes in the same order, and paths with the
  same commands. Otherwise there has to be a Regular-M.
* **Layers.** Classes that start with `multicolor-` and `hierarchical-` make them, from version 3 on.
* **The SVG.** The view box is around the shapes and the width of their lines, and the group `s` has the
  scale. The styles of the classes in the drawing are in a `<style>`, and also in the attributes. A
  class that starts with `SFSymbolsPreview` is only in the attributes. A number has six digits. For a
  command that a path repeats without its letter, `paron` writes the letter, which means the same.

`actool` also adds pictures of Regular-M for text of 15, 17 and 20 points, at each scale. The
key has their index in attribute `9`. When it cannot make a Regular-M, there are none, and that is
the form that `paron` always writes. The system then draws each size itself.

### A direction of the language

An image or a symbol with `language-direction` has the direction in its key. When all the entries of a set
have the same one, the system turns the drawing around for the other direction, which is the flag `64` in
each rendition, also in the one with the file of a vector. When one entry has no direction, the directions of
the whole set do not count. This can be an entry without a file, or one for a watch or a Mac. An entry for a
television or the Vision Pro, and one with `unassigned`, decide nothing. Two images can then be for the same
case, and `actool` takes one of them by chance. `paron` takes the one without a direction, if it has a file.
Two symbols with different directions stop the build then, in both. For a colour, the direction never counts.

In a sprite atlas, the images for both directions are in the same picture, whose key has no direction. Its
list of images has the keys with their directions, after the part, and it is in the order of the direction
and then of the identifier.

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
identifier, `1` element (`85`, or `9` for a sprite atlas) and `2` part (`181` an image or a data file, `42` a vector, `59` a symbol, `217` a
colour, `220` an icon, `218` the sizes of an icon).

With a symbol there are three more: `26` weight (`1` Ultralight to `9` Black) and `27` size (`1` small to
`3` large) after `16`, and `25` before `24`, which is `5` for a symbol and `0` for the rest. With a
direction, `4` comes after `24`: `5` left to right, `4` right to left.

* `RENDITIONS`: from a key, one 16-bit value for each attribute, to an `ISTC` chunk.
* `FACETKEYS`: from a name to its element, part and identifier, and to `5` for attribute `25` when it
  has a symbol. An accent is a character of its own (`é` is `e` and U+0301), also when the folder
  has the other form. iOS looks only for this form, whatever the app writes.
* `APPEARANCEKEYS`: from the names of the appearances to their numbers. `UIAppearanceAny`
  is 0 and always there. The others are there when a rendition has them:
  `UIAppearanceDark` 1, `UIAppearanceHighContrastAny` 2, `UIAppearanceHighContrastDark`
  3, `UIAppearanceLight` 4, `UIAppearanceHighContrastLight` 5, and for an app icon
  `ISAppearanceTintable` 10.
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
assets from 1, and two names never share an identifier. An image set, a data set, a sprite atlas, a symbol
set and a colour set of the same name are one name with one identifier. Its part in `FACETKEYS` is the
one of the first of them, in this order. An atlas has its element there, and no part.

### App icons

Every image of an icon is a rendition of part `220`. Its icon size is the place of its
size among all the sizes in the set, from 1. For each device there is also a rendition
of part `218`, scale 1 and icon size 0, with layout `1010`: `SISM`, `1`, a count, and
the width, height and number of each size. An icon for any device, such as a single
1024×1024 one, is there once for iPhone and once for iPad.

A dark picture has `1` for attribute `7`, and a tinted one has `10`, which is `ISAppearanceTintable`
in `APPEARANCEKEYS`. Their sizes are in the same list. `actool` uses a picture for `universal` only
with `"platform": "ios"`, and one for a device only without a `platform`. For an icon, `actool` looks only at
`luminosity`: the last one counts, and an image with an unknown one is left out. A picture with only
other appearances, such as a high contrast, is a light one. Of two pictures for the same case, the one
whose decomposed file name is first by its bytes is used. When only one of the two has a `scale`, the
picture in the catalogue changes from run to run, and `paron` uses the one without it. `actool` takes a
dark and a tinted picture only from an image for `universal`, not for `iphone` or `ipad`. It stores a picture
with only gray pixels as gray (` 8AG`, colour space `2`), and `paron` stores it in colour.

`actool` also leaves two loose files for the home screen, `AppIcon60x60@2x.png` and
`AppIcon76x76@2x~ipad.png`. A picture for that device alone is copied. Otherwise, `actool` makes the file
of the 1024×1024 picture, also when the icon has a `universal` picture of that size. Only with
`--standalone-icon-behavior all` is that one copied. `paron` makes the files too, with the same filter:
Lanczos with two lobes, over the sRGB values with premultiplied alpha. The outer pixels of both pictures
are at the same place, so a step is `1023 / 119` pixels and not `1024 / 120`. The filter goes across
first, to whole numbers, and then down. With an 8-bit sRGB picture, a pixel differs from the one of
`actool` by 1 of 255 at most, with the alpha multiplied in. A 16-bit picture gives up to 2. A picture
that is not sRGB is converted to it first, as with `actool`, and then the difference is up to 2.

A picture for one device without a `scale` is left out, with a warning, and so is one that does not have
the pixels of its size and scale. When no picture is left because of the pixels, it is an error, as in
`actool`. `actool` also ignores a size that a device does not have, such as `iphone` 60 points at 1x or
`ipad` 83.5 points at 1x, without an error. `paron` uses the first one, and stops at the second.

The `Info.plist` names the files for both devices, also in an app for only one of them. The entry of the
other device then has no `CFBundleIconName`, unless the icon has a picture for that device alone. The one
for the App Store (`ios-marketing`) counts as one for the iPhone. A copied `universal` picture is only
named for a device that the app is for.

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
