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

The value table is a flat run of records, one per property, each beginning with a
key index and a type. Two types are already legible from the bytes:

* **a string** — `85 08 8c "IBFilesOwner"`: key 5, type 8, length 12, the bytes;
* **an integer** — `88 0a 01 00 00 00`: key 8, type 10, four bytes.

Other records have a shape of their own (`b5 00 01 a6 05`), which is where the
decode currently stops.

### Classes

The class table is a run of entries, `‹length› 0x80 ‹name›\0`, where the length
counts the name and its terminator: `89 80 NSObject 00` is nine. The controller
nib's seven are `NSObject`, `NSArray`, `UIProxyObject`, `NSString`,
`UIClassSwapper`, `NSDictionary`, `UIRuntimeOutletConnection`; the view nib's
sixteen add `UIView`, `UILabel`, `NSMutableArray`, `UIFont`, `UIFontDescriptor`,
`NSNumber`, `UIColor`, `UILayoutGuide`, `NSColor` and `NSFont`.

Both files end with `LNE\0` (the view nib also carries `LSE\0` earlier), which
looks like a trailer rather than a table entry.

## What is still unknown

The value types beyond strings and integers, and the connection records
(`UIRuntimeOutletConnection` with its `UISource`/`UIDestination` pair) — the part
that makes an outlet reach its view. Until those are decoded nothing here writes a
nib: a nib missing its connections is a nib that builds views nobody can talk to.

Until then `xcp` stops the build when a target ships a `.storyboard` or `.xib` and
no compiled `.storyboardc` sits beside it, and says so. A launch storyboard no
longer needs one: the packaging step gives `Info.plist` the file-free
`UILaunchScreen` dictionary when the storyboard it names is not present.
