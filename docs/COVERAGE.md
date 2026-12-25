# Coverage

How much of what Apple's tools accept does `paron` handle? This file is generated: do not
edit it. `make coverage` writes it again, on any machine, and a test fails when it is out
of date. What a gap means for an app is in [`LIMITATIONS.md`](LIMITATIONS.md), and what
comes next is in [`PLAN.md`](PLAN.md).

Measured against Xcode 27.2 (27B52).

| Area | Apple has | Same | Partly | Refused | Differs | Lost |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Storyboard elements | 71 | 24 | 0 | 47 | 0 | 0 |
| Settings of those elements | 380 | 233 | 4 | 143 | 0 | 0 |
| Segues | 9 | 8 | 0 | 1 | 0 | 0 |
| Layout attributes of a constraint | 20 | 20 | 0 | 0 | 0 | 0 |
| Control events of an action | 15 | 15 | 0 | 0 | 0 | 0 |
| Runtime attribute types | 10 | 10 | 0 | 0 | 0 | 0 |
| Types and states of a button | 11 | 11 | 0 | 0 | 0 | 0 |
| Other features | 17 | 14 | 0 | 2 | 1 | 0 |
| Kinds of set in an asset catalogue | 22 | 3 | 0 | 19 | 0 | 0 |

Not counted: 248 fields of Interface Builder's inspectors that match no setting found here. They are in the lists as **Not tested**.

| Area, by name | Apple has | Known | Refused | No effect | Not known |
| --- | ---: | ---: | ---: | ---: | ---: |
| Files that a compiler of Xcode reads | 49 | 28 | 20 | 0 | 1 |
| Product types | 23 | 8 | 15 | 0 | 0 |
| Options of `xcodebuild` | 117 | 13 | 104 | 0 | 0 |
| Build settings that Xcode writes into a new project | 84 | 70 | 1 | 13 | 0 |
| All build settings | 1320 | 374 | 161 | 785 | 0 |

What the columns mean:

* **Same**: `paron` gives the same result as Apple's tool.
* **Partly**: some values give the same result, and others stop the build.
* **Refused**: the build stops, or prints a warning, and names what is missing.
* **Differs**: it compiles, and the result is not the one of Apple's tool.
* **Lost**: it compiles, but the feature is dropped **without a message**. These are bugs.

How each is measured:

* **Storyboards.** Class names come from the files of Interface Builder, and settings and
  their values from the headers of the SDK. Each one goes into a small storyboard, and it
  counts when it changes what `ibtool` writes. `paron` then compiles the same storyboard, and
  the two results are compared. A setting is tried on one element that has it, with one
  value for a number, a text or a colour, and with every value of an enumeration.
* **Asset catalogues.** The kinds of set are the ones that `actool` tells from a plain
  folder. **Same** only means that `paron` compiles the set without a warning. What it leaves
  out of a set is in [`LIMITATIONS.md`](LIMITATIONS.md#asset-catalogues).

For projects there is no small file to compare, so the second table counts names. They come
from the specification files of Xcode and from `xcodebuild -help`, and the code of `paron` is
searched for each:

* **Known**: the code uses the name. It may still ignore a part of it.
* **Refused**: the build stops, or prints a warning, and names it.
* **No effect**: it changes nothing in an app that `paron` can build.
  [`idle.txt`](../crates/inventory/idle.txt) says why.
* **Not known**: no code uses the name, and there is **no message**. A test fails when a build
  setting gets here.

The arguments that a known build setting gives to a compiler or to the linker are those of
`xcodebuild`: a test compares each value with the recording in
`fixtures/BuildSettings/arguments.tsv`.

## Storyboard elements

The settings of a class are on one element that has it, so those that every view
has are on `view`, and those of a control are on one control.

| Element | `paron` | Settings that are the same |
| --- | --- | ---: |
| `activityIndicatorView` | Same | 3 of 3 |
| `arView` | Refused | none of its own |
| `arscnView` | Refused | none of its own |
| `avPlayerViewController` | Refused | 0 of 1 |
| `barButtonItem` | Refused | 0 of 15 |
| `barButtonItemAppearance` | Refused | none of its own |
| `button` | Same | 15 of 16 |
| `buttonConfiguration` | Same | 13 of 13 |
| `collectionReusableView` | Refused | 0 of 1 |
| `collectionView` | Refused | 0 of 2 |
| `collectionViewCell` | Refused | none of its own |
| `collectionViewController` | Refused | 0 of 1 |
| `colorWell` | Refused | 0 of 3 |
| `containerView` | Same | none of its own |
| `control` | Same | 7 of 7 |
| `datePicker` | Refused | 0 of 4 |
| `gestureRecognizer` | Refused | 0 of 4 |
| `glkView` | Refused | 0 of 4 |
| `glkViewController` | Refused | 0 of 3 |
| `hostingController` | Refused | none of its own |
| `imagePickerController` | Refused | 0 of 1 |
| `imageView` | Same | 6 of 6 |
| `label` | Same | 20 of 20 |
| `lookAroundViewController` | Refused | 0 of 2 |
| `mapView` | Refused | 0 of 12 |
| `menu` | Refused | none of its own |
| `mtkView` | Refused | 0 of 6 |
| `navigationBar` | Refused | 0 of 11 |
| `navigationBarAppearance` | Refused | 0 of 4 |
| `navigationController` | Same | 2 of 5 |
| `pageControl` | Same | 5 of 5 |
| `pageViewController` | Refused | 0 of 4 |
| `panGestureRecognizer` | Refused | 0 of 2 |
| `pasteControl` | Refused | none of its own |
| `pickerView` | Refused | none of its own |
| `pinchGestureRecognizer` | Refused | none of its own |
| `pongPressGestureRecognizer` | Refused | 0 of 4 |
| `progressView` | Same | 6 of 6 |
| `refreshControl` | Refused | 0 of 1 |
| `rotationGestureRecognizer` | Refused | none of its own |
| `sceneKitView` | Refused | 0 of 1 |
| `screenEdgePanGestureRecognizer` | Refused | none of its own |
| `scrollView` | Same | 17 of 17 |
| `searchBar` | Same | 17 of 17 |
| `segmentedControl` | Refused | 0 of 3 |
| `slider` | Same | 10 of 10 |
| `splitViewController` | Refused | 0 of 10 |
| `stackView` | Same | 5 of 5 |
| `stepper` | Same | 7 of 7 |
| `swipeGestureRecognizer` | Refused | 0 of 1 |
| `switch` | Same | 5 of 5 |
| `tabBar` | Refused | 0 of 11 |
| `tabBarAppearance` | Refused | 0 of 3 |
| `tabBarController` | Same | none of its own |
| `tabBarItem` | Refused | 0 of 5 |
| `tabBarItemAppearance` | Refused | none of its own |
| `tableView` | Same | 20 of 20 |
| `tableViewCell` | Same | 8 of 9 |
| `tableViewController` | Same | 1 of 2 |
| `tapGestureRecognizer` | Refused | 0 of 3 |
| `textField` | Same | 24 of 24 |
| `textView` | Same | 10 of 10 |
| `toolbar` | Refused | 0 of 8 |
| `toolbarAppearance` | Refused | 0 of 2 |
| `view` | Same | 23 of 23 |
| `viewController` | Same | 9 of 12 |
| `viewControllerPlaceholder` | Refused | none of its own |
| `visualEffectView` | Refused | none of its own |
| `webView` | Refused | 0 of 2 |
| `window` | Refused | none of its own |
| `wkWebView` | Refused | 0 of 4 |

### Settings of each element

**`activityIndicatorView`** (view)

* **Same** (3): `color`, `hidesWhenStopped`, `style`
* **Not tested** (1): `animating`

**`arView`** (view)

* **Not tested** (1): `enableRayTracedShadows`

**`avPlayerViewController`** (controller)

* **Refused** (1): `showsPlaybackControls`

**`barButtonItem`** (in toolbar items)

* **Refused** (15): `changesSelectionAsPrimaryAction`, `customView`, `enabled`, `hidden`, `image`, `imageInsets`, `largeContentSizeImage`, `largeContentSizeImageInsets`, `menu`, `style`, `systemItem`, `tag`, `tintColor`, `title`, `width`
* **Not tested** (1): `springLoaded`

**`button`** (view)

* **Refused** (1): `configuration`
* **Same** (15): `adjustsImageWhenDisabled`, `adjustsImageWhenHighlighted`, `changesSelectionAsPrimaryAction`, `contentEdgeInsets`, `font`, `imageEdgeInsets`, `lineBreakMode`, `menu`, `preferredBehavioralStyle`, `reversesTitleShadowWhenHighlighted`, `role`, `showsTouchWhenHighlighted`, `tintColor`, `titleEdgeInsets`, `titleShadowOffset`
* **Not tested** (24): `adjustsImageSizeForAccessibilityContentSizeCategory`, `buttonConfigurationButtonSize`, `buttonType`, `disabledAttributedTitle`, `disabledBackgroundImage`, `disabledImage`, `disabledTitle`, `disabledTitleColor`, `disabledTitleShadowColor`, `focusedAttributedTitle`, `focusedBackgroundImage`, `focusedImage`, `focusedTitle`, `focusedTitleColor`, `focusedTitleShadowColor`, `fontDescription`, `normalAttributedTitle`, `normalBackgroundImage`, `normalImage`, `normalTitle`, `normalTitleColor`, `normalTitleShadowColor`, `pointerInteractionEnabled`, `springLoaded`

**`buttonConfiguration`** (key button configuration)

* **Same** (13): `baseBackgroundColor`, `baseForegroundColor`, `buttonSize`, `contentInsets`, `cornerStyle`, `image`, `imagePadding`, `macIdiomStyle`, `showsActivityIndicator`, `subtitle`, `title`, `titleAlignment`, `titlePadding`
* **Not tested** (4): `attributedSubtitle`, `attributedTitle`, `imagePlacement`, `titleFontDescription`

**`collectionReusableView`** (view)

* **Refused** (1): `reuseIdentifier`
* **Not tested** (1): `referenceSize`

**`collectionView`** (view)

* **Refused** (2): `backgroundView`, `prefetchingEnabled`
* **Not tested** (22): `cornerRadius`, `customClassName`, `estimatedItemSize`, `footerReferenceSize`, `hasSectionFooterView`, `hasSectionHeaderView`, `headerReferenceSize`, `interitemSpacing`, `itemSize`, `maskAmount`, `maskInset`, `minimumInteritemSpacing`, `minimumLineSpacing`, `numberOfCells`, `parallaxFactor`, `scrollDirection`, `sectionInsetMaxX`, `sectionInsetMaxY`, `sectionInsetMinX`, `sectionInsetMinY`, `sectionInsetReference`, `springLoaded`

**`collectionViewCell`** (view)

* **Not tested** (2): `customSize`, `usesContentView`

**`collectionViewController`** (controller)

* **Refused** (1): `clearsSelectionOnViewWillAppear`

**`colorWell`** (view)

* **Refused** (3): `selectedColor`, `supportsAlpha`, `title`

**`control`** (view)

* **Same** (7): `contentHorizontalAlignment`, `contentVerticalAlignment`, `enabled`, `highlighted`, `selected`, `showsMenuAsPrimaryAction`, `toolTip`
* **Not tested** (1): `ibToolTip`

**`datePicker`** (view)

* **Refused** (4): `datePickerMode`, `maximumDate`, `minimumDate`, `minuteInterval`
* **Not tested** (7): `countDownDurationHours`, `countDownDurationMinutes`, `date`, `hasMaximumDate`, `hasMinimumDate`, `locale`, `preferredDatePickerStyle`

**`gestureRecognizer`** (object)

* **Refused** (4): `cancelsTouchesInView`, `delaysTouchesBegan`, `delaysTouchesEnded`, `enabled`
* **Not tested** (2): `allowedPressTypes`, `requiresExclusiveTouchType`

**`glkView`** (view)

* **Refused** (4): `drawableDepthFormat`, `drawableMultisample`, `drawableStencilFormat`, `enableSetNeedsDisplay`
* **Not tested** (1): `drawableColorFormat`

**`glkViewController`** (controller)

* **Refused** (3): `pauseOnWillResignActive`, `preferredFramesPerSecond`, `resumeOnDidBecomeActive`

**`imagePickerController`** (controller)

* **Refused** (1): `allowsImageEditing`
* **Not tested** (1): `sourceType`

**`imageView`** (view)

* **Same** (6): `adjustsImageWhenAncestorFocused`, `highlighted`, `highlightedImage`, `image`, `tintColor`, `userInteractionEnabled`
* **Not tested** (1): `adjustsImageSizeForAccessibilityContentSizeCategory`

**`label`** (view)

* **Same** (20): `adjustsFontForContentSizeCategory`, `adjustsFontSizeToFit`, `adjustsLetterSpacingToFitWidth`, `baselineAdjustment`, `enabled`, `enablesMarqueeWhenAncestorFocused`, `font`, `lineBreakMode`, `lineBreakStrategy`, `minimumFontSize`, `minimumScaleFactor`, `numberOfLines`, `preferredMaxLayoutWidth`, `shadowColor`, `shadowOffset`, `showsExpansionTextWhenTruncated`, `text`, `textAlignment`, `textColor`, `userInteractionEnabled`
* **Not tested** (5): `attributedText`, `fontDescription`, `highlighted`, `highlightedColor`, `sizingRule`

**`lookAroundViewController`** (controller)

* **Refused** (2): `navigationEnabled`, `showsRoadLabels`
* **Not tested** (2): `pointOfInterestFilterExcludedCategories`, `pointOfInterestFilterIncludedCategories`

**`mapView`** (view)

* **Refused** (12): `mapType`, `pitchButtonVisibility`, `pitchEnabled`, `rotateEnabled`, `scrollEnabled`, `showsCompass`, `showsPointsOfInterest`, `showsScale`, `showsTraffic`, `showsUserLocation`, `showsUserTrackingButton`, `zoomEnabled`
* **Not tested** (6): `hybridMapConfigurationShowsTraffic`, `preferredConfigurationElevationStyle`, `preferredConfigurationPointOfInterestFilterExcludedCategories`, `preferredConfigurationPointOfInterestFilterIncludedCategories`, `standardMapConfigurationEmphasisStyle`, `standardMapConfigurationShowsTraffic`

**`menu`** (key barButtonItem menu)

* **Not tested** (5): `identifier`, `isDesignatedMenu`, `options`, `systemMenuChildDeletions`, `title`

**`mtkView`** (view)

* **Refused** (6): `autoResizeDrawable`, `clearDepth`, `enableSetNeedsDisplay`, `paused`, `preferredFramesPerSecond`, `sampleCount`
* **Not tested** (4): `clearColor`, `clearStencil`, `colorPixelFormat`, `depthStencilPixelFormat`

**`navigationBar`** (view)

* **Refused** (11): `backIndicatorImage`, `backIndicatorTransitionMaskImage`, `barStyle`, `barTintColor`, `compactAppearance`, `compactScrollEdgeAppearance`, `scrollEdgeAppearance`, `shadowImage`, `standardAppearance`, `tintColor`, `translucent`
* **Not tested** (15): `hasCustomCompactAppearance`, `hasCustomCompactScrollEdgeAppearance`, `hasCustomScrollEdgeAppearance`, `hasCustomStandardAppearance`, `ibPrefersLargeTitles`, `largeTitleFontDescription`, `largeTitleTextColor`, `largeTitleTextShadowColor`, `largeTitleTextShadowHorizontalOffset`, `largeTitleTextShadowVerticalOffset`, `titleFontDescription`, `titleTextColor`, `titleTextShadowColor`, `titleTextShadowHorizontalOffset`, `titleTextShadowVerticalOffset`

**`navigationBarAppearance`** (key navigationBar standardAppearance)

* **Refused** (4): `backButtonAppearance`, `buttonAppearance`, `doneButtonAppearance`, `titlePositionAdjustment`
* **Not tested** (12): `largeTitleFontDescription`, `largeTitleTextColor`, `largeTitleTextShadowColor`, `largeTitleTextShadowHorizontalOffset`, `largeTitleTextShadowVerticalOffset`, `titleFontDescription`, `titlePositionHorizontalAdjustment`, `titlePositionVerticalAdjustment`, `titleTextColor`, `titleTextShadowColor`, `titleTextShadowHorizontalOffset`, `titleTextShadowVerticalOffset`

**`navigationController`** (controller)

* **Refused** (3): `hidesBarsOnSwipe`, `hidesBarsWhenKeyboardAppears`, `hidesBarsWhenVerticallyCompact`
* **Same** (2): `navigationBarHidden`, `toolbarHidden`
* **Not tested** (1): `hidesBarsOnTap`

**`pageControl`** (view)

* **Same** (5): `currentPageIndicatorTintColor`, `defersCurrentPageDisplay`, `hidesForSinglePage`, `numberOfPages`, `pageIndicatorTintColor`
* **Not tested** (1): `currentPage`

**`pageViewController`** (controller)

* **Refused** (4): `doubleSided`, `navigationOrientation`, `spineLocation`, `transitionStyle`
* **Not tested** (1): `pageSpacing`

**`panGestureRecognizer`** (object)

* **Refused** (2): `maximumNumberOfTouches`, `minimumNumberOfTouches`
* **Not tested** (1): `allowedScrollTypesMask`

**`pasteControl`** (view)

* **Not tested** (6): `configurationBaseBackgroundColor`, `configurationBaseForegroundColor`, `configurationCornerRadius`, `configurationCornerStyle`, `configurationDisplayMode`, `target`

**`pinchGestureRecognizer`** (object)

* **Not tested** (1): `scale`

**`pongPressGestureRecognizer`** (object)

* **Refused** (4): `allowableMovement`, `minimumPressDuration`, `numberOfTapsRequired`, `numberOfTouchesRequired`

**`progressView`** (view)

* **Same** (6): `progress`, `progressImage`, `progressTintColor`, `progressViewStyle`, `trackImage`, `trackTintColor`

**`refreshControl`** (view)

* **Refused** (1): `tintColor`
* **Not tested** (1): `attributedTitle`

**`rotationGestureRecognizer`** (object)

* **Not tested** (1): `rotationInDegrees`

**`sceneKitView`** (view)

* **Refused** (1): `allowsCameraControl`
* **Not tested** (7): `autoenablesDefaultLighting`, `ibPreferredRenderingAPI`, `ibSceneName`, `ibWantsMultisampling`, `jitteringEnabled`, `loops`, `playing`

**`screenEdgePanGestureRecognizer`** (object)

* **Not tested** (1): `edges`

**`scrollView`** (view)

* **Same** (17): `alwaysBounceHorizontal`, `alwaysBounceVertical`, `bounces`, `bouncesZoom`, `canCancelContentTouches`, `contentInsetAdjustmentBehavior`, `delaysContentTouches`, `directionalLockEnabled`, `indicatorStyle`, `keyboardDismissMode`, `maximumZoomScale`, `minimumZoomScale`, `pagingEnabled`, `scrollEnabled`, `scrollIndicatorInsets`, `showsHorizontalScrollIndicator`, `showsVerticalScrollIndicator`
* **Not tested** (5): `contentInsetMaxX`, `contentInsetMaxY`, `contentInsetMinX`, `contentInsetMinY`, `useScrollViewLayoutGuides`

**`searchBar`** (view)

* **Same** (17): `backgroundImage`, `barStyle`, `barTintColor`, `enabled`, `placeholder`, `prompt`, `scopeBarBackgroundImage`, `searchBarStyle`, `searchFieldBackgroundPositionAdjustment`, `searchTextPositionAdjustment`, `showsBookmarkButton`, `showsCancelButton`, `showsScopeBar`, `showsSearchResultsButton`, `text`, `tintColor`, `translucent`
* **Not tested** (5): `scopeButtonTitles`, `searchFieldBackgroundPositionHorizontalAdjustment`, `searchFieldBackgroundPositionVerticalAdjustment`, `searchTextPositionHorizontalAdjustment`, `searchTextPositionVerticalAdjustment`

**`segmentedControl`** (view)

* **Refused** (3): `apportionsSegmentWidthsByContent`, `momentary`, `selectedSegmentTintColor`
* **Not tested** (10): `contentXOffsetsForInspectedSegment`, `contentYOffsetsForInspectedSegment`, `imageForInspectedSegment`, `isEnabledForInspectedSegment`, `isSelectedForInspectedSegment`, `numberOfSegments`, `segmentControlStyle`, `springLoaded`, `titleForInspectedSegment`, `widthForInspectedSegment`

**`slider`** (view)

* **Same** (10): `continuous`, `maxValue`, `maximumTrackTintColor`, `maximumValueImage`, `minValue`, `minimumTrackTintColor`, `minimumValueImage`, `preferredBehavioralStyle`, `thumbTintColor`, `value`
* **Not tested** (2): `maximumValue`, `minimumValue`

**`splitViewController`** (controller)

* **Refused** (10): `maximumPrimaryColumnWidth`, `maximumSupplementaryColumnWidth`, `minimumPrimaryColumnWidth`, `minimumSupplementaryColumnWidth`, `preferredDisplayMode`, `preferredPrimaryColumnWidthFraction`, `preferredSupplementaryColumnWidthFraction`, `presentsWithGesture`, `primaryBackgroundStyle`, `primaryEdge`
* **Not tested** (3): `preferredSplitBehavior`, `style`, `usesCompactViewController`

**`stackView`** (view)

* **Same** (5): `alignment`, `axis`, `baselineRelativeArrangement`, `distribution`, `spacing`

**`stepper`** (view)

* **Same** (7): `autorepeat`, `continuous`, `maximumValue`, `minimumValue`, `stepValue`, `value`, `wraps`

**`swipeGestureRecognizer`** (object)

* **Refused** (1): `numberOfTouchesRequired`
* **Not tested** (1): `direction`

**`switch`** (view)

* **Same** (5): `on`, `onTintColor`, `preferredStyle`, `thumbTintColor`, `title`

**`tabBar`** (view)

* **Refused** (11): `backgroundImage`, `barStyle`, `barTintColor`, `itemPositioning`, `itemSpacing`, `itemWidth`, `scrollEdgeAppearance`, `selectedImageTintColor`, `selectionIndicatorImage`, `standardAppearance`, `translucent`
* **Not tested** (3): `hasCustomScrollEdgeAppearance`, `hasCustomStandardAppearance`, `shadowImage`

**`tabBarAppearance`** (key tabBar standardAppearance)

* **Refused** (3): `compactInlineLayoutAppearance`, `inlineLayoutAppearance`, `stackedLayoutAppearance`
* **Not tested** (5): `selectionIndicatorImage`, `selectionIndicatorTintColor`, `stackedItemPositioning`, `stackedItemSpacing`, `stackedItemWidth`

**`tabBarItem`** (in tabBar items)

* **Refused** (5): `badgeColor`, `badgeValue`, `selectedImage`, `systemItem`, `titlePositionAdjustment`
* **Not tested** (3): `springLoaded`, `titlePositionHorizontalAdjustment`, `titlePositionVerticalAdjustment`

**`tableView`** (view)

* **Same** (20): `allowsMultipleSelection`, `allowsMultipleSelectionDuringEditing`, `allowsSelection`, `allowsSelectionDuringEditing`, `estimatedRowHeight`, `estimatedSectionFooterHeight`, `estimatedSectionHeaderHeight`, `rowHeight`, `sectionFooterHeight`, `sectionHeaderHeight`, `sectionIndexBackgroundColor`, `sectionIndexColor`, `sectionIndexMinimumDisplayRowCount`, `sectionIndexTrackingBackgroundColor`, `separatorColor`, `separatorInset`, `separatorStyle`, `style`, `tableFooterView`, `tableHeaderView`
* **Not tested** (6): `editingSelectionType`, `ibInsetsContentViewsToSafeArea`, `numberOfPrototypes`, `numberOfSections`, `selectionType`, `springLoaded`

**`tableViewCell`** (view)

* **Partly** (1): `reuseIdentifier`
* **Same** (8): `accessoryType`, `editingAccessoryType`, `focusStyle`, `indentationLevel`, `indentationWidth`, `selectionStyle`, `separatorInset`, `showsReorderControl`
* **Not tested** (3): `image`, `rowHeight`, `shouldIndentWhileEditing`

**`tableViewController`** (controller)

* **Refused** (1): `refreshControl`
* **Same** (1): `clearsSelectionOnViewWillAppear`
* **Not tested** (1): `attributedTitle`

**`tapGestureRecognizer`** (object)

* **Refused** (3): `buttonMaskRequired`, `numberOfTapsRequired`, `numberOfTouchesRequired`

**`textField`** (view)

* **Same** (24): `adjustsFontSizeToFit`, `allowsEditingTextAttributes`, `autocapitalizationType`, `autocorrectionType`, `background`, `borderStyle`, `clearButtonMode`, `clearsOnBeginEditing`, `disabledBackground`, `enablesReturnKeyAutomatically`, `font`, `keyboardAppearance`, `keyboardType`, `minimumFontSize`, `placeholder`, `returnKeyType`, `secureTextEntry`, `smartDashesType`, `smartInsertDeleteType`, `smartQuotesType`, `spellCheckingType`, `text`, `textAlignment`, `textColor`
* **Not tested** (4): `adjustsFontForContentSizeCategory`, `attributedText`, `fontDescription`, `sizingRule`

**`textView`** (view)

* **Same** (10): `adjustsFontForContentSizeCategory`, `allowsEditingTextAttributes`, `dataDetectorTypes`, `editable`, `findInteractionEnabled`, `font`, `selectable`, `text`, `textAlignment`, `textColor`
* **Not tested** (2): `attributedText`, `fontDescription`

**`toolbar`** (view)

* **Refused** (8): `barStyle`, `barTintColor`, `compactAppearance`, `compactScrollEdgeAppearance`, `scrollEdgeAppearance`, `standardAppearance`, `tintColor`, `translucent`
* **Not tested** (4): `hasCustomCompactAppearance`, `hasCustomCompactScrollEdgeAppearance`, `hasCustomScrollEdgeAppearance`, `hasCustomStandardAppearance`

**`toolbarAppearance`** (key toolbar standardAppearance)

* **Refused** (2): `buttonAppearance`, `doneButtonAppearance`

**`view`** (view)

* **Same** (23): `alpha`, `autoresizesSubviews`, `backgroundColor`, `clearsContextBeforeDrawing`, `clipsSubviews`, `contentMode`, `directionalLayoutMargins`, `hidden`, `horizontalCompressionResistancePriority`, `horizontalHuggingPriority`, `insetsLayoutMarginsFromSafeArea`, `layoutMargins`, `layoutMarginsFollowReadableWidth`, `multipleTouchEnabled`, `opaque`, `preservesSuperviewLayoutMargins`, `restorationIdentifier`, `semanticContentAttribute`, `tag`, `tintColor`, `userInteractionEnabled`, `verticalCompressionResistancePriority`, `verticalHuggingPriority`
* **Not tested** (17): `contentStretch_origin_x`, `contentStretch_origin_y`, `contentStretch_size_height`, `contentStretch_size_width`, `explicitDirectionalLayoutMargins`, `explicitLayoutMargins`, `explicitTintColor`, `frame`, `horizontalContentCompressionResistancePriority`, `horizontalContentHuggingPriority`, `installed`, `opaqueForDevice`, `useKeyboardLayoutGuide`, `useSafeAreaLayoutGuide`, `verticalContentCompressionResistancePriority`, `verticalContentHuggingPriority`, `viewLayoutMode`

**`viewController`** (controller)

* **Partly** (3): `interactionActivityTrackingBaseName`, `restorationIdentifier`, `title`
* **Same** (9): `automaticallyAdjustsScrollViewInsets`, `definesPresentationContext`, `extendedLayoutIncludesOpaqueBars`, `hidesBottomBarWhenPushed`, `modalPresentationStyle`, `modalTransitionStyle`, `providesPresentationContextTransitionStyle`, `tabBarItem`, `wantsFullScreenLayout`
* **Not tested** (10): `autoresizesArchivedViewToFullSize`, `contentSizeForViewInPopover`, `explicitStoryboardIdentifier`, `extendsLayoutUnderBottomBars`, `extendsLayoutUnderTopBars`, `freeformSize`, `isDesignatedEntryPoint`, `keyCommands`, `nibName`, `useStoryboardIdentifierAsRestorationIdentifier`

**`visualEffectView`** (view)

* **Not tested** (3): `blurEffectStyle`, `vibrancy`, `vibrancyEffectStyle`

**`webView`** (view)

* **Refused** (2): `dataDetectorTypes`, `scalesPageToFit`
* **Not tested** (9): `allowsInlineMediaPlayback`, `gapBetweenPages`, `keyboardDisplayRequiresUserAction`, `mediaPlaybackAllowsAirPlay`, `mediaPlaybackRequiresUserAction`, `pageLength`, `paginationBreakingMode`, `paginationMode`, `suppressesIncrementalRendering`

**`window`** (view)

* **Not tested** (2): `resizesToFullScreen`, `visibleAtLaunch`

**`wkWebView`** (view)

* **Refused** (4): `allowsBackForwardNavigationGestures`, `allowsLinkPreview`, `customUserAgent`, `findInteractionEnabled`
* **Not tested** (11): `allowsAirPlayForMediaPlayback`, `allowsInlineMediaPlayback`, `allowsPictureInPictureMediaPlayback`, `applicationNameForUserAgent`, `dataDetectorTypes`, `javaScriptCanOpenWindowsAutomatically`, `javaScriptEnabled`, `mediaTypesRequiringUserActionForPlayback`, `minimumFontSize`, `selectionGranularity`, `supportIncrementalRendering`

## Segues

* **Refused** (1): `popoverPresentation`
* **Same** (8): `show`, `showDetail`, `presentation`, `embed`, `push`, `modal`, `custom`, `unwind`

## Layout attributes of a constraint

* **Same** (20): `left`, `right`, `top`, `bottom`, `leading`, `trailing`, `width`, `height`, `centerX`, `centerY`, `baseline`, `firstBaseline`, `leftMargin`, `rightMargin`, `topMargin`, `bottomMargin`, `leadingMargin`, `trailingMargin`, `centerXWithinMargins`, `centerYWithinMargins`

## Control events of an action

* **Same** (15): `touchDown`, `touchDownRepeat`, `touchDragInside`, `touchDragOutside`, `touchDragEnter`, `touchDragExit`, `touchUpInside`, `touchUpOutside`, `touchCancel`, `valueChanged`, `primaryActionTriggered`, `editingDidBegin`, `editingChanged`, `editingDidEnd`, `editingDidEndOnExit`

## Runtime attribute types

* **Same** (10): `boolean`, `number`, `string`, `point`, `size`, `rect`, `range`, `color`, `image`, `nil`

## Types and states of a button

* **Same** (11): `system`, `detailDisclosure`, `infoLight`, `infoDark`, `contactAdd`, `close`, `normal`, `highlighted`, `disabled`, `selected`, `focused`

## Other features

* **Differs** (1): custom font
* **Refused** (2): font for a size class, constraint to the keyboard
* **Same** (14): accessibility label, attributed text, font of a text style, font weight, system colour, menu of a button, constraint to the safe area, constraint with a multiplier and a priority, constraint that is an inequality, `outlet`, outlet collection, custom class of a view, static table cells, table cell to reuse

## Kinds of set in an asset catalogue

* **Refused** (19): `arresourcegroup`, `brandassets`, `cubetextureset`, `dataset`, `glyphset`, `iconbadgeset`, `iconset`, `iconstack`, `iconstackgroup`, `imagestack`, `launchimage`, `modelset`, `sidebariconset`, `solidimagestack`, `spriteatlas`, `stickerpack`, `stickersiconset`, `symbolset`, `textureset`
* **Same** (3): `appiconset`, `colorset`, `imageset`

## Files that a compiler of Xcode reads

* **Not known** (1): `.nib~` (IBPostprocessor)
* **Refused** (20): `.aimodel` (AIModel), `.air` (MetalLinker), `.atlas` (GenerateTextureAtlas), `.dae` (SceneKitTools), `.defs` (MiG), `.imagecatalog` (AssetCatalogCompiler), `.intentdefinition` (Intents), `.metal` (MetalCompiler), `.mig` (MiG), `.mlkitmodel` (CoreML), `.mlmodel` (CoreML), `.mlpackage` (CoreML), `.referenceobject` (ReferenceObject), `.rkassets` (RealityAssets), `.skybox` (CompileSkybox), `.xcappextensionpoints` (XCAppExtensionPoints), `.xcdatamodel` (CoreData), `.xcdatamodeld` (CoreData), `.xcmappingmodel` (CoreData), `.xcstickers` (AssetCatalogCompiler)
* **Known** (28): `.C` (Clang, DefaultCompiler), `.M` (Clang, DefaultCompiler), `.c` (Clang, DefaultCompiler), `.c++` (Clang, DefaultCompiler), `.cc` (Clang, DefaultCompiler), `.cp` (Clang, DefaultCompiler), `.cpp` (Clang, DefaultCompiler), `.cxx` (Clang, DefaultCompiler), `.dict` (CopyPlistFile), `.docc` (Documentation), `.icon` (AssetCatalogCompiler), `.m` (Clang, DefaultCompiler), `.mm` (Clang, DefaultCompiler), `.nib` (IBPostprocessor), `.plist` (CopyPlistFile), `.png` (CopyPNGFile), `.s` (Clang, DefaultCompiler), `.scnassets` (SceneKitTools), `.scncache` (SceneKitTools), `.storyboard` (IBStoryboardCompiler), `.storyboardc` (IBStoryboardLinker, IBStoryboardPostprocessor), `.strings` (CopyStringsFile), `.stringsdict` (CopyStringsFile), `.swift` (Swift), `.tcc` (Clang, DefaultCompiler), `.xcassets` (AssetCatalogCompiler), `.xcstrings` (XCStrings), `.xib` (IBCompiler)

## Product types

* **Refused** (15): `com.apple.product-type.app-extension`, `com.apple.product-type.app-extension.messages`, `com.apple.product-type.app-extension.messages-sticker-pack`, `com.apple.product-type.application.messages`, `com.apple.product-type.application.on-demand-install-capable`, `com.apple.product-type.bundle`, `com.apple.product-type.bundle.external-test`, `com.apple.product-type.bundle.ui-testing`, `com.apple.product-type.extensionkit-extension`, `com.apple.product-type.in-app-purchase-content`, `com.apple.product-type.metal-library`, `com.apple.product-type.objfile`, `com.apple.product-type.pluginkit-plugin`, `org.swift.product-type.common.object`, `org.swift.product-type.library.object`
* **Known** (8): `com.apple.product-type.application`, `com.apple.product-type.bundle.unit-test`, `com.apple.product-type.framework`, `com.apple.product-type.framework.static`, `com.apple.product-type.library.dynamic`, `com.apple.product-type.library.static`, `com.apple.product-type.tool`, `org.swift.product-type.library.static`

## Options of `xcodebuild`

* **Refused** (104): `-allowProvisioningDeviceRegistration`, `-allowProvisioningUpdates`, `-alltargets`, `-arch`, `-architecture`, `-authenticationKeyID`, `-authenticationKeyIssuerID`, `-authenticationKeyPath`, `-checkFirstLaunchStatus`, `-clonedSourcePackagesDirPath`, `-codesizeProfileOutputDir`, `-collect-test-diagnostics`, `-convert-project`, `-create-xcframework`, `-default-test-execution-time-allowance`, `-defaultLanguage`, `-defaultPackageRegistryURL`, `-deleteComponent`, `-destination-timeout`, `-disableAutomaticPackageResolution`, `-disablePackageRepositoryCache`, `-downloadAllPlatforms`, `-downloadComponent`, `-downloadPlatform`, `-enableAddressSanitizer`, `-enableCodeCoverage`, `-enableCodesizeProfile`, `-enablePerformanceTestsDiagnostics`, `-enableThreadSanitizer`, `-enableUndefinedBehaviorSanitizer`, `-enumerate-tests`, `-exportArchive`, `-exportLanguage`, `-exportLocalizations`, `-exportNotarizedApp`, `-exportOptionsPlist`, `-exportPath`, `-find-executable`, `-find-library`, `-help`, `-hideShellScriptEnvironment`, `-importComponent`, `-importLocalizations`, `-importPath`, `-importPlatform`, `-jobs`, `-json`, `-license`, `-localizationPath`, `-maximum-concurrent-test-device-destinations`, `-maximum-concurrent-test-simulator-destinations`, `-maximum-parallel-testing-workers`, `-maximum-test-execution-time-allowance`, `-modelCode`, `-only-test-configuration`, `-only-testing`, `-onlyUsePackageVersionsFromResolvedFile`, `-osVersion`, `-packageAuthorizationProvider`, `-packageCachePath`, `-packageDependencySCMToRegistryTransformation`, `-packageFingerprintPolicy`, `-packageSigningEntityPolicy`, `-parallel-testing-enabled`, `-parallel-testing-worker-count`, `-parallelizeTargets`, `-platform`, `-prepareDeviceSupport`, `-resolvePackageDependencies`, `-resultBundlePath`, `-resultBundleVersion`, `-resultStreamPath`, `-retry-tests-on-failure`, `-run-tests-until-failure`, `-runFirstLaunch`, `-scmProvider`, `-showBuildSettingsForIndex`, `-showBuildTimingSummary`, `-showComponent`, `-showTestPlans`, `-showdestinations`, `-showsdks`, `-skip-test-configuration`, `-skip-testing`, `-skipMacroValidation`, `-skipPackagePluginValidation`, `-skipPackageSignatureValidation`, `-skipPackageUpdates`, `-skipUnavailableActions`, `-test-enumeration-format`, `-test-enumeration-output-path`, `-test-enumeration-style`, `-test-iterations`, `-test-repetition-relaunch-enabled`, `-test-timeouts-enabled`, `-testLanguage`, `-testPlan`, `-testProductsPath`, `-testRegion`, `-toolchain`, `-usage`, `-verbose`, `-xcconfig`, `-xctestrun`
* **Known** (13): `-archivePath`, `-configuration`, `-derivedDataPath`, `-destination`, `-list`, `-project`, `-quiet`, `-scheme`, `-sdk`, `-showBuildSettings`, `-target`, `-version`, `-workspace`

## Build settings that Xcode writes into a new project

* **Refused** (1): `COPY_PHASE_STRIP`
* **No effect** (13): `ASSETCATALOG_COMPILER_GENERATE_SWIFT_ASSET_SYMBOL_EXTENSIONS`, `CLANG_ANALYZER_NONNULL`, `CLANG_ANALYZER_NUMBER_OBJECT_CONVERSION`, `ENABLE_PREVIEWS`, `ENABLE_USER_SCRIPT_SANDBOXING`, `LOCALIZATION_PREFERS_STRING_CATALOGS`, `MODULE_VERIFIER_SUPPORTED_LANGUAGES`, `MODULE_VERIFIER_SUPPORTED_LANGUAGE_STANDARDS`, `MTL_ENABLE_DEBUG_INFO`, `MTL_FAST_MATH`, `RUN_CLANG_STATIC_ANALYZER`, `STRING_CATALOG_GENERATE_SYMBOLS`, `SWIFT_EMIT_LOC_STRINGS`
* **Known** (70): `ALWAYS_SEARCH_USER_PATHS`, `ASSETCATALOG_COMPILER_APPICON_NAME`, `ASSETCATALOG_COMPILER_GLOBAL_ACCENT_COLOR_NAME`, `BUILD_LIBRARY_FOR_DISTRIBUTION`, `CLANG_CXX_LANGUAGE_STANDARD`, `CLANG_ENABLE_MODULES`, `CLANG_ENABLE_OBJC_ARC`, `CLANG_ENABLE_OBJC_WEAK`, `CLANG_WARN_BLOCK_CAPTURE_AUTORELEASING`, `CLANG_WARN_BOOL_CONVERSION`, `CLANG_WARN_COMMA`, `CLANG_WARN_CONSTANT_CONVERSION`, `CLANG_WARN_DEPRECATED_OBJC_IMPLEMENTATIONS`, `CLANG_WARN_DIRECT_OBJC_ISA_USAGE`, `CLANG_WARN_DOCUMENTATION_COMMENTS`, `CLANG_WARN_EMPTY_BODY`, `CLANG_WARN_ENUM_CONVERSION`, `CLANG_WARN_INFINITE_RECURSION`, `CLANG_WARN_INT_CONVERSION`, `CLANG_WARN_NON_LITERAL_NULL_CONVERSION`, `CLANG_WARN_OBJC_IMPLICIT_RETAIN_SELF`, `CLANG_WARN_OBJC_LITERAL_CONVERSION`, `CLANG_WARN_OBJC_ROOT_CLASS`, `CLANG_WARN_QUOTED_INCLUDE_IN_FRAMEWORK_HEADER`, `CLANG_WARN_RANGE_LOOP_ANALYSIS`, `CLANG_WARN_STRICT_PROTOTYPES`, `CLANG_WARN_SUSPICIOUS_MOVE`, `CLANG_WARN_UNGUARDED_AVAILABILITY`, `CLANG_WARN_UNREACHABLE_CODE`, `CLANG_WARN__DUPLICATE_METHOD_MATCH`, `CURRENT_PROJECT_VERSION`, `DEBUG_INFORMATION_FORMAT`, `DEFINES_MODULE`, `DYLIB_COMPATIBILITY_VERSION`, `DYLIB_CURRENT_VERSION`, `DYLIB_INSTALL_NAME_BASE`, `ENABLE_MODULE_VERIFIER`, `ENABLE_NS_ASSERTIONS`, `ENABLE_STRICT_OBJC_MSGSEND`, `ENABLE_TESTABILITY`, `GCC_C_LANGUAGE_STANDARD`, `GCC_DYNAMIC_NO_PIC`, `GCC_NO_COMMON_BLOCKS`, `GCC_OPTIMIZATION_LEVEL`, `GCC_PREPROCESSOR_DEFINITIONS`, `GCC_WARN_64_TO_32_BIT_CONVERSION`, `GCC_WARN_ABOUT_RETURN_TYPE`, `GCC_WARN_UNDECLARED_SELECTOR`, `GCC_WARN_UNINITIALIZED_AUTOS`, `GCC_WARN_UNUSED_FUNCTION`, `GCC_WARN_UNUSED_VARIABLE`, `GENERATE_INFOPLIST_FILE`, `INFOPLIST_FILE`, `INSTALL_PATH`, `MARKETING_VERSION`, `ONLY_ACTIVE_ARCH`, `PRODUCT_BUNDLE_IDENTIFIER`, `PRODUCT_NAME`, `SKIP_INSTALL`, `SWIFT_ACTIVE_COMPILATION_CONDITIONS`, `SWIFT_APPROACHABLE_CONCURRENCY`, `SWIFT_COMPILATION_MODE`, `SWIFT_DEFAULT_ACTOR_ISOLATION`, `SWIFT_INSTALL_MODULE`, `SWIFT_INSTALL_OBJC_HEADER`, `SWIFT_OPTIMIZATION_LEVEL`, `SWIFT_UPCOMING_FEATURE_MEMBER_IMPORT_VISIBILITY`, `SWIFT_VERSION`, `VERSIONING_SYSTEM`, `VERSION_INFO_PREFIX`

## All build settings

The names are in `crates/inventory/apple.tsv`.

| Specification | Settings | Known |
| --- | ---: | ---: |
| AIModel | 1 | 0 |
| AppIntentsMetadata | 21 | 1 |
| AppIntentsNLTraining | 3 | 0 |
| AppShortcutStringsMetadata | 3 | 0 |
| AssetCatalogCompiler | 45 | 5 |
| BuiltInCompilers | 5 | 0 |
| Clang | 311 | 164 |
| ClangStatCache | 1 | 0 |
| ClangSymbolExtractor | 21 | 0 |
| ClangVerifier | 13 | 2 |
| CodeSign | 5 | 1 |
| CompileSkybox | 2 | 1 |
| CopyPNGFile | 2 | 1 |
| CopyPlistFile | 2 | 0 |
| CopyStringsFile | 4 | 0 |
| CoreBuildSystem | 385 | 99 |
| CoreData | 10 | 0 |
| CoreML | 11 | 0 |
| Cpp | 3 | 0 |
| DarwinLibtool | 2 | 0 |
| Documentation | 25 | 0 |
| Embedded-Device | 1 | 0 |
| Embedded-Simulator | 2 | 0 |
| GenerateAppPlaygroundAssetCatalog | 7 | 0 |
| GenerateTextureAtlas | 3 | 0 |
| IBCompiler | 17 | 0 |
| IBPostprocessor | 1 | 0 |
| IBStoryboardCompiler | 12 | 0 |
| IBStoryboardPostprocessor | 1 | 0 |
| InfoPlistUtility | 1 | 0 |
| Intents | 1 | 0 |
| Ld | 64 | 12 |
| Lex | 5 | 0 |
| Libtool | 9 | 0 |
| MetalCompiler | 21 | 0 |
| MetalLinker | 5 | 0 |
| MiG | 3 | 0 |
| NativeBuildSystem | 91 | 20 |
| ObjectLibraryAssembler | 1 | 0 |
| PBXCp | 11 | 0 |
| ReferenceObject | 1 | 0 |
| SceneKitTools | 1 | 0 |
| Swift | 130 | 67 |
| SwiftBuildSettings | 3 | 0 |
| TAPI | 29 | 0 |
| XCStrings | 2 | 0 |
| Yacc | 3 | 0 |
| iOSDevice | 5 | 0 |
| swift-stdlib-tool | 15 | 1 |

* **Refused** (161): `ASSETCATALOG_COMPILER_ALTERNATE_APPICON_NAMES`, `ASSETCATALOG_COMPILER_INCLUDED_LANGUAGES`, `ASSETCATALOG_COMPILER_INCLUDE_ALL_APPICON_ASSETS`, `ASSETCATALOG_COMPILER_LAUNCHIMAGE_NAME`, `ASSETCATALOG_COMPILER_OPTIMIZATION`, `ASSETCATALOG_COMPILER_STANDALONE_ICON_BEHAVIOR`, `ASSETCATALOG_FILTER_FOR_DEVICE_MODEL`, `ASSETCATALOG_FILTER_FOR_DEVICE_OS_VERSION`, `ASSETCATALOG_FILTER_FOR_THINNING_DEVICE_CONFIGURATION`, `ASSETCATALOG_LIGHTWEIGHT_ASSET_RUNTIME_MODE`, `ASSETCATALOG_OTHER_FLAGS`, `RESOURCES_TARGETED_DEVICE_FAMILY`, `RESOURCES_UI_FRAMEWORK_FAMILY`, `ARC_LINKER_ARG_LINKER_DRIVER`, `CLANG_ADDRESS_SANITIZER`, `CLANG_CLANG_COVERAGE_MAPPING_LINKER_ARGS`, `CLANG_COVERAGE_MAPPING`, `CLANG_COVERAGE_MAPPING_LINKER_ARGS`, `CLANG_ENABLE_CPLUSPLUS_TYPED_ALLOCATOR_SUPPORT`, `CLANG_ENABLE_C_TYPED_ALLOCATOR_SUPPORT`, `CLANG_INSTRUMENT_FOR_OPTIMIZATION_PROFILING`, `CLANG_LIBFUZZER`, `CLANG_MEMORY_TAGGING_ADDRESS_SANITIZER`, `CLANG_MODULE_LSV`, `CLANG_SANITIZER_COVERAGE`, `CLANG_SCUDO_SANITIZER`, `CLANG_THREAD_SANITIZER`, `CLANG_TOOLCHAIN_FLAGS`, `CLANG_UNDEFINED_BEHAVIOR_SANITIZER`, `CLANG_USE_OPTIMIZATION_PROFILE`, `GCC_GENERATE_TEST_COVERAGE_FILES`, `GCC_INPUT_FILETYPE`, `GCC_INSTRUMENT_PROGRAM_FLOW_ARCS`, `LLVM_LTO`, `OTHER_CODE_SIGN_FLAGS`, `PLIST_FILE_OUTPUT_FORMAT`, `STRINGS_FILE_INPUT_ENCODING`, `STRINGS_FILE_OUTPUT_ENCODING`, `STRINGS_FILE_OUTPUT_FILENAME`, `ADDITIONAL_SDKS`, `ALTERNATE_GROUP`, `ALTERNATE_MODE`, `ALTERNATE_OWNER`, `ALTERNATE_PERMISSIONS_FILES`, `APPLY_RULES_IN_COPY_FILES`, `APPLY_RULES_IN_COPY_HEADERS`, `AUTOMATICALLY_MERGE_DEPENDENCIES`, `BUILD_ONLY_KNOWN_LOCALIZATIONS`, `BUILD_VARIANTS`, `BUNDLE_LOADER`, `CC`, `CODE_SIGN_INJECT_BASE_ENTITLEMENTS`, `COPY_HEADERS_RUN_UNIFDEF`, `COPY_PHASE_STRIP`, `CREATE_INFOPLIST_SECTION_IN_BINARY`, `C_COMPILER_LAUNCHER`, `DEPLOYMENT_LOCATION`, `ENABLE_DEFAULT_HEADER_SEARCH_PATHS`, `ENABLE_DEFAULT_SEARCH_PATHS`, `ENABLE_POINTER_AUTHENTICATION`, `ENABLE_SDK_IMPORTS`, `ENTITLEMENTS_DESTINATION`, `EXCLUDED_ARCHS`, `EXCLUDED_EXPLICIT_TARGET_DEPENDENCIES`, `EXECUTABLE_EXTENSION`, `GENERATE_PRELINK_OBJECT_FILE`, `INCLUDED_EXPLICIT_TARGET_DEPENDENCIES`, `INCLUDED_RECURSIVE_SEARCH_PATH_SUBDIRECTORIES`, `INFOPLIST_EXPAND_BUILD_SETTINGS`, `INFOPLIST_OUTPUT_FORMAT`, `INFOPLIST_PREPROCESS`, `INSTALL_GROUP`, `INSTALL_MODE_FLAG`, `INSTALL_OWNER`, `LAUNCH_CONSTRAINT_PARENT`, `LAUNCH_CONSTRAINT_RESPONSIBLE`, `LAUNCH_CONSTRAINT_SELF`, `LD_GENERATE_MAP_FILE`, `LD_SHARED_CACHE_ELIGIBLE`, `LIBRARY_LOAD_CONSTRAINT`, `MAKE_MERGEABLE`, `MERGEABLE_LIBRARY`, `MERGED_BINARY_TYPE`, `MERGE_LINKED_LIBRARIES`, `OTHER_LIBTOOLFLAGS`, `PRELINK_FLAGS`, `PRELINK_LIBS`, `REMOVE_CVS_FROM_RESOURCES`, `REMOVE_GIT_FROM_RESOURCES`, `REMOVE_HG_FROM_RESOURCES`, `REMOVE_SVN_FROM_RESOURCES`, `SECTORDER_FLAGS`, `TOOLCHAINS`, `RUN_DOCUMENTATION_COMPILER`, `IBC_COCOATOUCH_COMPILER_MODE`, `IBC_COMPILER_AUTO_ACTIVATE_CUSTOM_FONTS`, `IBC_FLATTEN_NIBS`, `IBC_MODULE`, `IBC_OTHER_FLAGS`, `IBC_REGIONS_AND_STRINGS_FILES`, `RESOURCES_PLATFORM_NAME`, `IBSC_COCOATOUCH_COMPILER_MODE`, `IBSC_COMPILER_AUTO_ACTIVATE_CUSTOM_FONTS`, `IBSC_FLATTEN_NIBS`, `IBSC_MODULE`, `IBSC_OTHER_FLAGS`, `IBSC_REGIONS_AND_STRINGS_FILES`, `CODE_SIGN_RESOURCE_RULES_IN_BUNDLE`, `ALL_OTHER_LDFLAGS`, `ALTERNATE_LINKER`, `ALTERNATE_LINKER_PATH`, `CLANG_ALTERNATE_LINKER`, `CLANG_ALTERNATE_LINKER_PATH`, `CLANG_LD_SCUDO_SANITIZER`, `CLANG_LD_THREAD_SANITIZER`, `CLANG_MACH_O_TYPE`, `CLANG_RESOURCE_DIR_CLANG`, `CLANG_SYSROOT_LINKER_INPUT`, `CLANG_SYSTEM_FRAMEWORK_SEARCH_PATHS`, `LD_ADDITIONAL_DEPLOYMENT_TARGET_FLAGS`, `LD_ADDRESS_SANITIZER`, `LD_ADD_MERGEABLE_DEBUG_HOOK`, `LD_FUZZER`, `LD_MAKE_MERGEABLE`, `LD_OBJC_RUNTIME_ARGS`, `LD_SCUDO_SANITIZER`, `LD_SKIP_MERGEABLE_LIBRARY_BUNDLE_HOOK`, `LD_THREAD_SANITIZER`, `LINKER_DRIVER`, `PRODUCT_TYPE_FRAMEWORK_SEARCH_PATHS`, `PRODUCT_TYPE_LIBRARY_SEARCH_PATHS`, `ALL_OTHER_LIBTOOLFLAGS`, `LIBTOOL`, `EXECUTABLE_VARIANT_SUFFIX`, `GLOBAL_CFLAGS`, `LD_FLAGS`, `OPTIMIZATION_CFLAGS`, `OTHER_PRECOMP_CFLAGS`, `PKGINFO_PATH`, `PREFIX_HEADER`, `WRAPPER_PREFIX`, `PBXCP_EXCLUDE_SUBPATHS`, `PBXCP_INCLUDE_ONLY_SUBPATHS`, `PBXCP_STRIP_SUBPATHS`, `PBXCP_STRIP_UNSIGNED_BINARIES`, `REMOVE_HEADER_DIRECTORIES`, `CLANG_RESOURCE_DIR`, `SWIFT_ADDRESS_SANITIZER`, `SWIFT_DEPLOYMENT_TARGET`, `SWIFT_EXEC`, `SWIFT_LIBFUZZER`, `SWIFT_LIBRARY_PATH`, `SWIFT_LTO`, `SWIFT_MEMORY_TAGGING_ADDRESS_SANITIZER`, `SWIFT_SCUDO_SANITIZER`, `SWIFT_TARGET_TRIPLE`, `SWIFT_THREAD_SANITIZER`, `SWIFT_TOOLCHAIN_FLAGS`, `XCSTRINGS_LANGUAGES_TO_COMPILE`, `OTHER_SWIFT_STDLIB_TOOL_FLAGS`, `PRODUCT_TYPE_SWIFT_STDLIB_TOOL_FLAGS`
* **Known** (374): `ARCHS`, `ASSETCATALOG_COMPILER_APPICON_NAME`, `ASSETCATALOG_COMPILER_GENERATE_ASSET_SYMBOLS`, `ASSETCATALOG_COMPILER_GLOBAL_ACCENT_COLOR_NAME`, `ASSETCATALOG_COMPILER_WIDGET_BACKGROUND_COLOR_NAME`, `DEVELOPMENT_LANGUAGE`, `CLANG_ALLOW_NON_MODULAR_INCLUDES_IN_FRAMEWORK_MODULES`, `CLANG_BOUNDS_SAFETY_BRINGUP_MISSING_CHECKS`, `CLANG_BOUNDS_SAFETY_BRINGUP_MISSING_CHECKS_OPT_OUTS`, `CLANG_BOUNDS_SAFETY_SOFT_TRAPS`, `CLANG_CXX_LANGUAGE_STANDARD`, `CLANG_CXX_LIBRARY`, `CLANG_CXX_STANDARD_LIBRARY_HARDENING`, `CLANG_DEBUG_INFORMATION_LEVEL`, `CLANG_DISABLE_CXX_MODULES`, `CLANG_ENABLE_APP_EXTENSION`, `CLANG_ENABLE_BOUNDS_ATTRIBUTES`, `CLANG_ENABLE_BOUNDS_SAFETY`, `CLANG_ENABLE_CPP_STATIC_DESTRUCTORS`, `CLANG_ENABLE_MODULES`, `CLANG_ENABLE_OBJC_ARC`, `CLANG_ENABLE_OBJC_ARC_EXCEPTIONS`, `CLANG_ENABLE_OBJC_WEAK`, `CLANG_ENABLE_SECURITY_COMPILER_WARNINGS`, `CLANG_ENABLE_STACK_ZERO_INIT`, `CLANG_LINK_OBJC_RUNTIME`, `CLANG_MODULES_AUTOLINK`, `CLANG_MODULES_DISABLE_PRIVATE_WARNING`, `CLANG_MODULES_IGNORE_MACROS`, `CLANG_OMIT_FRAME_POINTERS`, `CLANG_TRIVIAL_AUTO_VAR_INIT`, `CLANG_UNDEFINED_BEHAVIOR_SANITIZER_TRAP_ON_SECURITY_ISSUES`, `CLANG_UNDEFINED_BEHAVIOR_SANITIZER_TRAP_ON_SECURITY_ISSUES_OPT`, `CLANG_WARN_ASSIGN_ENUM`, `CLANG_WARN_ATOMIC_IMPLICIT_SEQ_CST`, `CLANG_WARN_BLOCK_CAPTURE_AUTORELEASING`, `CLANG_WARN_BOOL_CONVERSION`, `CLANG_WARN_COMMA`, `CLANG_WARN_COMPLETION_HANDLER_MISUSE`, `CLANG_WARN_CONSTANT_CONVERSION`, `CLANG_WARN_CXX0X_EXTENSIONS`, `CLANG_WARN_DELETE_NON_VIRTUAL_DTOR`, `CLANG_WARN_DEPRECATED_OBJC_IMPLEMENTATIONS`, `CLANG_WARN_DIRECT_OBJC_ISA_USAGE`, `CLANG_WARN_DOCUMENTATION_COMMENTS`, `CLANG_WARN_EMPTY_BODY`, `CLANG_WARN_ENUM_CONVERSION`, `CLANG_WARN_FLOAT_CONVERSION`, `CLANG_WARN_FRAMEWORK_INCLUDE_PRIVATE_FROM_PUBLIC`, `CLANG_WARN_IMPLICIT_FALLTHROUGH`, `CLANG_WARN_IMPLICIT_SIGN_CONVERSION`, `CLANG_WARN_INFINITE_RECURSION`, `CLANG_WARN_INT_CONVERSION`, `CLANG_WARN_MISSING_NOESCAPE`, `CLANG_WARN_NON_LITERAL_NULL_CONVERSION`, `CLANG_WARN_NULLABLE_TO_NONNULL_CONVERSION`, `CLANG_WARN_OBJC_EXPLICIT_OWNERSHIP_TYPE`, `CLANG_WARN_OBJC_IMPLICIT_ATOMIC_PROPERTIES`, `CLANG_WARN_OBJC_IMPLICIT_RETAIN_SELF`, `CLANG_WARN_OBJC_INTERFACE_IVARS`, `CLANG_WARN_OBJC_LITERAL_CONVERSION`, `CLANG_WARN_OBJC_MISSING_PROPERTY_SYNTHESIS`, `CLANG_WARN_OBJC_REPEATED_USE_OF_WEAK`, `CLANG_WARN_OBJC_ROOT_CLASS`, `CLANG_WARN_PRAGMA_PACK`, `CLANG_WARN_PRIVATE_MODULE`, `CLANG_WARN_QUOTED_INCLUDE_IN_FRAMEWORK_HEADER`, `CLANG_WARN_RANGE_LOOP_ANALYSIS`, `CLANG_WARN_SEMICOLON_BEFORE_METHOD_BODY`, `CLANG_WARN_STRICT_PROTOTYPES`, `CLANG_WARN_SUSPICIOUS_IMPLICIT_CONVERSION`, `CLANG_WARN_SUSPICIOUS_MOVE`, `CLANG_WARN_UNGUARDED_AVAILABILITY`, `CLANG_WARN_UNREACHABLE_CODE`, `CLANG_WARN_UNSAFE_BUFFER_USAGE`, `CLANG_WARN_VEXING_PARSE`, `CLANG_WARN_XNU_TYPED_ALLOCATORS`, `CLANG_WARN__ARC_BRIDGE_CAST_NONARC`, `CLANG_WARN__DUPLICATE_METHOD_MATCH`, `CLANG_WARN__EXIT_TIME_DESTRUCTORS`, `ENABLE_APPLE_KEXT_CODE_GENERATION`, `ENABLE_NS_ASSERTIONS`, `ENABLE_STRICT_OBJC_MSGSEND`, `GCC_CHAR_IS_UNSIGNED_CHAR`, `GCC_C_LANGUAGE_STANDARD`, `GCC_DEBUG_INFORMATION_FORMAT`, `GCC_DEBUG_INFORMATION_VERSION`, `GCC_DYNAMIC_NO_PIC`, `GCC_ENABLE_ASM_KEYWORD`, `GCC_ENABLE_BUILTIN_FUNCTIONS`, `GCC_ENABLE_CPP_EXCEPTIONS`, `GCC_ENABLE_CPP_RTTI`, `GCC_ENABLE_EXCEPTIONS`, `GCC_ENABLE_FLOATING_POINT_LIBRARY_CALLS`, `GCC_ENABLE_KERNEL_DEVELOPMENT`, `GCC_ENABLE_OBJC_EXCEPTIONS`, `GCC_ENABLE_PASCAL_STRINGS`, `GCC_ENABLE_TRIGRAPHS`, `GCC_FAST_MATH`, `GCC_GENERATE_DEBUGGING_SYMBOLS`, `GCC_INLINES_ARE_PRIVATE_EXTERN`, `GCC_LINK_WITH_DYNAMIC_LIBRARIES`, `GCC_NO_COMMON_BLOCKS`, `GCC_OBJC_LEGACY_DISPATCH`, `GCC_OPTIMIZATION_LEVEL`, `GCC_PREFIX_HEADER`, `GCC_PREPROCESSOR_DEFINITIONS`, `GCC_PREPROCESSOR_DEFINITIONS_NOT_USED_IN_PRECOMPS`, `GCC_PRODUCT_TYPE_PREPROCESSOR_DEFINITIONS`, `GCC_REUSE_STRINGS`, `GCC_SHORT_ENUMS`, `GCC_STRICT_ALIASING`, `GCC_SYMBOLS_PRIVATE_EXTERN`, `GCC_THREADSAFE_STATICS`, `GCC_TREAT_IMPLICIT_FUNCTION_DECLARATIONS_AS_ERRORS`, `GCC_TREAT_INCOMPATIBLE_POINTER_TYPE_WARNINGS_AS_ERRORS`, `GCC_TREAT_WARNINGS_AS_ERRORS`, `GCC_UNROLL_LOOPS`, `GCC_USE_STANDARD_INCLUDE_SEARCHING`, `GCC_WARN_64_TO_32_BIT_CONVERSION`, `GCC_WARN_ABOUT_DEPRECATED_FUNCTIONS`, `GCC_WARN_ABOUT_INVALID_OFFSETOF_MACRO`, `GCC_WARN_ABOUT_MISSING_FIELD_INITIALIZERS`, `GCC_WARN_ABOUT_MISSING_NEWLINE`, `GCC_WARN_ABOUT_MISSING_PROTOTYPES`, `GCC_WARN_ABOUT_POINTER_SIGNEDNESS`, `GCC_WARN_ABOUT_RETURN_TYPE`, `GCC_WARN_ALLOW_INCOMPLETE_PROTOCOL`, `GCC_WARN_CHECK_SWITCH_STATEMENTS`, `GCC_WARN_FOUR_CHARACTER_CONSTANTS`, `GCC_WARN_HIDDEN_VIRTUAL_FUNCTIONS`, `GCC_WARN_INHIBIT_ALL_WARNINGS`, `GCC_WARN_INITIALIZER_NOT_FULLY_BRACKETED`, `GCC_WARN_MISSING_PARENTHESES`, `GCC_WARN_MULTIPLE_DEFINITION_TYPES_FOR_SELECTOR`, `GCC_WARN_NON_VIRTUAL_DESTRUCTOR`, `GCC_WARN_PEDANTIC`, `GCC_WARN_SHADOW`, `GCC_WARN_SIGN_COMPARE`, `GCC_WARN_STRICT_SELECTOR_MATCH`, `GCC_WARN_TYPECHECK_CALLS_TO_PRINTF`, `GCC_WARN_UNDECLARED_SELECTOR`, `GCC_WARN_UNINITIALIZED_AUTOS`, `GCC_WARN_UNKNOWN_PRAGMAS`, `GCC_WARN_UNUSED_FUNCTION`, `GCC_WARN_UNUSED_LABEL`, `GCC_WARN_UNUSED_PARAMETER`, `GCC_WARN_UNUSED_VALUE`, `GCC_WARN_UNUSED_VARIABLE`, `OTHER_CFLAGS`, `OTHER_CPLUSPLUSFLAGS`, `SDKROOT`, `WARNING_CFLAGS`, `_CLANG_ENABLE_TYPED_ALLOCATOR_SUPPORT_DEFAULT`, `_CLANG_ENABLE_TYPED_ALLOCATOR_SUPPORT_DEFAULT_ENHANCED_SECURITY_NO`, `_CLANG_ENABLE_TYPED_ALLOCATOR_SUPPORT_DEFAULT_ENHANCED_SECURITY_YES`, `_UNSAFE_BUFFER_USAGE_DEFAULT`, `_UNSAFE_BUFFER_USAGE_DEFAULT_ENABLE_SAFE_BUFFERS_NO`, `_UNSAFE_BUFFER_USAGE_DEFAULT_ENABLE_SAFE_BUFFERS_YES`, `__ENHANCED_SECURITY_OR_BOUNDS_SAFE_BUFFERS`, `__ENHANCED_SECURITY_OR_BOUNDS_SAFE_BUFFERS_NO_NO`, `__ENHANCED_SECURITY_OR_BOUNDS_SAFE_BUFFERS_NO_YES`, `__ENHANCED_SECURITY_OR_BOUNDS_SAFE_BUFFERS_YES_NO`, `__ENHANCED_SECURITY_OR_BOUNDS_SAFE_BUFFERS_YES_YES`, `__LIBRARY_HARDENING_DEFAULT_VALUE`, `__LIBRARY_HARDENING_DEFAULT_VALUE_OPT_LEVEL_0_ENHANCED_SECURITY_OR_BOUNDS_SAFE_BUFFERS_NO`, `__LIBRARY_HARDENING_DEFAULT_VALUE_OPT_LEVEL_0_ENHANCED_SECURITY_OR_BOUNDS_SAFE_BUFFERS_YES`, `__LIBRARY_HARDENING_DEFAULT_VALUE_OPT_LEVEL_1_ENHANCED_SECURITY_OR_BOUNDS_SAFE_BUFFERS_YES`, `__LIBRARY_HARDENING_DEFAULT_VALUE_OPT_LEVEL_2_ENHANCED_SECURITY_OR_BOUNDS_SAFE_BUFFERS_YES`, `__LIBRARY_HARDENING_DEFAULT_VALUE_OPT_LEVEL_3_ENHANCED_SECURITY_OR_BOUNDS_SAFE_BUFFERS_YES`, `ENABLE_MODULE_VERIFIER`, `TARGET_TEMP_DIR`, `CODE_SIGN_IDENTITY`, `PLATFORM_NAME`, `COMPRESS_PNG_FILES`, `ACTION`, `ALWAYS_SEARCH_USER_PATHS`, `APPLICATION_EXTENSION_API_ONLY`, `BUILD_DIR`, `BUILD_LIBRARY_FOR_DISTRIBUTION`, `BUILD_ROOT`, `BUILT_PRODUCTS_DIR`, `CODE_SIGNING_ALLOWED`, `CODE_SIGN_ENTITLEMENTS`, `CONFIGURATION`, `CONFIGURATION_BUILD_DIR`, `CURRENT_PROJECT_VERSION`, `DEAD_CODE_STRIPPING`, `DEBUG_INFORMATION_FORMAT`, `DEBUG_INFORMATION_VERSION`, `DEFAULT_COMPILER`, `DEFINES_MODULE`, `DEPLOYMENT_POSTPROCESSING`, `DEPLOYMENT_TARGET_SETTING_NAME`, `DERIVED_FILE_DIR`, `DERIVED_SOURCES_DIR`, `DEVELOPMENT_ASSET_PATHS`, `DEVELOPMENT_TEAM`, `DSTROOT`, `DYLIB_COMPATIBILITY_VERSION`, `DYLIB_CURRENT_VERSION`, `DYLIB_INSTALL_NAME_BASE`, `ENABLE_CPLUSPLUS_BOUNDS_SAFE_BUFFERS`, `ENABLE_C_BOUNDS_SAFETY`, `ENABLE_ENHANCED_SECURITY`, `ENABLE_SECURITY_COMPILER_WARNINGS`, `ENABLE_TESTABILITY`, `EXCLUDED_RECURSIVE_SEARCH_PATH_SUBDIRECTORIES`, `EXCLUDED_SOURCE_FILE_NAMES`, `EXECUTABLE_PREFIX`, `EXPORTED_SYMBOLS_FILE`, `FRAMEWORK_SEARCH_PATHS`, `FULL_PRODUCT_NAME`, `GCC_VERSION`, `GENERATE_INFOPLIST_FILE`, `GENERATE_INTERMEDIATE_TEXT_BASED_STUBS`, `GENERATE_PKGINFO_FILE`, `HEADER_SEARCH_PATHS`, `HOME`, `INCLUDED_SOURCE_FILE_NAMES`, `INFOPLIST_FILE`, `INIT_ROUTINE`, `INSTALL_PATH`, `LD_CLIENT_NAME`, `LD_DYLIB_ALLOWABLE_CLIENTS`, `LD_DYLIB_INSTALL_NAME`, `LD_ENVIRONMENT`, `LD_EXPORT_SYMBOLS`, `LD_NO_PIE`, `LD_RUNPATH_SEARCH_PATHS`, `LD_WARN_DUPLICATE_LIBRARIES`, `LIBRARY_SEARCH_PATHS`, `LINK_WITH_STANDARD_LIBRARIES`, `MACH_O_TYPE`, `MARKETING_VERSION`, `MODULEMAP_FILE`, `MODULEMAP_PRIVATE_FILE`, `MODULE_CACHE_DIR`, `OBJROOT`, `ONLY_ACTIVE_ARCH`, `ORDER_FILE`, `OTHER_LDFLAGS`, `PRIVATE_HEADERS_FOLDER_PATH`, `PRODUCT_BUNDLE_IDENTIFIER`, `PRODUCT_MODULE_NAME`, `PRODUCT_NAME`, `PROJECT_DIR`, `PROJECT_NAME`, `PUBLIC_HEADERS_FOLDER_PATH`, `REEXPORTED_FRAMEWORK_NAMES`, `REEXPORTED_LIBRARY_NAMES`, `REEXPORTED_LIBRARY_PATHS`, `REMOVE_HEADERS_FROM_EMBEDDED_BUNDLES`, `SKIP_INSTALL`, `SOURCE_ROOT`, `SRCROOT`, `STRIP_INSTALLED_PRODUCT`, `SUPPRESS_WARNINGS`, `SYMROOT`, `SYSTEM_FRAMEWORK_SEARCH_PATHS`, `SYSTEM_HEADER_SEARCH_PATHS`, `TARGET_BUILD_DIR`, `TARGET_NAME`, `TEMP_DIR`, `TEST_HOST`, `UNEXPORTED_SYMBOLS_FILE`, `USER_HEADER_SEARCH_PATHS`, `VALID_ARCHS`, `VERSIONING_SYSTEM`, `VERSION_INFO_EXPORT_DECL`, `VERSION_INFO_FILE`, `VERSION_INFO_PREFIX`, `VERSION_INFO_SUFFIX`, `WRAPPER_EXTENSION`, `CLANG_LD_EXPORT_GLOBAL_SYMBOLS`, `CLANG_LD_SUPPRESS_WARNINGS`, `CLANG_LINK_WITH_STANDARD_LIBRARIES`, `LD_DONT_RUN_DEDUPLICATION`, `LD_ENTRY_POINT`, `LD_EXPORT_GLOBAL_SYMBOLS`, `LD_OPTIMIZATION_LEVEL`, `LD_SUPPRESS_WARNINGS`, `SWIFTC_LD_EXPORT_GLOBAL_SYMBOLS`, `SWIFTC_LD_SUPPRESS_WARNINGS`, `SWIFTC_LINK_WITH_STANDARD_LIBRARIES`, `SWIFT_RESOURCE_DIR`, `CODESIGNING_FOLDER_PATH`, `CONTENTS_FOLDER_PATH`, `CURRENT_ARCH`, `CURRENT_VARIANT`, `DERIVED_FILES_DIR`, `EXECUTABLE_FOLDER_PATH`, `EXECUTABLE_NAME`, `EXECUTABLE_PATH`, `EXECUTABLE_SUFFIX`, `FRAMEWORKS_FOLDER_PATH`, `INFOPLIST_PATH`, `MODULES_FOLDER_PATH`, `PLUGINS_FOLDER_PATH`, `PRODUCT_TYPE`, `REMOVE_STATIC_EXECUTABLES_FROM_EMBEDDED_BUNDLES`, `TARGETED_DEVICE_FAMILY`, `UNLOCALIZED_RESOURCES_FOLDER_PATH`, `VERSION_INFO_STRING`, `WRAPPER_NAME`, `WRAPPER_SUFFIX`, `OTHER_SWIFT_FLAGS`, `SWIFT_ACTIVE_COMPILATION_CONDITIONS`, `SWIFT_APPROACHABLE_CONCURRENCY`, `SWIFT_BRIDGING_HEADER_IS_INTERNAL`, `SWIFT_CLANG_CXX_LANGUAGE_STANDARD`, `SWIFT_CLANG_CXX_STANDARD_LIBRARY_HARDENING`, `SWIFT_COMPILATION_MODE`, `SWIFT_CROSS_MODULE_OPTIMIZATION`, `SWIFT_DEBUG_INFORMATION_FORMAT`, `SWIFT_DEBUG_INFORMATION_VERSION`, `SWIFT_DEFAULT_ACTOR_ISOLATION`, `SWIFT_DISABLE_SAFETY_CHECKS`, `SWIFT_ENABLE_APP_EXTENSION`, `SWIFT_ENABLE_BARE_SLASH_REGEX`, `SWIFT_ENABLE_EMBEDDED`, `SWIFT_ENABLE_LAYOUT_STRING_VALUE_WITNESSES`, `SWIFT_ENABLE_LIBRARY_EVOLUTION`, `SWIFT_ENABLE_OPAQUE_TYPE_ERASURE`, `SWIFT_ENABLE_TESTABILITY`, `SWIFT_ENFORCE_EXCLUSIVE_ACCESS`, `SWIFT_EXPERIMENTAL_FEATURE_DEBUG_DESCRIPTION_MACRO`, `SWIFT_INCLUDE_PATHS`, `SWIFT_INSTALL_MODULE`, `SWIFT_INSTALL_OBJC_HEADER`, `SWIFT_MODULES_AUTOLINK`, `SWIFT_MODULE_ALIASES`, `SWIFT_MODULE_NAME`, `SWIFT_OBJC_BRIDGING_HEADER`, `SWIFT_OBJC_INTERFACE_HEADER_NAME`, `SWIFT_OBJC_INTEROP_MODE`, `SWIFT_OMIT_FRAME_POINTERS`, `SWIFT_OPTIMIZATION_LEVEL`, `SWIFT_PACKAGE_NAME`, `SWIFT_PRECOMPILE_BRIDGING_HEADER`, `SWIFT_REFLECTION_METADATA_LEVEL`, `SWIFT_SERIALIZE_DEBUGGING_OPTIONS`, `SWIFT_SKIP_AUTOLINKING_ALL_FRAMEWORKS`, `SWIFT_SKIP_AUTOLINKING_FRAMEWORKS`, `SWIFT_SKIP_AUTOLINKING_LIBRARIES`, `SWIFT_STRICT_CONCURRENCY`, `SWIFT_STRICT_MEMORY_SAFETY`, `SWIFT_SUPPRESS_WARNINGS`, `SWIFT_SYSTEM_INCLUDE_PATHS`, `SWIFT_TREAT_WARNINGS_AS_ERRORS`, `SWIFT_UPCOMING_FEATURE_6_0`, `SWIFT_UPCOMING_FEATURE_CONCISE_MAGIC_FILE`, `SWIFT_UPCOMING_FEATURE_DEPRECATE_APPLICATION_MAIN`, `SWIFT_UPCOMING_FEATURE_DISABLE_OUTWARD_ACTOR_ISOLATION`, `SWIFT_UPCOMING_FEATURE_DYNAMIC_ACTOR_ISOLATION`, `SWIFT_UPCOMING_FEATURE_EXISTENTIAL_ANY`, `SWIFT_UPCOMING_FEATURE_FORWARD_TRAILING_CLOSURES`, `SWIFT_UPCOMING_FEATURE_GLOBAL_ACTOR_ISOLATED_TYPES_USABILITY`, `SWIFT_UPCOMING_FEATURE_GLOBAL_CONCURRENCY`, `SWIFT_UPCOMING_FEATURE_IMPLICIT_OPEN_EXISTENTIALS`, `SWIFT_UPCOMING_FEATURE_IMPORT_OBJC_FORWARD_DECLS`, `SWIFT_UPCOMING_FEATURE_INFER_ISOLATED_CONFORMANCES`, `SWIFT_UPCOMING_FEATURE_INFER_SENDABLE_FROM_CAPTURES`, `SWIFT_UPCOMING_FEATURE_INTERNAL_IMPORTS_BY_DEFAULT`, `SWIFT_UPCOMING_FEATURE_ISOLATED_DEFAULT_VALUES`, `SWIFT_UPCOMING_FEATURE_MEMBER_IMPORT_VISIBILITY`, `SWIFT_UPCOMING_FEATURE_NONFROZEN_ENUM_EXHAUSTIVITY`, `SWIFT_UPCOMING_FEATURE_NONISOLATED_NONSENDING_BY_DEFAULT`, `SWIFT_UPCOMING_FEATURE_REGION_BASED_ISOLATION`, `SWIFT_VERSION`, `SWIFT_WARNINGS_AS_ERRORS_GROUPS`, `SWIFT_WARNINGS_AS_WARNINGS_GROUPS`, `SWIFT_WHOLE_MODULE_OPTIMIZATION`, `DEVELOPER_DIR`
