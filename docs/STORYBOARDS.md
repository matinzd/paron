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

The names come from the storyboard's own identifiers. A controller's nib is
`<storyboardIdentifier>.nib`, or `<Class>-<id>.nib` when it has none; the class is the
stock one, whatever `customClass` says. A view's nib is `<owner-id>-view-<view-id>.nib`.

## The index

`Info.plist` maps the scene identifiers to nib names and names the entry point:

```
UIStoryboardVersion                    = 1
UIStoryboardDesignatedEntryPointIdentifier = UIViewController-VC-1
UIViewControllerIdentifiersToNibNames   = { UIViewController-VC-1 : UIViewController-VC-1 }
```

`UIStoryboard(name:bundle:)` reads the first and third; `instantiateInitialViewController`
reads the second, which is absent when the storyboard has no entry point. The map
lists every scene that something leads to: the entry point, the ones with a
`storyboardIdentifier`, and the ones a segue from such a scene leads to. `ibtool` leaves the others out of the build, and so does `paron`.

A document can list the files with its own fonts, in `<customFonts>`. `ibtool` puts them into
`UIAppFonts` of the partial `Info.plist` (`--output-partial-info-plist`), which becomes a part of the one
of the app. Without that name, the system does not find the font. Each file is
there once, and one that nothing uses is there too. They have the order of the document. `ibtool` has
another order, which changes nothing for the app. This happens only with
`--auto-activate-custom-fonts`, which is the setting `IBSC_COMPILER_AUTO_ACTIVATE_CUSTOM_FONTS`, or
`IBC_COMPILER_AUTO_ACTIVATE_CUSTOM_FONTS` for a xib. Both are on by default.

## Settings that are on or off

Xcode writes `YES` and `NO`. Other programs write storyboards too: Expo has `true` and `false` in
the one of its splash screen. `ibtool` reads them as `boolValue` of Foundation does. After white
space, `Y`, `y`, `T` or `t` means yes. So does a digit from 1 to 9, also after a sign and zeros, as in
`-01`. Everything else means no. In `paron`, `xml::is_yes` has this rule, and `Element::flag` uses it.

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

Section contents are encoded as variable-length integers: seven bits a byte,
**least significant first**, and the byte with its high bit set is the last. So
`88` is 8 and `0a 81` is 138. In the two nibs above every integer is below 128 and
takes one byte, which says nothing about the order of a longer one.
`fixtures/StoryboardSample/Labels.storyboard` has six labels, so its value indices
go past 127; `ibtool`'s output for it (`compiled/Labels-view.nib`) is what settles
the order.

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
| `0x01` | 2 bytes, little-endian | a number that does not fit in one byte (up to 32767) |
| `0x02` | 4 bytes, little-endian | a larger number, such as the event of a text field |
| `0x03` | 8 bytes, little-endian | a number that needs all of them, or a negative one |
| `0x04` | none | false |
| `0x05` | none | true |
| `0x06` | 4 bytes | a float or 32-bit integer (`00 00 80 3f` is 1.0) |
| `0x07` | 8 bytes | a double (`20.0`, a font size) |
| `0x08` | length, then bytes | a string, or a geometry blob (`85 08 8c "IBFilesOwner"` is key 5, type 8, twelve bytes) |
| `0x09` | none | nil |
| `0x0a` | 4 bytes, little-endian | an integer, usually an index into the object table (`88 0a 01 00 00 00` is key 8, object 1) |

Read this way, both nibs come out exactly: the controller's table consumes its 323
bytes and yields the 43 values its header claims, and the view's consumes its 711
bytes and yields 101. An earlier reading took `0x09` for a record nested in
another one. It is nil, a value like the rest, and every object's run then tiles the
table with nothing left over.

That arithmetic is what makes this a decode rather than a guess: a wrong payload
length runs off the end of the table or stops short of the class table, and a
missing type shows up as a byte where a type should be.

A colour shows what the types are for. `labelColor` in the view nib reads
`b7 00 02 b1 06 … af 06 00 00 80 3f a9 08 81 30 aa 00 04`: a small number, four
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

`paron::ib::nib` parses these files, and `fixtures/StoryboardSample/compiled/` holds what
`ibtool` produced for the sample storyboard so it is tested against the compiler
rather than against a description of it. Two details only fell out while writing
it: the header's integers are little-endian (nothing else in the file mixes
endianness), and a class entry can carry four more bytes: the index of the class to
use when the first does not exist. `UIFont` falls back to `NSFont`, and `UIColor` to
`NSColor`.

## Writing one

`Nib::write` lays a nib out again: the header with its four computed offsets, then
objects, keys, values and classes, then the trailer. Reading `ibtool`'s output and
writing it back reproduces its bytes **exactly**, which is the test that matters —
a serialiser that round-trips its own output proves nothing.

That test earned its keep twice. Type `0x08` holds bytes rather than text: colour
components and geometry arrive through it too, so a reader that decodes it as a
string corrupts them. And type `0x07` is eight bytes, a double — `20.0` in the
sample — where a first pass had assumed two.

A nib this code wrote is accepted by the system: a storyboard compiled by
`ibtool`, with its view nib rewritten to retitle the label, loads in the simulator
and draws the new text.

## What each class carries

Compiling a storyboard with a label, a button, a text field and an image, and
reading the result with `paron nib dump`, gives the properties each class is built
from. These are the tables a compiler from `.storyboard` would write:

| class | properties |
|---|---|
| `NSObject` (the root) | `UINibTopLevelObjectsKey`, `UINibObjectsKey`, `UINibConnectionsKey`, `UINibVisibleWindowsKey`, `UINibAccessibilityConfigurationsKey`, `UINibTraitStorageListsKey`, `UINibKeyValuePairsKey`, `IBUINibLNEVersionKey` |
| `UIView` | `UIBounds`, `UICenter`, `UISubviews`, `UIBackgroundColor`, `UIDeepDrawRect`, `UIOpaque`, `UIAutoresizeSubviews`, `UIAutoresizingMask`, `UIViewSemanticContentAttribute`, `UIViewLargeContentStoredProperties` |
| `UILabel` | the view set minus background, plus `UIText`, `UITextColor`, `UIHighlightedColor`, `UIFont`, `UITextAlignment`, `UIBaselineAdjustment`, `UIShadowOffset`, `UIAdjustsFontSizeToFit`, `UIDisableUpdateTextColorOnTraitCollectionChange` |
| `UIButton` | `UIBounds`, `UICenter`, `UIAutoresizingMask`, `UIFont`, `UIButtonType`, `UIButtonStatefulContent`, `UIButtonConfiguration`, `UIAdjustsImageWhenHighlighted`, `UIAdjustsImageWhenDisabled` |
| `UIButtonContent` | `UITitle`, `UIImage`, `UIImageSymbolConfiguration`, `UIBackgroundImage`, `UITitleColor`, `UIShadowColor` |
| `UIImageNibPlaceholder` | `UIImageWidth`, `UIImageHeight`, `UIResourceName`, `UISystemSymbolResourceName`, `UISymbolImageConfiguration`, `UIResourceCatalogName` |
| `UITextField` | `UIBounds`, `UICenter`, `UIFont`, `UITextAlignment`, `UITextColor`, `UIPlaceholder`, `UIBorderStyle`, `UIMinimumFontSize`, `UIContentHorizontalAlignment`, `UIClearButtonOffset`, `UIRoundedRectBackgroundCornerRadius`, `UIAdjustsFontSizeToFit`, `UIDisableTextColorUpdateOnTraitCollectionChange` |
| `UIFont` | `UIFontName`, `UIFontPointSize`, `NSSize`, `UIFontTraits`, `UIFontDescriptor`, `UISystemFont`, `UIFontTextStyleForScaling`, `UIFontMaximumPointSizeAfterScaling`, `UIFontPointSizeForScaling` |
| `UIColor` | `UISystemColorName`, or `NSColorSpace`, `UIColorComponentCount`, `UIAlpha`, `UIWhite`/`NSWhite` |
| `UIRuntimeOutletConnection` | `UISource`, `UIDestination` |

Two things are worth noticing in that table. Geometry arrives as a `0x08` blob
beginning with the single byte `07`, followed by doubles — the same marker a `0x07`
value would carry, so `UIBounds` is a *typed* blob rather than a plain one. And a connection's
`UISource` and `UIDestination` are references, which is what makes an outlet reach
its view.

## Compiling one

`paron storyboard compile -in File.storyboard -out File.storyboardc
[-minimum-deployment-target 16.0]` reads the XML
and writes a catalogue: an `Info.plist` naming the entry point, a controller nib
per scene, and a view nib. The object graphs mirror what `ibtool` writes — the
loader proxies, the class swapper naming the view nib, the two connection records
a scene needs, and every view with its bounds, centre, subviews and attributes.

**It works** for a simple screen. A storyboard with a view controller, a view and
labels, buttons, text fields or image views compiles into a catalogue that the simulator loads and
draws: the label's text, its frame, the view's background. `paron` compiles a
`.storyboard` resource during packaging, so an app whose screen comes from Interface
Builder builds with no Mac involved.

Getting the last defects out took the oracle test this note kept pointing at — our
nib against `ibtool`'s, object for object — and it settled something that had been
read backwards:

* a label's **highlighted colour** is its own object even when it is the same colour
  as the text, and the objects the root points at are numbered *after* the objects
  they describe, with a connection record followed by the string naming its property.

Numbers alone had misled twice; following an index into the file settled it in one
step.

The tests compare value for value: an object's class, every attribute, its order and
its exact value, and the order of the objects themselves. Comparing only the classes
and the types, as an earlier version did, hid wrong autoresizing masks and lost
colours.

## The order of the objects

`ibtool` numbers objects depth first: an object, then what its first attribute
refers to, then the next. Equal strings, numbers, colours and fonts are one object.
Arrays are not shared.

The root's `UINibObjectsKey` array lists the objects level by level: the proxies and the
view, then what the view holds, then what each of those holds. A view holds an empty
`UILayoutGuide` (for a scene's view, or a view that declares a safe area), its
constraints and its subviews. A constraint holds the views it relates, so one that is
further in is in the list before the others at its level, if a constraint further out relates it.
In a xib, the content view of a cell comes before the empty guide. A table cell lists its content
view, the second text, the empty guide, the image and the text, and then its own constraints.

## Constraints

A constraint is an `NSLayoutConstraint` in the `UIViewAutolayoutConstraints` array
of the view that holds it:

| property | when | value |
|---|---|---|
| `NSFirstItem`, `NSSecondItem` | second only if there is one | the view or layout guide; the holder when `firstItem` is absent |
| `NSFirstAttributeV2`, `NSSecondAttributeV2` | always | the `NSLayoutAttribute` number |
| `NSFirstAttribute`, `NSSecondAttribute` | always | the same, with a margin attribute replaced by its plain one |
| `NSRelation` | not equal | -1 or 1 |
| `NSMultiplier` | not 1 | a double, rounded to single precision; `16:9` and `1/3` are ratios, `50%` is a half |
| `NSSymbolicConstant` | `symbolic="YES"` | `NSSpace` |
| `NSConstantV2` | not 0 | the constant |
| `NSConstant` | not 0 | the constant, moved by the margin of the view for each margin attribute: 8 if the document gives none, and 0 for a stack view |
| `NSPriority` | not 1000 | the priority |
| `NSLayoutIdentifier` | `identifier` | a string |

* A constraint with `placeholder="YES"` is left out.
* A constraint with a class of the app is a `UIClassSwapper` for an `NSLayoutConstraint`.
* **The view that holds it** is not always the one that has it in the document. A constraint stays
  if it relates the view that has it. Otherwise, if one of its two views is the other one or is
  around it, that view gets it. In all other cases it stays too. So a constraint that a table cell
  has for its content view goes to the content view. The size classes of the old view do not count
  for a constraint that moved.
* **The order** in one view comes from what the constraints say, not from the document:
  1. the ones that relate only the view itself;
  2. the others by the first item that is not the view itself. Of two such views the one comes
     first that is nearer to the corner of the nearest view around both, in the frames
     [of the nib](#where-the-views-are). A layout guide has the distance 0, except the bottom guide
     of a controller, which is at the bottom of its view. For equal distances the identifier decides.
     A view that [the size class](#size-classes) leaves out is in no view. To compare it with a view
     outside it, `ibtool` measures from the origin and the bottom of the outermost view of each;
  3. a constraint between a view that the size class leaves out and a view that is in no other
     view, then one between it and a view inside the holder (the one whose second view is deeper
     comes first), and then one between it and a holder that is in a view itself. After these come
     two views that are inside different views, where neither is around the other: again the one
     whose second view is deeper comes first. Then a centre, the view itself or a size, two views in
     the same view, and two views with the same width or height;
  4. the first attribute and then the second, from `centerX` to `leading`, `width`, from `centerY`
     to `baseline`, `height`;
  5. the lowest priority, and then "at most", "at least" and "equal".

  This gives the order of `ibtool` for 98% of the 7200 views with constraints in the storyboards of
  56 open source apps. Most of the others have constraints that are equal in all of this. `ibtool` has a
  rule for them too, and `paron` keeps the order of the document. It has no effect on the layout, so
  most tests compare the constraints as a set.
* A view's safe area is a `UILayoutGuide` with four constraints of its own. It is
  written only when a constraint uses it, and `UIViewLayoutGuides` lists it only when
  that constraint belongs to the same view.
* A view's keyboard layout guide is a `UILayoutGuide` with the identifier
  `UIViewKeyboardLayoutGuide`, and has no constraints of its own. The empty guide for it in the list
  of the nib's objects is a `UIKeyboardLayoutGuide`. The empty guides of one view have this order:
  content, frame, keyboard, safe area. `ibtool` leaves out
  `followsUndockedKeyboard`, so `paron` gives a warning for it. In the simulator with iOS 27.2 the
  guide of the nib is not the one that `keyboardLayoutGuide` of the view gives, and it stays empty.
  So a view with a constraint to it does not follow the keyboard, also with the nib of `ibtool`.
* `UIViewDoesNotTranslateAutoresizingMaskIntoConstraints` is written when the
  document says so **and** a constraint names the view (a placeholder counts). So a view
  that says so but has no constraints keeps its frame. A view with the key gets the
  autoresizing mask 36, which changes nothing, whatever the document says.

A storyboard has constraints only with `useAutolayout="YES"`. Without it, `ibtool` leaves out all of
them without a word, and `paron` gives a warning. `WithoutAutoLayout.storyboard` in the tests has
these rules:

* `translatesAutoresizingMaskIntoConstraints`, `preferredMaxLayoutWidth` and the old layout guides
  are left out too.
* A view without an `<autoresizingMask>` has the mask 40, which keeps its place between the top and
  the bottom, and not 36.
* A content view with constraints loses them, but its cell still gets the four constraints that
  `ibtool` adds for them. With the [older form](#collection-views) of the content view, the
  constraints of the cell itself stay. The ones of the views inside do not.
* `ibtool` itself crashes if constraints use `<layoutGuides>` of the document. `paron` compiles it.

A xib keeps its constraints without `useAutolayout`. But the mask of a view without an
`<autoresizingMask>` is 40 there too, and a view that constraints place keeps the mask of the
document, also for a system before iOS 17. `WithoutAutoLayout.xib` has this.

In the simulator, `Constraints.storyboard` compiled by `paron` and by `ibtool` gives the
same frames for every view, on a screen wider than the one it was drawn for.

## Controllers

A controller's nib holds the controller, listed as a `UIClassSwapper` when it is the
entry point, has a `storyboardIdentifier` or a custom class, or is made by the program
(`destinationCreationSelector`), and as an object of the stock class otherwise. A swapper adds `UIClassName` and `UIOriginalClassName`.

A Swift class goes by its mangled name, `_TtC<length><module><length><class>`. With
`customModuleProvider="target"`, or any other value that is not empty, the module is the one being
built (`ibtool --module`, `paron storyboard compile -module`), even when the document names another.

A controller with no view has no `UINibName` and no view nib.

A navigation controller's nib holds its root controller too, in `UIChildViewControllers`
and `UIViewControllers`, and its bar. The bar's width and height do not come from the
document, only its top does. The root's view still has a nib of its own, but the root
is not in `Info.plist` unless something else leads to it. The nib has a second
`UIStoryboardPlaceholder` proxy, so that each controller gets the storyboard. One without a root
has neither of the two lists.

The tint of the storyboard goes to the view of each controller, to its navigation bar and its
toolbar, and to the views in its bar buttons and its title.

### Split view controllers

`Controllers.storyboard` in the tests has what is in this part and in the next three.

* `UISplitViewControllerStyle` is 2 with a `supplementaryViewController`, else 1 with
  `allowDoubleColumnStyle`, and is not there otherwise.
* `UIChildViewControllers` has the main column, the supplementary one and the detail, whatever the
  order in the document is. `compactViewController` is `UISplitViewControllerCompactColumnVC`, and
  is not in the list.
* `UISplitViewControllerPrimaryEdge` is always there. The other settings are there if the document
  has them: the widths are doubles, and the rest are the numbers of UIKit's enumerations.

If the program makes the controllers that another one holds (`destinationCreationSelector`), the
holder has their selectors in `UIChildViewControllerSelectors`, in the order of the document.
`ibtool` stops if only some of them have one.

### Page view controllers and the ones of other frameworks

| element | class | adds |
|---|---|---|
| `pageViewController` | `UIPageViewController` | `UITransitionStyle`, `UINavigationOrientation`, `UISpineLocation`, `UIDoubleSided`, `UIPageSpacing` without its fraction |
| `imagePickerController` | `UIImagePickerController` | `UINavigationBar`, which it always has, the settings of a navigation controller, and `UIAllowsImageEditing` |
| `avPlayerViewController` | `AVPlayerViewController` | `AVShowsPlaybackControls`, `AVVideoLayerGravity` |
| `glkViewController` | `GLKViewController` | the frames for each second (1 if the document has none), and when it pauses |
| `lookAroundViewController` | `MKLookAroundViewController` | `MKNavigationEnabled`, `MKShowsRoadLabels`, `MKPointOfInterestFilter` (nil) |
| `hostingController` | `UIViewController` | nothing. Its class is one of the app |

* A page view controller without a `spineLocation` has its spine in the middle. `ibtool` stops if
  such a one is not `doubleSided`.
* The controllers of AVKit, GLKit and MapKit come before the proxies in the nib.
* Among other controllers, a hosting controller has the place of the name `UIHostingController`.
* The `sourceType` of an image picker is not in the nib. `paron` gives a warning.
* `<extendedEdge>` is `UIKeyEdgesForExtendedLayout`: 1 for the top, 2 left, 4 bottom and 8 right. All
  four together are not in the nib. `contentSizeForViewInPopover` is `UIPreferredContentSize`.

### Scenes of another storyboard

A `<viewControllerPlaceholder>` has a nib with a `UIStoryboardViewControllerPlaceholder`, which has
only its `UIStoryboardIdentifier`, its parent and a class of the app if it has one. `Info.plist` says what it stands for, in
`UIViewControllerIdentifiersToExternalStoryboardReferences`: the name of the nib, and a dictionary
with `UIReferencedStoryboardName`, `UIReferencedControllerIdentifier` and
`UIReferencedBundleIdentifier`.

### The old layout guides

Before iOS 11, a controller had a guide at the edge of the bars at its top and at its bottom. A
document has them in `<layoutGuides>`. In the nib, each is a hidden `_UILayoutGuide` at the end of
the subviews of the controller's view, with `_UIViewControllerTop` or `_UIViewControllerBottom` as
its identifier. It has three constraints that UIKit removes when it adds its own, and the view has
them before all others: the leading edges, the top or the bottom edges, and no height.
`LayoutGuides.storyboard` in the tests has all of this.

* `useSafeAreas` of the document decides what a view has that says nothing. With it, the view has a
  safe area and only the guides in the document. Without it, the view has both guides, also when
  the document has none but uses Auto Layout, and the nib has no empty guide for the safe area. A view that declares a
  safe area itself is as with `useSafeAreas`.
* A document that says that it is for a system before iOS 17 has both guides also with a safe area.
  Its `<deployment>` has a `version` below `0x1100`, or 4352. `0x0900` is iOS 9.
* Only a plain view, a scroll view and a stack view have them. A table as the view of a controller
  has none.
* `ibtool` refuses an outlet to a guide.

### Tab bar controllers

A tab bar controller's nib holds its tabs, and the ones those hold, in the same way. A tab
can be a navigation controller or another tab bar controller. There is one more
`UIStoryboardPlaceholder` for each controller held. `Tabs.storyboard` in the tests has all
of these.

* The tabs are in `UIChildViewControllers`, `UICustomizableViewControllers` and
  `UIViewControllers`.
* The bar is 0 wide and 54 high, whatever the document says. Its `UIItems` are the items of
  the tabs.
* A tab without a `<tabBarItem>` gets an item with `UISpringLoaded` and the controller's
  title. It gets none if the document has no `<tabBar>`.
* `UISystemItem` is the number of `UITabBarItem.SystemItem`. `titlePositionAdjustment` is a
  string, `{horizontal, vertical}`.
* `ibtool` ignores the bar's `tintColor`, `unselectedItemTintColor` and `shadowImage`.

The segues' `viewController` outlets are sorted by the class of the template, then by the
class of the controller. The `storyboard` outlets have the controllers that hold others
before the ones with a view. With such controllers three deep, `ibtool` gives them in an
order that changes from run to run, which has no effect on the app. `paron` always gives the
same one.

### Bars and their buttons

`Bars.storyboard` and `Bars.xib` in the tests have all of this.

**Where they are.** The navigation item and the toolbar items of a controller are in the nib of the
controller, with the views and the menus in them. So are their connections. An outlet from the
view of the controller to one of them goes through a proxy, as for the controller itself. The bars
of a navigation or a tab bar controller are in its nib too. A bar that is a view is in the nib of
that view, with its items.

**A button** is a `UIBarButtonItem`.

* `UIStyle` is 1 for a button that says nothing and for `bordered`, 2 for `done`, and absent for
  `plain`. `UISystemItem` is the number of `UIBarButtonItem.SystemItem`, with `UIIsSystemItem`.
* An action is a `UIRuntimeEventConnection` without `UIEventMask`, which sets the target and the
  action of the button. A segue is the action `perform:` of its template.
* A view in a bar keeps the frame it has in the document.
* A command of a menu there has no property list if the document has none, and one without an
  action has the action `.unimplementedUICommandAction-` with its id.

**The items** of a navigation bar are in `UILeftBarButtonItems` and `UIRightBarButtonItems`, and the
first one of each also in `UILeftBarButtonItem` and `UIRightBarButtonItem`. The groups in the center
are in `UICenterItemGroups`. A group that the user can move or remove needs an identifier. `ibtool`
makes up another one each time for a group without its own; `paron` takes the id in the document,
so that the nib is always the same.

**The appearances** of iOS 13, such as `standardAppearance`, are in the nib twice: the one that the
bar uses, and a copy in `UINibObjectsKey`. `ibtool` keeps the text attributes and the offset of the
titles and drops the rest ([`LIMITATIONS.md`](LIMITATIONS.md)). A toolbar or a tab bar with any
other appearance also gets a stock standard one.

**The bar of a controller** is 54 high. A navigation bar and a tab bar are 0 wide. The navigation
bar has the mask 2, a tab bar and a toolbar without a mask of its own have 10. A toolbar whose frame
is all zeros is 1000 wide.

**The order of the outlets** in the nib of a controller: the ones of controllers first, by name,
and then all others by name, with `sceneViewController` and the `viewController` of each segue
among them. But all outlets of a controller are before those of the ones it holds. When the two
rules contradict each other, `ibtool` gives a different order from one time to the next.

### Objects beside a controller or a view

A scene can have objects beside its controller, and a xib more than one at its top: views, gesture
recognizers, objects of the program (`<customObject>`), and buttons and items of bars.
`Objects.storyboard` and `Objects.xib` in the tests have all of this.

* In a storyboard they are in the nib of the controller. Its
  `UITopLevelObjectsToKeepAliveFromStoryboard` lists them. The view's nib refers to them as to a
  button of a bar, from outside.
* The objects and the controller at the top of the nib are sorted by the name of their stock
  class. Those of one class are in the opposite order of the document. With a navigation or a tab bar
  controller, the ones of the scenes inside are there too.
* A view beside a controller keeps its frame, has the tint of the storyboard, and has an empty guide
  for its safe area, also when the document declares none.
* What changes with the size class in such a view is in the nib twice: in a list for the view, and
  in the one of the controller. A navigation controller has it once more, after what changes in its
  own bars and before what changes in the controllers inside.
* A view in a button or an item of a bar beside a controller has a list of its own, as if it were at
  the top. The views of one navigation item have the order title, center, left, right in the lists,
  and left, title, center, right for connections and accessibility.
* The accessibility settings of everything beside a controller come before the ones of its own bars,
  and so do the connections. In a controller that is in the nib of another one, the views inside such
  a view are not the other way round.
* The size of such a view does not come from its frame if the view has a constraint for its own width
  or height. A constraint that Interface Builder removes counts too.
* A cell that a program asks for has its own nib, also in a table or a collection view beside the
  controller. The nib that holds the table passes what the cell refers to.
* In a xib the objects are where the document has them, among the placeholders.
* A controller in a xib has the same settings as in a storyboard, and its view is in the same nib, as
  `UIView`. The outlets of the controllers come before all others. `Controllers.xib` in the tests
  has some.
* A controller with a `nibName` gets a `UINibName`. In a storyboard, its own view wins.
* An object of the program is a `UICustomObject`, or a `UIClassSwapper` if it has a class. The class
  `NSObject` counts as none.

### Gesture recognizers

`Gestures.storyboard` and `Gestures.xib` in the tests have all of this. A recognizer is an object beside the controller or the view, and a view names it in
the collection `gestureRecognizers`.

* A tap and a long press keep their numbers of taps and touches in a `UITapRecognizer`.
* `requiresExclusiveTouchType` in the nib follows `delaysTouchesEnded` in a storyboard, and is always
  true in a xib. `ibtool` does not look at the setting with its own name, so `paron` gives a warning
  for it.
* An action has no `UIEventMask`, and a segue is the action `perform:` of its template.

If one view has recognizers of several classes, or several views of a xib share one, the order in
which `ibtool` numbers them can change with the identifiers of the connections. `paron` does not
follow that. The app gets the same recognizers with the same actions.

## Table views

A table can be the view of a controller. Its nib then has no empty layout guide for the
scene's view. `Tables.storyboard` in the tests has what is below.

* `UITableViewStyle` is 0, 1 or 2 for plain, grouped and inset grouped. The styles of the
  separator are the same for each, except in [an old document](#the-version-of-a-document).
* A table without a background colour gets `systemGroupedBackgroundColor`, unless it is
  plain. For a plain table, white and `systemBackgroundColor` become
  `tableBackgroundColor`. A colour without a name that is as a float the same as
  `systemGroupedBackgroundColor` gets this name in a grouped table, but not in an inset grouped one.
* The place of the header and the footer does not come from the document. The header is as
  wide as the table. The footer comes after it and, in a grouped table, after one section
  footer. Without a header a grouped table starts with 35 points.

**Prototype cells.** Each is a whole nib, as the `archiveData` of a `UINib`.
`UITableViewCellPrototypeNibs` has them by reuse identifier.
`UITableViewCellPrototypeNibExternalObjects` has, by the same identifiers, what each refers to
outside itself: its own `UpstreamPlaceholder-1` and up, and the table nib's proxy for each. Every
cell has an entry there, also an empty one. The nib of a cell holds the cell's connections, and the
segue from the cell itself is its `selectionSegueTemplate` or `accessoryActionSegueTemplate` outlet.
An outlet of a cell can go to the table, to its header, or to a view beside the controller. `ibtool`
refuses one to another prototype cell or to a layout guide. The numbers follow the order of the
cell's own connections.

A cell without a reuse identifier has no entry, but the table's nib still has a proxy for what its
connections go to. A `tableViewCell` can also be the `tableHeaderView` or the `tableFooterView`. If the
table has no prototype cells, `ibtool` takes it for one: the table then has no such header or footer.
If the table has some, it does the same only with an odd number of cells around the table. A cell
counts there if it is a prototype, a static cell, or a cell, a header or a footer of a collection
view, but not if it is an ordinary header or subview. A view beside the controller counts as in one
cell.

**Cells inside a cell.** A table or a collection view inside a cell, also a static one, has the nibs
of its own cells in the same way, so a nib can be several levels deep. Each nib passes on what the
nibs inside it refer to: an outlet from an inner cell to the controller goes through a placeholder in
each nib around it.

**Static cells.** The table's nib also has a `UITableViewDataSource`, which the outlet
`staticDataSource` gives to the controller. It has a `UITableViewSection` for each section,
and that has a `UITableViewRow` for each cell with the cell's height.

**Cells.** A cell holds a `UITableViewCellContentView` (its fallback class is `UIView`) and a
`_UITableViewCellSeparatorView`. The labels of a cell style have the class
`UITableViewLabel`. They and the image of the style come before the other views in the content view,
also when the document has them later, so a switch is above the text and gets its touches.

**A cell with a content configuration** has the style "Automatic" in Interface Builder, and a
`<listContentConfiguration>` in the document. A static cell, or a cell at the top of a xib, then has
a `UIListContentView` in place of its content view. `UIContentView` and
`UIContentConfigurationView` of the cell are both that view, and `UIContentConfigurationIdentifier`
is `UIListContentConfiguration`. For a prototype cell and for a cell of a collection view, `ibtool`
leaves the configuration out without a message, and `paron` gives a warning.

The view has the whole size of the cell, and a `UIListContentConfiguration` with the texts and with
every value of its style. The number of the style is `defaultStyle`:

| `style` | Number | Margins: top, leading, bottom, trailing | Look |
| --- | --- | --- | --- |
| `cell`, or none | 0 | 11, 16, 11, 8 | second text in `caption1` |
| `subtitleCell` | 1 | 4, 16, 4, 8 | the same |
| `valueCell` | 2 | 11, 16, 11, 8 | second text in `body`, in the secondary colour, as in all below |
| `plainHeader`, `plainFooter` | 3, 4 | 4, 8, 4, 8 | text in the secondary colour, no minimum height |
| `groupedHeader` | 5 | 17, 8, 6, 8 | the same, and the text in capitals |
| `groupedFooter` | 6 | 6, 8, 12, 8 | as `plainHeader` |
| `sidebarCell`, `accompaniedSidebarCell` | 7, 10 | 11, 8, 11, 8 | one line that can get smaller, to 0.9 |
| `sidebarSubtitleCell`, `accompaniedSidebarSubtitleCell` | 8, 11 | 4, 8, 4, 8 | the same |
| `sidebarHeader` | 9 | 11, 8, 11, 8 | the same, with the text in the secondary colour |

* Every `hasCustomized-…` is false, except for the paddings and for
  `prefersSideBySideTextAndSecondaryText`. Their values are 0 and false in every style, and the
  document can give others: `imageToTextPadding`, `textToSecondaryTextHorizontalPadding`,
  `textToSecondaryTextVerticalPadding` and `prefersSideBySideTextAndSecondaryText`. `ibtool` ignores
  every other attribute, also an image, and `paron` gives a warning.
* `ibtool` keeps the segues, connections and accessibility settings of the views in the content view,
  but not the views. `paron` refuses these, because the app could not reach them.
* The line under such a cell starts at the leading margin of the style, or at the directional margin
  of the cell if that is larger. With an inset for the line, it starts 8 points after that inset, as
  in every cell.
* Two texts of one configuration share their font if it is the same, except in `sidebarHeader`. Two
  configurations never do.
* `Rows.storyboard` in the tests has a cell in each style.

`ibtool` ignores some settings of the document: for a table the content inset and the
vertical scroll indicator, and for a cell the accessory while editing and the indentation
while editing.

## Collection views

A collection view can be the view of a controller too. `Collections.storyboard` and
`CollectionCell.xib` in the tests have what is below.

* **The layout** is an object of its own, `UICollectionLayout`, and outlets can go to it.
  `ibtool` writes only what is not the normal value of UIKit. A line spacing or item spacing
  that the document does not have counts as 0, not as 10. A layout that is not a flow layout
  has only its class.
* **The estimated size** of the cells is a runtime attribute, `estimatedItemSize`. With
  `automaticEstimatedItemSize`, both sides are the largest `double`.
* White and `systemBackgroundColor` as the background become `systemBackgroundColor`.
* **Cells, headers and footers** are whole nibs by reuse identifier, like the cells of a table,
  in `UICollectionViewCellNibDict` and `UICollectionViewSupplementaryViewNibDict`. The name of a
  header or a footer starts with its kind: `UICollectionElementKindSectionHeader/` or
  `UICollectionElementKindSectionFooter/`.
* **A header or a footer without a reuse identifier** is left out, and `ibtool` can remove its size
  from the layout too. It goes through the cells, the header and the footer until one has an
  identifier, or the other way round with an odd number of [cells around](#table-views).
* **The content view** has two forms. In the newer one, `<collectionViewCellContentView>`, it is
  a view like others. In the older one it is a `<view>` without an identifier, and the
  constraints and the safe area are in the cell. `ibtool` moves these to the content view, and
  takes only the frame, the resizing mask and the views from the `<view>`. What the cell says of
  the views and the constraints for a [size class](#size-classes) is about the content view too. In
  the nib it is a change of the cell, and what the views inside change comes before it.
  `VariedCells.storyboard` in the tests has such cells.
* A content view with constraints gets four more, with the identifier `UIIBSystemGenerated`,
  which give it the size of the cell. In a xib for iOS 17 and later it always gets them.

`ibtool` ignores some settings of the document: whether cells can be selected, edited or
focused, headers and footers that stay on the screen, and the own size of a cell.

**Background views.** A `<view key="backgroundView">` of a collection view is its only entry in
`UISubviews`, and `UIBackgroundView` too. It never has
`UIViewDoesNotTranslateAutoresizingMaskIntoConstraints`, whatever the document says. For iOS 16 it
keeps its size when the collection view gets another one. Its segues come before the ones of the
cells. In a table, a cell, or a header or footer of a collection view, `ibtool` leaves a view with
such a key out without a message, and `paron` gives a warning. There an outlet named
`backgroundView` or `selectedBackgroundView` sets it, to a view beside the controller.
`Backgrounds.storyboard` in the tests has both.

## Outlets and actions of a scene

The connections of a scene are in the view's nib, but the controller is not. So the
view's nib has a proxy named `UpstreamPlaceholder-1` after its first responder, and the
controller's `UIExternalObjectsTableForViewLoading` dictionary maps that name to the
controller. The connections refer to the proxy. They are listed in this order:

1. In the nib of a table view controller with static cells, `staticDataSource`.
2. `UIRuntimeOutletCollectionConnection`: the objects are one `NSMutableArray`, and
   `runtimeCollectionClassName` is `NSArray` unless the document says otherwise. Those of
   one object are in the order of the document, by the first object in each. But what is
   outside the nib comes after what is in it, and for a cell, the controller comes after the
   views around the cell. Collections of different objects go by property. When the two rules
   contradict each other, `ibtool` gives a different order from one time to the next, and
   Paron always gives the same one.
3. `UIRuntimeOutletConnection`, by property. The one that sets `view` is among them.
4. `UIRuntimeEventConnection`, by event and then by selector. `UIEventMask` is the
   `UIControl.Event` bit.

Connections that are equal in all of that go by the class of the object they start from,
and then of the one they lead to: constraints, what is outside the nib, and then views by
the name of their stock class. A container view counts as `UIContainerView`.

The rest go by the view they start from: the views one view holds, together and in the document's
order, and then what each of those holds, the last of them first. Inside a cell, the views one view
holds are in the opposite order, and in a cell inside that cell in the document's order again. The
cells count as for [the header of a table](#table-views). Accessibility settings are in that order
too. In a xib, both are in the document's order. The segues that views trigger
(`UpstreamPlaceholder-2` and up) go level by level instead. The other objects outside the nib are
numbered in that order too, but with what each view holds the other way round. Here a table or a
collection view also holds its prototype cells, and everything in them goes the same way. The nib
of a cell counts what is outside it like that too, in the direction of its own views. The
dictionary is sorted by name as text, so `UpstreamPlaceholder-10` comes before
`UpstreamPlaceholder-2`. `Order.storyboard` in the tests has all of these.

In the simulator, `Scenes.storyboard` compiled by `paron` and by `ibtool` gives the same
result: the outlets are set, the actions reach the controller, and
`instantiateViewController(withIdentifier:)` finds each scene.

## Segues

A segue is a template in the `UIStoryboardSegueTemplates` array of the controller it
starts from: the ones the controller performs itself, then the ones its views trigger.
`UIDestinationViewControllerIdentifier` is the name of the destination's nib, and an
outlet named `viewController` connects the template to its controller. Those outlets are
sorted by the class of the template, and are otherwise in the reverse order.

| kind | class | adds |
|---|---|---|
| `show`, `showDetail` | `UIStoryboardShowSegueTemplate` | `UIActionName`, the method that shows it |
| `presentation` | `UIStoryboardPresentationSegueTemplate` | the presentation and transition styles, `UIAnimates` if `NO` |
| `custom` | `UIStoryboardSegueTemplate` | `UISegueClassName` |
| `embed` | `UIStoryboardEmbedSegueTemplate` | `UIPerformOnViewLoad` |
| `unwind` | `UIStoryboardUnwindSegueTemplate` | `UIAction`; the destination is nil |
| `popoverPresentation` | `UIStoryboardPopoverPresentationSegueTemplate` | `UIPermittedArrowDirections` |
| `push`, `modal` | `UIStoryboardPushSegueTemplate`, `UIStoryboardModalSegueTemplate` | |

A segue that a view triggers is one more `UpstreamPlaceholder` of the view's nib, after
the controller if that is one. A button (`touchUpInside`) or a text field
(`editingDidEnd`) sends it `perform:`, and a container view is its `containerView`
outlet.

What a popover points at is an outlet of the template, `anchorView` or `anchorBarButtonItem`. The
one to a view is in the nib of the view. A document with neither stops `ibtool`. The views that
still get touches beside a popover (`popoverPassthroughViews`) are not in the nib: `ibtool` drops
them without a message, and `paron` gives a warning. A segue of kind `popover`, from before iOS 8,
is refused, because `ibtool` compiles it to one that pushes.

**A preview** (peek and pop) is two more segues inside a segue, `commit` and `preview`. Each can take
its settings from the one before it (`inheritsFrom`), without `animates`.

* The controller has the templates in `UIStoryboardCommitSegueTemplates` and
  `UIStoryboardPreviewSegueTemplates`. A preview is a `UIStoryboardPreviewingSegueTemplate`, with only
  an identifier and a destination.
* `UIStoryboardPreviewingRegistrants` has an object for each view that a finger can press, its
  `sourceView`. For the cells of a table or a collection view, and for what is in them, that is the
  table or the collection view.
* The view has a `UIStoryboardPreviewingSegueTemplateStorage` with the outlets `commitTemplate`,
  `previewTemplate` and `sender`, as `UIViewPreviewingSegueTemplateStorage`, or
  `UIAccessoryActionPreviewingSegueTemplateStorage` for the accessory of a cell.
* `previewing.rs` has the order of all this. `Previews.storyboard` in the tests has the cases.
* `ibtool` stops for a commit without a preview or the opposite, for a preview with a kind of its own,
  for a segue of a bar button, a gesture recognizer or a controller, and for a list inside a cell that
  is reused, because the controller can't see that list. `paron` refuses these. It also refuses two
  segues with a preview on one view, because `ibtool` keeps only one of them.

In the simulator, `Segues.storyboard` compiled by `paron` and by `ibtool` gives the same
result for each kind but `push` and `modal`, which iOS 8 replaced: the same screens
appear, and `prepare(for:sender:)` and the unwind action get the same calls.

## Settings of a view

`Settings.storyboard` in the tests sets each of these. The order of the keys is
`ibtool`'s.

**Fonts.** The system font names a face and what the system calls its use. The options
of its descriptor are `0x80008404`.

| weight or type | face | use | `UIFontTraits` |
|---|---|---|---|
| `ultraLight` | `.SFUI-Ultralight` | `CTFontUltraLightUsage` | 16 |
| `thin` | `.SFUI-Thin` | `CTFontThinUsage` | 4 |
| `light` | `.SFUI-Light` | `CTFontLightUsage` | 8 |
| `regular` | `.SFUI-Regular` | `CTFontRegularUsage` | 0 |
| `medium` | `.SFUI-Medium` | `CTFontMediumUsage` | 0 |
| `semibold` | `.SFUI-Semibold` | `CTFontDemiUsage` | 2 |
| `bold`, `boldSystem` | `.SFUI-Bold` | `CTFontEmphasizedUsage`, and `CTFontBoldUsage` as the override | 2 |
| `heavy` | `.SFUI-Heavy` | `CTFontHeavyUsage` | 2 |
| `black` | `.SFUI-Black` | `CTFontBlackUsage` | 2 |
| `italicSystem` | `.SFUI-RegularItalic` | `CTFontObliqueUsage` | 1 |

A label that can shrink its text by a factor has the smallest size in quarters of a point.

* A text style has `UIIBTextStyle` in place of the descriptor and a point size of 0.
  `NSSize` is its size at the smallest setting.
* A text style that does not exist, such as `UICTFontTextStyleSubheadline`, gives the text of a view
  a font without a name and a size, and the build prints a warning. `Missing.storyboard` in the
  tests has one. In the configuration of a symbol or a cell, such a style stops the build.
* `.AppleSystemUIFont` is the system font in its regular weight.
* A font with a name has a descriptor with that name and its size, which is 0 if the document gives
  none. For a font of iOS, the options of the descriptor are `0x80000000`, `UIFontTraits` is 1 for
  italic plus 2 for bold, and it has the three keys for scaling. `ibtool` does not know the other
  fonts, such as the ones of the program: the options and the traits are 0, and the keys for scaling
  are not there.
* `ib/system_fonts.txt` has the fonts of iOS that `ibtool` of Xcode 27.2 knows, with their traits.
  `STHeitiSC-Light` becomes `PingFangSC-Light`. `Fonts.storyboard` in the tests has all of them.
* In attributed text, `ibtool` asks the Mac that runs it for the font. If the Mac does not have it,
  the nib has the system font. `paron` keeps the name, as `ibtool` does on a Mac with that font.
* In attributed text, a name that starts with a point is the system font. `ibtool` takes the weight
  from names such as `.AppleSystemUIFontBold` and `.AppleSystemUIFontDemi`, but not the slant. For
  every other name, `.SFUI-Bold` too, the weight is regular. The ones that start with
  `.AppleSystemUIFontMonospaced` or `.AppleSystemUIFontCompact` keep their name, and
  `.LucidaGrandeUI` is `LucidaGrande`.
* An element that asks for no font gets 17 points, and a text field 12. For a button, see
  [the version of the document](#the-version-of-a-document).
* A label wants a minimum font size and a minimum scale. The document gives one, and the
  other follows from the font's size. The scale wins if there are both.

**Images** are a `UIImageNibPlaceholder`: the name, and the same name again as
`UISystemSymbolResourceName` when the element says `catalog="system"`. The loader finds the
image by that name and takes the size from it. `ibtool` writes a size of 1 by 1, and 0 by 0
for a symbol. Equal images are one object. An image that is only in the document, as in
some old ones, gets the name `_IBBrokenImage_`, and Paron gives a warning. A
`<preferredSymbolConfiguration>` without a scale, a weight and a type is not in the nib. One with
`configurationType="font"` takes the size of its font, and the weight when it is a font of the
system. A font without a size gives 12 when it is the system font or the bold one, and else nothing.
For a font with a name, also a bold one, the weight is regular. These settings of an
`<imageReference>` count only for a symbol of the system:

* `symbolScale` is `UISymbolScale` in the `UIImageSymbolConfiguration` of the image, and
  `variableValue` is `UIImageVariableValue`.
* `renderingMode` is `UIRenderingMode` 1 for `original` and 2 for `template`. With
  `hierarchical`, the `<hierarchicalColors>` are `UIHierarchicalColors` in the configuration.
  `ibtool` ignores that mode without colours, and every other mode.

**Buttons.** `UIButtonStatefulContent` maps the number of a state (normal 0, highlighted 1,
disabled 2, selected 4, focused 8) to a `UIButtonContent`, which has only what the document
sets. A button that says nothing about any state has no such key. The info, contact and close
buttons draw a symbol, so they have neither content nor a font.

**Runtime attributes** are the `UINibKeyValuePairsKey` array of the root: a
`UINibKeyValuePair` for each, with `UIObject`, `UIValue` and `UIKeyPath`. The ones of a
controller are in the controller's nib. They are sorted by the position of the object in
`UINibObjectsKey`, counted from one and compared as text: 10 comes before 2. A view or a constraint
that is not there because of [the size class](#size-classes) counts after the others at its level.
Inside such a view, `ibtool` can have another number, and `paron` does not follow that. It only
decides which of two objects gets its attributes first.

**Text** with a line break or a space at its end is not an attribute but a `<string>` child,
sometimes in base64 (`base64-UTF8="YES"`), without the `=` at its end: with one, `ibtool` finds no
text. It changes some characters:

* A child with only spaces and line breaks is an empty text. An attribute or base64 keeps them.
* `\r\n` and `\r` become `\n`, but not in an attribute or base64 with only spaces and line breaks.
  A byte order mark at the start goes away.
* The title of a navigation item loses the spaces around it, and a title of only spaces gets “ and ”
  around it. Such a title is not translated.
* The `<mutableString>` of a runtime attribute is an `NSMutableString` only with a line break, a
  tab or another control character in it.

**Accessibility** settings are the `UINibAccessibilityConfigurationsKey` array of the root,
in the order connections take the views in. The key for the object is `UIAccessibileObject`,
spelled that way. `ibtool` leaves out the value and the language.

A `tintColor` that is the system colour `tintColor` is the default, and `ibtool` leaves it
out. It also ignores `tintAdjustmentMode`, `largeContentTitle`, a font's `design`, an
image reference's `renderingMode`, and the `application` state of a button.

In the simulator, `Settings.storyboard` compiled by `paron` and by `ibtool` gives the same
properties for every view, and the same picture of the screen.

## The version of a document

Xcode writes the version of its Interface Builder plug-in into a document
(`<plugIn identifier="com.apple.InterfaceBuilder.IBCocoaTouchPlugin" version="22504"/>`).
`ibtool` compiles a document as the Xcode that wrote it did. A document without a version, such
as one that was written by hand, counts as the oldest.

| Before version | What is different |
|---|---|
| 57 | the normal state of a button always has a title colour and a shadow colour, both black if the document has none |
| 73 | a table of the style `grouped` has a single line as separator, whatever the document says |
| 879 | in a storyboard, a switch is 79×27. Its right side and its middle stay where they are |
| 1908 | a text field or a text view with `allowsEditingTextAttributes` has its attributed text also without `usesAttributedText` |
| 3717 | a button without a font has 17 points. Later, a system button has 15 and the others 18 |
| 6171 | the view of a xib [never gets the size of the screen](#where-the-views-are) |

Xcode 5 and later write the versions after 3000.

## Stack views, scroll views and controls

`Stacks.storyboard`, `Scrolls.storyboard`, `Controls.storyboard` and `Controls.xib` in the tests
set everything below.

**A stack view** lists what it arranges twice: as its subviews, and again as
`UIStackViewArrangedSubviews`. It places them without their frames, so with
`translatesAutoresizingMaskIntoConstraints="NO"` they are written like views that constraints
place. The standard spacing is the smallest positive `Float`, by which UIKit knows it. A stack
view without margins of its own has margins of 0.

**A scroll view** can declare two layout guides: `contentLayoutGuide` is a
`_UIScrollViewLayoutGuide`, and `frameLayoutGuide` a `UILayoutGuide`. Each has constraints that
pin it to the view, like the safe area. `ibtool` writes no content size, offset or inset.

**A switch** has its frame a second time, as the runtime attribute `frame`, which the loader sets
after everything else.

**A progress view** is at least 4 points high. One with the style `bar` is then one point less
high.

**A page control** starts on a page that it has: the last one if the document says a later one.
A stepper without a maximum goes to 0, because Xcode leaves out the 0 and not the stock 100.

**Hidden activity indicators.** One that does not move is hidden if `hidesWhenStopped` is set,
whatever its `hidden` says. One that moves is hidden only if the document says so.

**The hugging priorities** of an activity indicator, a page control, a picker, a stepper, a
switch, a timer with wheels and the buttons that draw a symbol are 750 when nothing is set. A
progress view, a segmented control and a slider have 250 and 750, and all other views 250. `ibtool` writes a priority that differs from these.

**A segue** from a control is performed for `valueChanged`, and one from a button for
`touchUpInside`. `ibtool` ends without a message for a segue from a view that is not a control,
and for a `<control>` with views inside it. `paron` refuses both.

## Controls that pick something

`Pickers.storyboard` and `Pickers.xib` in the tests have all of this.

**A segmented control** has its segments twice: in `UISegments` in the order of the document, and in
`UISubviews` with the selected one last. Each is a `UISegment` without a width, 32 points high. Its
`UISegmentInfo` is the image, or the title if there is none. One that is off has an alpha of 0.5,
whatever its `alpha` says. A selected segment that it does not have counts as none.

**A date picker** has these keys.

| Key | Value |
| --- | --- |
| `UIPickerStyle` | 1, 2 or 3 for wheels, compact and inline |
| `UIDatePickerMode` | 0, 1 or 3 for a time, a date and a timer. One with both has no key |
| `UIDate`, `UIMinimumDate`, `UIMaximumDate` | An `NSDate`. A timer has none of them |
| `UIMinuteInterval` | Nothing for 1, and 0 without a setting or for a picker of days |
| `UICountDownDuration` | One interval of a timer in seconds. `ibtool` ignores the duration of the document |
| `UIDatePickerUseCurrentDateDuringDecoding` | False for a timer, and for one with its own date |

* `UIDate` is there only if `useCurrentDate` is `NO`.
* The wheels are 320 by 216 points, whatever the frame says. As the header of a table they are not
  as wide as the table, and the footer has the place that follows from the height in the document.
* A compact one without an alignment, or in the middle, is aligned to the trailing side.

**A paste control** has a `_UIImmutablePasteControlConfiguration`. Without any setting its corner
style is 0, but -2 in a xib for iOS 17 and later or if there is a setting.

**A refresh control** belongs to a table view controller in the document. In the nib it is the
`UIRefreshControl` of the table, and it comes before the header in the lists of objects and
connections. In an outlet collection it is always the last. All of its attributed title has the
first paragraph style of the text.

## Text views and search bars

`TextInputs.storyboard` and `TextInputs.xib` in the tests set everything below.

**A text view** is a scroll view, and has what a scroll view has. Its text is in the nib twice, as
`UIText` and as `UIAttributedText`, which has the font, the colour and the alignment. What is
different from a text field:

* A text view without a font has 17 points. A `dataDetectorType` is a bit field in
  `UIDataDetectorTypes`: `phoneNumber` 1, `link` 2, `address` 4, `calendarEvent` 8,
  `shipmentTrackingNumber` 16, `flightNumber` 32 and `lookupSuggestion` 64.
* UIKit starts a sentence with a capital letter in a new text view, so `ibtool` writes the setting
  0 for a document that does not say so.
* A white background is `systemBackgroundColor`, which is black in dark mode. No other view has this.
* A text that takes more than 512 bytes in memory is an `NSMutableString`. A character takes one
  byte if all of them are in the Mac OS Roman encoding, and else two or four.
* A text view that does not scroll never has `UIClipsToBounds`.
* `UITextViewTextKitCodingFlavor` is 1 or 2 for the `layoutManager` `textKit1` or `textKit2`.
* `UITextHighlightAttributes` has the tint of the text view, or else the one of the view that holds
  it, or else blue. `ibtool` does not look further, and not from the header or the footer of a table.

**Attributed text** replaces the font, the colour and the text of a text view with
`usesAttributedText`. One with `allowsEditingTextAttributes` loses them in a storyboard too, and in a
xib it keeps them. This is the same for a text field.

**A search bar** always has a text, which can be empty. Its `barTintColor` is written without its
transparency, as a colour of its own. One that is different in dark mode refers to the colour it was
made of, as `UIDynamicModifiedBaseColor`. The two offsets are strings, such as `{-1.5, 2.25}`.

In the simulator, `TextInputs.storyboard` compiled by `paron` and by `ibtool` gives the same
properties for every view and the same pictures, in light and dark mode and in a second language.

**The tint of a storyboard**, a `<color key="tintColor">` beside its scenes, is written as the
`UITintColor` of each scene's view that has none of its own.

## Effect views

`Effects.storyboard` and `Effects.xib` in the tests have all of this. A `UIVisualEffectView` has its
content in a view with the key `contentView`, which has the class `_UIVisualEffectContentView` in the
nib. The effect view names it in `UIVisualEffectViewContentView` and has no `UISubviews`. Both have
`UIShouldNotAdaptToMaterials`.

* The styles of a blur and of a vibrancy are numbers, in the order of `UIBlurEffect.Style` and
  `UIVibrancyEffectStyle`. A material of the system also has the older style that comes closest to it.
* An effect view without an effect has the regular blur. A `<blurEffect>` without a style is light,
  and a vibrancy without a style is that of a second label.
* The content of a vibrancy has a white tint. With the style `label` on a material of the system, it
  is black, or white if the material is always dark, with an alpha of 0.96.
* `ibtool` makes the content view a plain `UIView` if a constraint of a view outside the effect view
  relates it. UIKit cannot use one there and stops the app, so `paron` refuses such a document.
* In the list of objects, what the content view holds comes before the guides and the constraints of
  the effect view.
* What changes with the size class inside the content view is in the nib twice, once for the content
  view and once for the effect view.

## Views of other frameworks

`Frameworks.storyboard` in the tests has all of this. An app has to link the framework of such a
view, as with Xcode.

| Element | Class | Where its settings are |
| --- | --- | --- |
| `wkWebView` | `WKWebView` | Keys with the names of the properties, and a `WKWebViewConfiguration` |
| `webView` | `UIWebView` of UIKit, which iOS 12 replaced | `UIScalesPageToFit` and `UIDataDetectorTypes` |
| `mapView` | `MKMapView` | `MK…`, and an `MKMapConfiguration` of iOS 16, for every target |
| `sceneKitView`, `arscnView` | `SCNView`, `ARSCNView` | Keys with the names of the properties, and `ib…` for three of them |
| `skView`, `arskView` | `SKView`, `ARSKView` | `_…`, with the name of the scene in `_info` |
| `mtkView` | `MTKView` | `MTKView…CoderKey` |
| `glkView` | `GLKView` | `GLKView…CoderKey` |

* The nib has these settings also where the document does not say them. A few settings have no
  place in it, and `paron` warns about those.
* The `clearColor` of a Metal view is four numbers in sRGB, and a colour outside sRGB is cut to it.
* A `webView` without a `dataDetectorType` finds phone numbers, as a new `UIWebView` does. With an
  empty one it finds nothing. The settings for media and pages have no place in the nib.
* A map without a `preferredConfiguration` gets one that fits its `mapType`. With one, the type
  follows from it.
* A SceneKit view without a colour has a white background. A SpriteKit view is opaque unless it
  allows transparency, whatever `opaque` says.
* If a map view or a view of ARKit, Metal or OpenGL is the view of a controller, it comes before the
  placeholders in the nib. `ibtool` sorts these by the names of its own classes.

## Where the views are

`ibtool` does not write the frames of a storyboard as they are. It gives the view of each
controller a size, and then resizes the views inside by their autoresizing masks. The rules
below are measured with `ibtool` of Xcode 27.2, and `layout.rs` has them.

**The size of a controller's view**, if `ibtool` knows the screen of the document, is the first
of these that exists:

1. The size that was typed in for the controller (`freeformSize`).
2. The size of the navigation or tab bar controller that the controller starts in.
3. The size of the container view that shows the controller.
4. The size that the second and the third rule give the controller that a segue leads from, or the
   one before that. This holds for every kind of segue but a custom one. When several segues lead to
   one controller, `ibtool` takes any of them, and can give another size the next time. Paron always
   takes the first in the document.
5. The screen: the `<device>` that is selected in Interface Builder. An iPad can have a split
   layout. A document without `useTraitCollections` is for a phone: with an iPad, it gets
   393×852. One with the target runtime `iOS.CocoaTouch.iPad` is for an iPad: with a phone, it gets
   820×1180.

This is the same for every deployment target. A controller in the header of a table gets the
size that the header has before it becomes as wide as the table.

Without a `<device>`, or with one that `ibtool` does not know, such as `ipad10_5`, the size
depends on the deployment target of the app:

| Deployment target | Size of the view | Its origin |
|---|---|---|
| 17.0 and later | the frame in the document | the one in the document |
| before 17.0, with `useTraitCollections` | the typed size, or 600×600 | 0, 0 |
| before 17.0, without it | the typed size, or 393×852, or 820×1180 for the iPad | 0, 0 |

Before 17.0 the origin is 0, 0 with a `<device>` too. These are the only differences between
the deployment targets that Xcode 27.2 supports, 15.0 to 27.2.

**The view of a xib** keeps its frame, with one exception. Before 17.0, a plain view, a scroll
view and a table view get the size of the screen, or the one in the table above without a
`<device>`. Their origin stays. A view with a size of its own keeps that: its
`simulatedDestinationMetrics` are `freeformSimulatedSizeMetrics` or `nil`.

**The views inside** follow from the change of size, one level after the other. The two parts
of a direction that can both change share the difference in proportion to their lengths. One
case is special: the space on both sides of a view can change, there is none before it and one
point after it. Then the view goes to the middle. The
result is rounded down to whole points of the screen, but a view that its mask does not change
keeps its fractions. These views keep their frames:

* the ones in a view with `autoresizesSubviews="NO"`. Without a `<device>`, this does not count
  for the view of the controller or the xib;
* the cells of a table and what they hold;
* without a `<device>`, the ones that constraints place.

**A view with `frameInset`** has the distances to the edges of the view around it, and not a
`<rect>`. The resizing mask says which of `minX`, `width`, `maxX`, `minY`, `height` and `maxY`
count. If the spaces on both sides can change, `minX` is a part of all the space, from 0 to 1.
`paron` makes a `<rect>` of it before it does anything else.

**A view without a frame**, or with one that is 0 everywhere, starts with 1000×1000 points at
0, 0, also in a xib. The views inside it are resized for that, but never with
`autoresizesSubviews="NO"`. The rules above can then change
its size: the view of a controller gets the size of the screen.

For an app that also runs on a system before iOS 15, `ibtool` writes more: other nibs beside the
first one (before 14.0), and a second description of a button with a configuration. `paron` does
not, and prints a warning.

`scripts/check-storyboards.sh <version>` runs `fixtures/HelloStoryboards` in a simulator with that
version of iOS. The nibs of `paron` have to give the same views as the ones of `ibtool`, for each
storyboard in `fixtures/StoryboardSample/compiled/iOS16`, once compiled for iOS 16 and once for
iOS 17.

The workflow `simulators.yml` does this on GitHub with iOS 18.6, 26.5 and 27.2, for each pull
request that changes the storyboard code. iOS 18, 26 and 27 were on 98% of the devices in November
2026. Change the versions when a new iOS comes out. An app for iOS 16 is still checked, but on a
newer system: what only iOS 16 or 17 itself does wrong shows when the workflow is started by hand.
A Mac with macOS 27 cannot install iOS 16, and GitHub's machine with macOS 15 can:

```sh
gh workflow run simulators.yml -f ios='["16.4", "17.5"]'
```

## Size classes

`<variation>` elements say what is different for a width or a height that is compact or
regular. `SizeClasses.storyboard` and `SizeClasses.xib` in the tests have what is below, and
`variation.rs` compiles it.

* **What the objects say** is what the document has for the size classes of its `<device>`.
  Before iOS 17, and in every storyboard, this counts. A xib for iOS 17 and later has the
  values for any size class.
* **`UITraitStorageLists`**, at the root of the nib, has all that changes. It has a list for
  each top object that changes, and one more for each cell of a static table. UIKit goes
  through a list when the size class changes.
* **A list says** which views and which constraints a view gets and loses, and what its settings
  and the constant of a constraint are. The value for any size class comes last. Without one in
  the document, it is the normal value of UIKit.
* **A constraint** goes with each view that it relates, also when no variation names it. It comes
  with one of them if the others, and the view that holds it, are on the screen with all that is
  around them.
* **A change can be there more than once.** `ibtool` writes the changes of a view again below the
  first constraint that relates it from further out. The order in which it goes through the
  constraints is not known, so for many nested ones the number can differ. The app looks the same.
* **The most exact variation counts.** Of two that say only one size class, the width counts
  before the height.
* **A variation can also be for** the colours of the screen (`displayGamut`), light or dark mode
  (`userInterfaceStyle`) and the Mac (`userInterfaceIdiom=mac`), alone or together with others.
  The list has the ones with more conditions first. `Variations.storyboard` in the tests has them,
  and `SizeClasses` in `variation.rs` has the order. For another device, such as `pad`, `ibtool`
  writes a change without a condition, so `paron` refuses it.
* `UIDescendants` has everything that the changes refer to. For a guide of a view, it has the
  empty guide of the contents list and not the guide itself.

`ibtool` also writes the `highlightedColor` of a label that changes. UIKit has no property with
that name and stops the app when it loads the view, so `paron` refuses it.

## Attributed text

An `<attributedString>` has a `<fragment>` for each part of the text. It becomes an
`NSAttributedString`. Neighbours with the same look are one part.

* With one look, `NSAttributes` is a dictionary. With more, it is an array of dictionaries, and
  the bytes of `NSAttributeInfo` have two numbers for each part: how many UTF-16 units it has,
  and which dictionary. A number has seven bits a byte, the low ones first, and the high bit
  says that more follows. An empty text has neither key.
* These attributes compile, and the dictionary has them in this order: `NSBackgroundColor`,
  `NSBaselineOffset`, `NSColor`, `NSFont`, `NSKern`, `NSLigature`, `NSParagraphStyle`,
  `NSStrikethrough`, `NSStrokeColor`, `NSStrokeWidth`, `NSUnderline`. `ibtool` drops all the
  others without a message, and `paron` gives a warning.
* An `NSParagraphStyle` numbers the alignments as macOS does: `right` is 1 and `center` 2. Any
  writing direction but the natural one is 1.0, which UIKit reads as the natural one. `ibtool`
  drops the tab stops, the lists and the tightening. `paron` gives a warning for each of these.

Each control changes the text:

| Control | Class of the text | What changes |
| --- | --- | --- |
| A button's `attributedTitle`, a configuration's `attributedTitle` and `attributedSubtitle` | `NSAttributedString` | nothing |
| A label with `usesAttributedText` | `NSMutableAttributedString` | the first paragraph style is the one of all the text, with the line breaks of the label. The label's shadow is added when the text has more than one part, or when the shadow is not the usual one |
| A text field with `usesAttributedText` or `allowsEditingTextAttributes` | `NSAttributedString` | the usual shadow is always added |
| A text view with one of these | `NSAttributedString` | nothing |

A label, a text field and a text view take their own font and alignment from the text, not
from their settings. A text view takes the font and the colour of the first character. The
others take the first font there is. A label takes the colour of the first character, and a
text field the first colour there is. A label whose text gives no font has the system font
with `UIFontDescriptorOptions` 0. A text field then has no `UIFont`.

Equal dictionaries are one object, and so are equal numbers: when 2 and 2.0 are both used, the
nib has only the one it comes to first.

In a document in `Base.lproj`, the `attributedTitle` and `attributedSubtitle` of a button
configuration keep only their characters: `NSAttributes` is an empty dictionary. `ibtool` says
nothing, and `paron` gives a warning. The other attributed texts keep their look there.

## Translations

A document in `Base.lproj` can have its texts in other languages without a copy of the document:
`nl.lproj/Main.strings` has the Dutch texts of `Base.lproj/Main.storyboard`. The string catalogue
`Main.xcstrings` compiles into the same files.

Each text of such a document is an `NSLocalizableString` in the nib, in place of an `NSString`:

```
NS.bytes = "Hello"        the text
NSKey    = "L-1.text"     the entry in the .strings file: the id of the element, and the property
NSDev    = "Hello"        the text for a language that has no such entry
```

UIKit looks the key up in the `.strings` file with the name of the document when it loads the nib.
Swift Build gives these files to `ibtool` with `--companion-strings-file nl:<path>`, and `ibtool`
copies them as they are. The one of a xib comes beside `Base.lproj`, with the name of the nib. A
compiled storyboard gets the paths in `StringsFiles.plist`, and `--link` copies the files into the
app. In a folder that the project names as a whole, a `.strings` or `.xcstrings` file belongs to the
document with its name in `Base.lproj` beside it. When that `Base.lproj` has such a file too, Xcode
loses it or the document, and `paron` keeps both.

Only the folder decides: `Base.lproj` must be the folder of the document, or the folder it
compiles into. `ibtool` does the same for a document there without translations, and it writes an
`NSString` for one in `en.lproj`, also when it has a `.strings` file in another language. An app
does not show those translations, whichever tool built it.

| Element | Properties in the key |
| --- | --- |
| A label | `text` |
| A text field | `text`, `placeholder` |
| A text view | `text` |
| A search bar | `text`, `placeholder`, `prompt`, `scopeButtonTitles[0]` and so on |
| A button | `normalTitle`, `highlightedTitle`, `disabledTitle`, `selectedTitle`, `focusedTitle`, `configuration.title`, `configuration.subtitle` |
| A controller, a menu | `title` |
| A navigation item | `title`, `prompt` |
| A button in a bar | `title` |
| A tab bar item | `title`, `badgeValue` |
| A segmented control | `segmentTitles[0]` and so on |
| A command of a menu | `title`, `discoverabilityTitle` |
| A section of a table view | `headerTitle`, `footerTitle` |
| A table cell with a content configuration | `contentConfiguration.text`, `contentConfiguration.secondaryText` |
| A plain view, a label, a button, a text field, a text view, an image view, a switch, a slider, a progress view, a picker, a table view cell | `accessibilityLabel`, `accessibilityHint` |

* A navigation item or a tab bar item that takes its title from the controller has the key of the
  controller.
* The nib of a prototype cell has the same keys.
* These are always an `NSString`: attributed text, runtime attributes, identifiers, and the
  accessibility texts of every other element.
* An empty text is an `NSString` too. The empty title of a navigation item and the empty text of a
  text field are not in the nib at all.
* `ibtool` treats a text view in its own way. The text of one with a class of the app is not
  translated. If two text views of a nib have the same short text, such as `Hello`, both have the
  key of the first one. macOS keeps such a text in its pointer, so `ibtool` takes both for one
  object. That goes for up to 7 ASCII characters, 9 of 64 common ones or 11 of the 32 most common.
  The attributed text of a longer one has no key, and UIKit shows that one. So an app built with
  Xcode does not translate the text of such a text view either.
  The same happens when the short text is equal to the restoration identifier of the text view, and
  `paron` does translate that one.

## Button styles

A `<buttonConfiguration>` with the style `plain`, `gray`, `tinted` or `filled` becomes a
`UIButtonConfiguration`. The button then has no `UIButtonStatefulContent` and no `UIFont`.
`Buttons.storyboard` in the tests has one button for each setting.

| Setting | Values |
| --- | --- |
| `style` | `plain` 0, `gray` 1, `tinted` 2, `filled` 3 |
| `cornerStyle` | `fixed` −1, `dynamic` 0, `small` 1, `medium` 2, `large` 3, `capsule` 4 |
| `buttonSize` | `medium` 0, `small` 1, `mini` 2, `large` 3 |
| `macIdiomStyle` | `automatic` 0, `bordered` 1, `borderless` 2, `borderlessTinted` 3 |
| `imagePlacement` | `top` 1, `leading` 2, `bottom` 4, `trailing` 8, `all` 15 |
| `titleAlignment` | `automatic` 0, `leading` 1, `center` 2, `trailing` 3 |

* The title and the subtitle are an `NSAttributedString`, with an `NSFont` if the document
  gives one, or attributed text of the document. An empty text has no attributes.
* `UIButtonConfigurationContentInset` is a string, `{top, leading, bottom, trailing}`, and is
  there only when the document gives the insets.
* `UIBackgroundConfiguration` is what is behind the button. A `hasCustomized-` key for each
  setting says whether the document gives it. The two of the stroke's colour and width are
  always true.

`ibtool` also writes the corners and the colour that UIKit works out. UIKit works them out
again when it draws the button.

* **Corner radius**: 14 for a mini or small button. A medium one has 17 and a large one 25
  with `dynamic` corners, and 0.35 times that with other corners.
* **Colour**: the button's own tint with an alpha of 0.18, whatever the style. Without a tint,
  the base background colour. Without either, clear for `plain`, `(120, 120, 128)` with an alpha
  of 0.16 for `gray`, and `(0, 136, 255)` with an alpha of 0.18 for `tinted` and 1 for `filled`.
  A tint that equals the base colour, and is not a system colour, keeps its alpha.
  This colour is an object of its own, even when an equal one exists.

`ibtool` ignores a menu inside the configuration, `size`, `indicator`, `titleLineBreakMode`,
`subtitleLineBreakMode`, `automaticallyUpdateForSelection`, `contentInsetsReference` and the
insets of the background. `paron` refuses the menu and ignores the others too. The menu of a
button is a child of the button itself.

**One difference.** When only the base colours of buttons use a colour of an asset
catalogue, `ibtool` does not find its components and writes a placeholder, a grey purple.
`paron` writes the components that the document gives. An app sees the placeholder only when its
catalogue does not have the colour.

16,000 buttons with random settings compile to the same objects as with `ibtool`. In the
simulator, 229 buttons have the same properties and the same picture, in light and dark mode,
and when normal, highlighted and selected.

## Menus

The `<menu key="menu">` of a button is its `UIButtonMenu`, a `UIMenu` that holds `UICommand`
and `UIMenu` objects in the order of the document. The nib lists them among its objects, after
the views, so an outlet can lead to one.

| Object | Key | Where it comes from |
| --- | --- | --- |
| Both | `title` | `title`, or an empty text |
| `UIMenu` | `identifier` | `identifier` |
| `UIMenu` | `options` | `<menuOptions>`: `displayInline` 1, `destructive` 2, `singleSelection` 32 |
| `UICommand` | `discoverabilityTitle` | the same name, and there only when the document has it |
| `UICommand` | `action` | the selector of the last action |
| `UICommand` | `propertyList` | `propertyListString` |
| `UICommand` | `attributes` | `<menuElementAttributes>`: `disabled` 1, `destructive` 2, `hidden` 4 |
| `UICommand` | `states` | `menuElementState`: `on` 1, `mixed` 2 |

* **Names.** A menu without an identifier, and a command without a property list, need one that
  is not used twice. `ibtool` makes up another one each time: `com.apple.ib.menu.dynamic.` or
  `com.apple.command-tag.ib.` and ten random characters. `paron` puts the id of the element
  there, so the same document always gives the same nib.
* **Where an action goes.** The nib of a storyboard has only the selector. UIKit looks in
  the responder chain for an object that answers to it. In a xib, `action` is empty and the nib
  has a `UIRuntimeEventConnection` without a `UIEventMask`. UIKit does not connect that one:
  it prints "Action connections … are not supported".
* **What `ibtool` refuses, and `paron` too.** Two menus with one identifier inside the menu of a
  button, two commands with the same property list and the same action of the first responder,
  and a pop-up button whose menu has no command.

720 files with random menus, also in table cells and xibs, compile to the same objects as with
`ibtool`, apart from the random names.

## Colours

`crates/paron/src/ib/colour.rs` converts them, and `Colours.storyboard` in the tests has one of
each kind. The conversion was decoded from what macOS returns for given colours.

A nib holds a colour in extended sRGB (`NSColorSpace` 2) or in grey with a gamma of 2.2
(`NSColorSpace` 4). `ibtool` converts the rest, in single precision:

| Colour space in the document | What `ibtool` does |
| --- | --- |
| `sRGB`, `genericGamma22GrayColorSpace`, `deviceWhite` | nothing: the numbers as they are |
| `displayP3` | to extended sRGB, so a component can be under 0 or over 1 |
| `deviceRGB`, `calibratedRGB`, `adobeRGB1998` | to Display P3, cut to 0…1, and then to extended sRGB |
| `calibratedWhite` | from a gamma of 1.8 to the one of sRGB |

* **The curves** are `exp2(gamma * log2(x))`, with a polynomial for each function. They are
  close to the exact value and not the nearest one, so a maths library gives another last
  digit. `paron` has the same polynomials, and that is why its numbers are the same.
* The numbers of the document are cut to 0…1. A missing one is 0. In a storyboard, they are
  first read to ten significant digits. In a xib and in attributed text they are not, unless the
  text has a named colour too.
* In a storyboard, a named colour in attributed text has the same components for every name: 0.329,
  0.324, 0.478 and an alpha of 0.33. The app gets the real colour by its name. If a view of the
  same nib has the colour too, both are one object with the real components. `Colours.storyboard`
  in the tests has both. In a xib, such a colour always has its own components (`Colours.xib`).
* A component is there in single precision, and also in double (`UIRed-Double`) when that
  is not the same number. A converted one has only the first.
* A grey that is white, black or clear gets the name of that colour.
* **A document without `colorMatched="YES"`**, from before Xcode 8, has other numbers. `ibtool`
  converts each colour to the calibrated RGB of macOS, cut to 0…1, and the nib says that it is sRGB.
  So the app shows a slightly different colour than Interface Builder. A colour with a name is
  converted twice, and loses its name. In a storyboard the result has ten digits, so it is there in
  double precision too. In attributed text, `deviceWhite` stays grey, and
  `calibratedWhite` is not converted. `Older.storyboard` in the tests has these.
* **System colours** come from a table in `ibtool`, not from the document's resources. The
  table here is the one of Xcode 27.2. A name that is not in it is refused. If a document of Xcode 11
  has two names, `xcode11CocoaTouchSystemColor` counts.
* **Named colours**, the ones of an asset catalogue, have `UIDynamicCatalogName` and the
  components the document's resources give. `ibtool` converts these in one step, without
  Display P3, and never rounds them to ten digits. The program looks the name up in its
  `Assets.car` and takes the components when it is not there. They are the ones for light
  mode, so an app without the colour set has them in dark mode too. The build prints a
  warning when an app without an `Assets.car` uses one.
* **A named colour that the document does not have** stops `ibtool`, except as the tint of the
  storyboard or the background of a view. These two get the components that a named colour in
  attributed text has, and the build prints a warning.

## What is not compiled

[`LIMITATIONS.md`](LIMITATIONS.md) has the list. The build stops and names the element,
because a nib without it would load and then lay out wrong, or lack a screen.

A `.storyboardc` compiled elsewhere and placed beside the `.storyboard` is shipped
as it is, so a storyboard that `paron` refuses can still be built that way.

A **setting** that `paron` does not know, such as an attribute of a new version of Xcode, gives a
warning with its name and the element, because the app works without it. The reader of the document
notes what the compiler asks each kind of element for (`Element::attribute` and `Element::is_for`),
and what is left at the end is unknown. So a new setting needs no list: the code that reads it is
enough. Only the settings that `ibtool` leaves out too are in a list, in `storyboard/unused.rs`.

A launch storyboard is a separate case: one with a part that `paron` does not know becomes an empty
screen, with a warning.

## What is still unknown

The trailing `LNE`/`LSE` records.

Some documents of real apps still give a nib that differs from the one of `ibtool`. None of these
differences should change what the app shows, but only the values are compared, not the apps:

* **The order of outlets** in the nib of a split view or tab bar controller with several controllers
  that name each other.
* **The order of views and constraints** that only some size classes have, where views are deep in
  others.
* **The size of a controller's view** for iOS 17 and later, in a document without a `<device>` whose
  `<deployment>` has a version. `ibtool` takes the size for an older system when the version is iOS 19
  or older, and the frame in the document when it is iOS 24 or newer. `paron` always takes the frame.
  The system gives the view its size when it opens.
* **The centre of a tab bar** in a document that has the bar at an odd place. A tab bar controller
  places its bar itself.
* **Two files for one xib.** For one xib, `ibtool` writes a folder with a nib for iOS 11 and later and
  one for older systems, also when the app does not run on these.
