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

The `.nib` files are **not** keyed-archive plists. Each begins with `NIBArchive`
ten bytes of magic, a `u32` version, and then a fixed header. For the controller
nib above (911 bytes in total) the header reads:

| offset | value | what it appears to be |
|---|---|---|
| `0x0a` | `1` | version |
| `0x0e` | `10` | objects |
| `0x12` | `19` | keys |
| `0x16` | `50` | where the object records start (= the header's own length) |
| `0x1a` | `19` | keys, again |
| `0x1e` | `107` | where the key table starts |
| `0x22` | `43` | values |
| `0x26` | `476` | where the value table starts |
| `0x2a` | `7` | classes |
| `0x2e` | `799` | where the class table starts |

The four sections follow each other — objects from `0x32`, then keys at `107`,
values at `476`, classes at `799` — so a writer emits them in that order and the
offsets are just running positions.

### Integers

Section contents are encoded as variable-length integers. A byte with its high bit
set **ends** a value and carries the low seven bits; the bytes before it continue
it, most significant first. So `88` is 8, and `81 88` is `1 * 128 + 8 = 136`.
The section begins `80 80 88 …`, which decodes to `0, 0, 8, …`.

### Keys

The key table is a run of length-prefixed strings, each length itself being one of
those integers. Nineteen keys, in order, for the controller nib:

```
UISource  UIClassName  UILabel  UIDestination  UINibTopLevelObjectsKey
UINibVisibleWindowsKey  NSInlinedValue  UIExternalObjectsTableForViewLoading
UIOriginalClassName  UINibEncoderEmptyKey  UINibAccessibilityConfigurationsKey
UINibKeyValuePairsKey  UINibConnectionsKey  NS.bytes  IBUINibLNEVersionKey
UINibTraitStorageListsKey  UINibObjectsKey  UIProxiedObjectIdentifier  UINibName
```

The view nib adds the property keys a view carries — `UIBounds`, `UICenter`,
`UIAutoresizingMask`, `UIContentMode`, `UISubviews`, `UISystemColorName`,
`UIText`, `UITextColor`, `UIFontPointSize`, `UILayoutGuideOwningView` and so on —
which is what nib compilation really is: the storyboard's attributes, named.

### Classes

The class table is a run of entries, `‹length› 0x80 ‹name›\0`, where the length
counts the name and its terminator: `89 80 NSObject 00` is nine. The seven classes
of the controller nib are `NSObject`, `NSArray`, `UIProxyObject`, `NSString`,
`UIClassSwapper`, `NSDictionary`, `UIRuntimeOutletConnection`; the view nib's
sixteen add `UIView`, `UILabel`, `NSMutableArray`, `UIFont`, `UIFontDescriptor`,
`NSNumber`, `UIColor`, `UILayoutGuide`, `NSColor` and `NSFont`.

Both files end with `LNE\0` (the view nib also carries `LSE\0` earlier), which
looks like a trailer rather than a table entry.

## What is still unknown

The object records themselves — the `(key, value)` pairs between `0x32` and the
key table — and the value table's encoding are not decoded yet, so nothing here
writes a nib. The strings show what a nib holds: a top-level object list, a
per-object class and property set, and connection records
(`UIRuntimeOutletConnection`, `UISource`/`UIDestination`, `UIProxiedObjectIdentifier`),
which is the shape a writer has to reproduce.

Until then `xcp` stops the build when a target ships a `.storyboard` or `.xib` and
no compiled `.storyboardc` sits beside it, and says so. A launch storyboard no
longer needs one: the packaging step gives `Info.plist` the file-free
`UILaunchScreen` dictionary when the storyboard it names is not present.
