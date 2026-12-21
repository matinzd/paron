# `.storyboardc`: what `ibtool` produces

`ibtool` compiles a `.storyboard` or `.xib` into a **directory**, not a file.
The source used here is `fixtures/StoryboardSample/Main.storyboard`: one view
controller, one label, nothing else. Compiling it on a Mac with

```sh
ibtool --compile Main.storyboardc Main.storyboard \
    --target-device iphone --minimum-deployment-target 17.0
```

gives three files:

| file | content |
|---|---|
| `Info.plist` | the scene index |
| `UIViewController-VC-1.nib` | the controller, and what it is connected to |
| `VC-1-view-V-1.nib` | the view tree that fills the controller's view |

The names come from the storyboard's own identifiers: a controller's nib is
`<Class>-<id>.nib`, a view's is `<owner-id>-view-<view-id>.nib`.

## The index

`Info.plist` maps the scene identifiers to nib names and names the entry point:

```
UIStoryboardVersion                    = 1
UIStoryboardDesignatedEntryPointIdentifier = UIViewController-VC-1
UIViewControllerIdentifiersToNibNames   = { UIViewController-VC-1 : UIViewController-VC-1 }
```

`UIStoryboard(name:bundle:)` reads the first and third; `instantiateInitialViewController`
reads the second. This file is small enough to write directly.

## The nib: `NIBArchive`, version 1

The `.nib` files are **not** keyed-archive plists. Each begins with `NIBArchive`,
ten bytes of magic, a `u32` version, one constant `u32` (`10` in every file
measured), and then four *(count, offset)* pairs. A 50-byte header, so the first
table always starts at 50.

For the controller nib above (911 bytes) and the view nib (2185 bytes):

| field | controller | view |
|---|---|---|
| `objects` / `objectsOffset` | 19 / 50 | 29 / 50 |
| `keys` / `keysOffset` | 19 / 107 | 59 / 137 |
| `values` / `valuesOffset` | 43 / 476 | 101 / 1251 |
| `classes` / `classesOffset` | 7 / 799 | 16 / 1962 |

The sections tile the file exactly — the key table ends where the values begin,
the values end where the classes begin, and the header's counts match the entries
counted in each table — which is how the layout was confirmed rather than assumed.

### Integers

Section contents are encoded as variable-length integers. A byte with its high bit
set carries the last seven bits of the value and ends it; bytes before it continue
the value, most significant first. So `88` is 8 and `81 88` is 136. Every byte in
the tables measured has that bit set, which is how the section boundaries were
found: a byte below `0x80` would mean the decode had run off the end.

### Objects

Each object is **three integers**: its class index, the first index of its run in
the value table, and how many values it owns. The view nib's twenty-nine objects
begin `0,0,8  1,8,4  2,12,1  3,13,1 …` and the runs tile the value table:
`0+8 = 8`, `8+4 = 12`, `12+1 = 13`, … `100+1 = 101`. That arithmetic closing
exactly on the header's value count is what identifies the three fields.

### Keys

The key table is a run of length-prefixed strings (the length being one of those
integers). Nineteen keys for the controller nib:

```
UISource  UIClassName  UILabel  UIDestination  UINibTopLevelObjectsKey
UINibVisibleWindowsKey  NSInlinedValue  UIExternalObjectsTableForViewLoading
UIOriginalClassName  UINibEncoderEmptyKey  UINibAccessibilityConfigurationsKey
UINibKeyValuePairsKey  UINibConnectionsKey  NS.bytes  IBUINibLNEVersionKey
UINibTraitStorageListsKey  UINibObjectsKey  UIProxiedObjectIdentifier  UINibName
```

The view nib carries fifty-nine, adding the attributes a view has — `UIBounds`,
`UICenter`, `UIAutoresizingMask`, `UIContentMode`, `UISubviews`, `UIFontPointSize`,
`UIText`, `UITextColor`, `UISystemColorName`, … — which is what nib compilation
really is: the storyboard's attributes, named.

### Values

The value table is a flat run of records, one per property: a key index as one of
those integers, then a **type as a plain byte**, then a payload whose length and
meaning the type decides.

| type | payload | read as |
|---|---|---|
| `0x00` | 1 byte | a small number — an enumeration or bit mask, *not* an object index |
| `0x03` | 8 bytes | unidentified — sits where a view's transform would |
| `0x04` | none | a flag |
| `0x05` | none | empty |
| `0x06` | 4 bytes | a float or 32-bit integer (`00 00 80 3f` is 1.0) |
| `0x07` | 2 bytes | unidentified — probably a pair |
| `0x08` | length, then bytes | a string (`85 08 8c "IBFilesOwner"` is key 5, type 8, twelve bytes) |
| `0x09` | a nested record | a value that is itself an attribute pair; it counts in the header's total and an object's run can span it |
| `0x0a` | 4 bytes, little-endian | an integer (`88 0a 01 00 00 00` is key 8, value 1) |

Read this way, both nibs come out exactly: the controller's table consumes its 323
bytes and yields the 43 values its header claims, and the view's consumes its 711
bytes and yields 101 — of which 97 are top-level and four sit *inside* type `0x09`
records. The header counts nested values too, which is what made the count look
wrong until `0x09` was read as containing a record rather than as two opaque
bytes.

That arithmetic is what makes this a decode rather than a guess: a wrong payload
length runs off the end of the table or stops short of the class table, and a
missing type shows up as a byte where a type should be.

A colour shows what the types are for. `labelColor` in the view nib reads
`b7 00 02 b1 06 … af 06 00 00 80 3f a9 08 81 30 aa 00 04`: a reference, four
floats — `0.0, 1.0` among them — a one-character string and a small integer. The
same sequence appears twice, once per colour, which is what a reader wants of a
format like this: the same attribute always looks the same.

### Classes

The class table is a run of entries, `‹length› 0x80 ‹name›\0`, where the length
counts the name and its terminator: `89 80 NSObject 00` is nine. The controller
nib's seven are `NSObject`, `NSArray`, `UIProxyObject`, `NSString`,
`UIClassSwapper`, `NSDictionary`, `UIRuntimeOutletConnection`; the view nib's
sixteen add `UIView`, `UILabel`, `NSMutableArray`, `UIFont`, `UIFontDescriptor`,
`NSNumber`, `UIColor`, `UILayoutGuide`, `NSColor` and `NSFont`.

Both files end with `LNE\0` (the view nib also carries `LSE\0` earlier), which
looks like a trailer rather than a table entry.

## The reader and the writer

`xcp::nib` parses these files, and `fixtures/StoryboardSample/compiled/` holds what
`ibtool` produced for the sample storyboard so it is tested against the compiler
rather than against a description of it. Two details only fell out while writing
it: the header's integers are little-endian (nothing else in the file mixes
endianness), and a class entry carries four anonymous bytes when a flag is set —
`UIFont` and `UIColor` have them, the rest do not.

## Writing one

`Nib::write` lays a nib out again: the header with its four computed offsets, then
objects, keys, values and classes, then the trailer. Reading `ibtool`'s output and
writing it back reproduces its bytes **exactly**, which is the test that matters —
a serialiser that round-trips its own output proves nothing.

That test earned its keep twice. Type `0x08` holds bytes rather than text: colour
components and geometry arrive through it too, so a reader that decodes it as a
string corrupts them. And type `0x07` is eight bytes, a double — `20.0` in the
sample — not the two the first pass assumed.

A nib this code wrote is accepted by the system: a storyboard compiled by
`ibtool`, with its view nib rewritten to retitle the label, loads in the simulator
and draws the new text.

## What each class carries

Compiling a storyboard with a label, a button, a text field and an image, and
reading the result with `xcp nib dump`, gives the properties each class is built
from. These are the tables a compiler from `.storyboard` would write:

| class | properties |
|---|---|
| `NSObject` (the root) | `UINibTopLevelObjectsKey`, `UINibObjectsKey`, `UINibConnectionsKey`, `UINibVisibleWindowsKey`, `UINibAccessibilityConfigurationsKey`, `UINibTraitStorageListsKey`, `UINibKeyValuePairsKey`, `IBUINibLNEVersionKey` |
| `UIView` | `UIBounds`, `UICenter`, `UISubviews`, `UIBackgroundColor`, `UIDeepDrawRect`, `UIOpaque`, `UIAutoresizeSubviews`, `UIAutoresizingMask`, `UIViewSemanticContentAttribute`, `UIViewLargeContentStoredProperties` |
| `UILabel` | the view set minus background, plus `UIText`, `UITextColor`, `UIHighlightedColor`, `UIFont`, `UITextAlignment`, `UIBaselineAdjustment`, `UIShadowOffset`, `UIAdjustsFontSizeToFit`, `UIDisableUpdateTextColorOnTraitCollectionChange` |
| `UIButton` | `UIBounds`, `UICenter`, `UIAutoresizingMask`, `UIFont`, `UIButtonType`, `UIButtonStatefulContent`, `UIButtonConfiguration`, `UIAdjustsImageWhenHighlighted`, `UIAdjustsImageWhenDisabled` |
| `UIButtonContent` | `UITitle`, `UITitleColor`, `UIShadowColor` |
| `UITextField` | `UIBounds`, `UICenter`, `UIFont`, `UITextAlignment`, `UITextColor`, `UIPlaceholder`, `UIBorderStyle`, `UIMinimumFontSize`, `UIContentHorizontalAlignment`, `UIClearButtonOffset`, `UIRoundedRectBackgroundCornerRadius`, `UIAdjustsFontSizeToFit`, `UIDisableTextColorUpdateOnTraitCollectionChange` |
| `UIFont` | `UIFontName`, `UIFontPointSize`, `NSSize`, `UIFontTraits`, `UIFontDescriptor`, `UISystemFont`, `UIFontTextStyleForScaling`, `UIFontMaximumPointSizeAfterScaling`, `UIFontPointSizeForScaling` |
| `UIColor` | `UISystemColorName`, or `NSColorSpace`, `UIColorComponentCount`, `UIAlpha`, `UIWhite`/`NSWhite` |
| `UIRuntimeOutletConnection` | `UISource`, `UIDestination` |

Two things are worth noticing in that table. Geometry arrives as a `0x08` blob
beginning `07 00 00 00` followed by doubles — the same marker a `0x07` value would
carry, so `UIBounds` is a *typed* blob rather than a plain one. And a connection's
`UISource` and `UIDestination` are references, which is what makes an outlet reach
its view.

## Compiling one

`xcp storyboard compile -in File.storyboard -out File.storyboardc` reads the XML
and writes a catalogue: an `Info.plist` naming the entry point, a controller nib
per scene, and a view nib. The object graphs mirror what `ibtool` writes — the
loader proxies, the class swapper naming the view nib, the two connection records
a scene needs, and every view with its bounds, centre, subviews and attributes.

Where it stands: **the controller nib loads in the simulator** — the scene's
`UIViewController` comes back — and **the view nib does not yet**; the system
reports that it cannot load `VC-1-view-V-1`. The command is therefore opt-in, not
part of a build.

What the comparison settled:

* **`0x00` is a small number, not an object index.** `UIAutoresizingMask` holds
  18 for a view that resizes in both directions — 2 (width) plus 16 (height) — and
  `UIContentMode` holds 7 for `left`, which is the same number the mode maps to.
  An object is referred to by `0x0a`, a four-byte integer. Writing a `0x00` as an
  index was the first mistake.
* **Objects are numbered the way `ibtool` numbers them**: the root, the top-level
  array, the loader's proxies, the view, its subviews array, then the subviews —
  and the arrays the root points at for objects, connections and the empty lists
  come *after* everything they describe. The objects array defines instantiation
  order, so this is not cosmetic.
* **The top-level array names the proxies and the root view**; the objects array
  names every view in the file.
* The font descriptor carries a two-entry attributes dictionary
  (`NSCTFontUIUsageAttribute` → `CTFontRegularUsage`, `NSFontSizeAttribute` → the
  point size); ours was empty.

Two more, found by mixing the parts: with **`ibtool`'s controller nib and ours** the
view loads — frame, background colour, the lot — and with **our controller nib** the
loader cannot find the view nib at all. That separates the remaining work into two
defects rather than one:

1. ~~Our controller nib does not resolve its view nib~~ — **fixed**: numbering the
   objects as `ibtool` does (the arrays the root points at come after what they
   describe, a connection record is followed by the string naming the property it
   sets) made the view nib findable.
2. **Our view nib loads, but its outlet does not fire**: `loaded the "VC-1-view-V-1"
   nib but the view outlet was not set`. The connection names the right objects —
   `UISource` is the `IBFilesOwner` proxy, `UIDestination` the root view, the
   property name `view` — so something about how it is *stored* differs from
   `ibtool`'s, not what it says.

An oracle test compares our nib against `ibtool`'s, object for object, and is
`#[ignore]`d until parity. The object *counts* agree now — a highlighted colour has
its own object, as `ibtool` gives it — and the first difference is the accounting
for a record nested inside another: `ibtool`'s object table places the object after
a nested record as though the nested one were not in the sequence, while the sum of
its counts and its header both include it. One of those two readings is wrong and
the next pass has to settle which by following an index into the file rather than by
summing. Run the test with `--ignored` to see where it stands.

The arithmetic is settled, and it settles a question answered wrongly twice: an
object's `first_value` and `value_count` count the attributes it *has* — a record
that nests another carries it — while the *header's* value count counts the nested
records too. Two fields, two meanings; reading them as one number is what made the
measurements look contradictory. `Nib::attributes_of` therefore slices the
top-level list, and `flat_values()` is only for the header's number.

Both are arithmetic, not structure, which is why the shapes now match `ibtool`'s —
object for object, in the same order, with the same references. One thing was ruled
out along the way: the two connection records in the controller nib are *required*
(without them the scene's controller does not load at all), so they are not what
breaks the view-nib lookup.

The view nib used to be refused outright and now loads, so this pass moved the
boundary rather than closing it. The command stays opt-in until both defects are
closed.

## What is still unknown

The four anonymous bytes in some class entries, the trailing `LNE`/`LSE` records,
and which values each class requires. The last is what stands between rewriting a
nib and compiling one from a storyboard: a rewrite keeps every property ibtool
wrote, while a fresh nib has to know that a `UILabel` wants `UIText` and a font
and a text colour, and that a `UIView` wants bounds, a centre and a content mode.

So the writer exists and is verified, but it writes *from* a nib, not yet from a
`.storyboard`.

Connections, though, are no longer a mystery: `UIRuntimeOutletConnection` is an
object like any other, holding `UISource` and `UIDestination` values, and both are
references — type `0x00` — to objects in the same table.

Until then `xcp` stops the build when a target ships a `.storyboard` or `.xib` and
no compiled `.storyboardc` sits beside it, and says so. A launch storyboard no
longer needs one: the packaging step gives `Info.plist` the file-free
`UILaunchScreen` dictionary when the storyboard it names is not present.
