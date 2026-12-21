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

## The table inside `ISTC`

An `ISTC` chunk is not just metadata followed by pixels: it carries a small table
describing its own parts — `04` (the size), offsets (`0x3e9`, `0x3eb`, `0x3ec`
in a one-image catalogue) and lengths (`20`, `28`, `8`, `32`) for the nested
`MLEC` and `dmp2` chunks.

That table is what a writer must recompute. Replacing the pixel payload with a
longer uncompressed frame while leaving the table alone produces a catalogue the
system still loads — and draws **black**, because the table's lengths no longer
match the payload. The next step is therefore the table, not the container: the
container, index and descriptors are already read and written correctly by
`xcp::car`.

## What writing one needs

1. emit the BOMStore container: header, block table, free list, variables tree;
2. emit the rendition list: `RENDITIONS` tree, its leaves, and `RATC` with one
   descriptor per rendition (name, scale, idiom, pixel size, and the data);
3. emit the image data blocks;
4. store the pixels in the compressed form `MLEC` expects, using its
   uncompressed frame;
5. keep `META` consistent with the rest.

`fixtures/AssetsSample/Assets.car` is a real three-file catalogue — one 4×4 PNG —
kept precisely so the reader (and later the writer) can be tested against what
`actool` actually produces.

## Storyboards

`.storyboardc` is a directory: an `Info.plist` mapping controller identifiers to
nib names, and one keyed-archive `.nib` per scene. Writing those means
reproducing Interface Builder's UIKit object graph, which is a separate (and
larger) job; it is not started.
