# Coverage

How much of what Apple's tools accept does `xcp` handle? This file is generated: do not
edit it. `make coverage` writes it again, on any machine, and a test fails when it is out
of date. What a gap means for an app is in [`LIMITATIONS.md`](LIMITATIONS.md), and what
comes next is in [`PLAN.md`](PLAN.md).

Measured against Xcode 27.2 (27B52).

| Area | Apple has | Same | Partly | Refused | Differs | Lost |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Storyboard elements | 71 | 13 | 0 | 58 | 0 | 0 |
| Settings of those elements | 380 | 139 | 4 | 237 | 0 | 0 |
| Segues | 9 | 8 | 0 | 1 | 0 | 0 |
| Layout attributes of a constraint | 20 | 20 | 0 | 0 | 0 | 0 |
| Control events of an action | 15 | 15 | 0 | 0 | 0 | 0 |
| Runtime attribute types | 10 | 10 | 0 | 0 | 0 | 0 |
| Types and states of a button | 11 | 11 | 0 | 0 | 0 | 0 |
| Other features | 17 | 12 | 0 | 4 | 1 | 0 |
| Kinds of set in an asset catalogue | 22 | 3 | 0 | 13 | 0 | 6 |

Not counted: 248 fields of Interface Builder's inspectors that match no setting found here. They are in the lists as **Not tested**.

| Area, by name | Apple has | Known | Refused | Not known |
| --- | ---: | ---: | ---: | ---: |
| Files that a compiler of Xcode reads | 49 | 28 | 20 | 1 |
| Product types | 23 | 5 | 0 | 18 |
| Options of `xcodebuild` | 117 | 12 | 105 | 0 |
| Build settings that Xcode writes into a new project | 84 | 8 | 0 | 76 |
| All build settings | 1320 | 63 | 0 | 1257 |

What the columns mean:

* **Same**: `xcp` gives the same result as Apple's tool.
* **Partly**: some values give the same result, and others stop the build.
* **Refused**: the build stops, or prints a warning, and names what is missing.
* **Differs**: it compiles, and the result is not the one of Apple's tool.
* **Lost**: it compiles, but the feature is dropped **without a message**. These are bugs.

How each is measured:

* **Storyboards.** Class names come from the files of Interface Builder, and settings and
  their values from the headers of the SDK. Each one goes into a small storyboard, and it
  counts when it changes what `ibtool` writes. `xcp` then compiles the same storyboard, and
  the two results are compared. A setting is tried on one element that has it, with one
  value for a number, a text or a colour, and with every value of an enumeration.
* **Asset catalogues.** The kinds of set are the ones that `actool` tells from a plain
  folder. **Same** only means that `xcp` compiles the set without a warning. What it leaves
  out of a set is in [`LIMITATIONS.md`](LIMITATIONS.md#asset-catalogues).

For projects there is no small file to compare, so the second table counts names. They come
from the specification files of Xcode and from `xcodebuild -help`, and the code of `xcp` is
searched for each:

* **Known**: the code uses the name. It may still ignore a part of it.
* **Refused**: the build stops and names it.
* **Not known**: no code uses the name, and there is **no message**. A build setting still
  works where a file names it, such as `$(PRODUCT_BUNDLE_IDENTIFIER)` in an `Info.plist`.
  Many of the others do not matter to an app: warnings, and what Xcode sets for itself.

## Storyboard elements

The settings of a class are on one element that has it, so those that every view
has are on `view`, and those of a control are on one control.

| Element | `xcp` | Settings that are the same |
| --- | --- | ---: |
| `activityIndicatorView` | Refused | 0 of 3 |
| `arView` | Refused | none of its own |
| `arscnView` | Refused | none of its own |
| `avPlayerViewController` | Refused | 0 of 1 |
| `barButtonItem` | Refused | 0 of 15 |
| `barButtonItemAppearance` | Refused | none of its own |
| `button` | Same | 14 of 16 |
| `buttonConfiguration` | Same | 13 of 13 |
| `collectionReusableView` | Refused | 0 of 1 |
| `collectionView` | Refused | 0 of 2 |
| `collectionViewCell` | Refused | none of its own |
| `collectionViewController` | Refused | 0 of 1 |
| `colorWell` | Refused | 0 of 3 |
| `containerView` | Same | none of its own |
| `control` | Refused | 0 of 7 |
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
| `pageControl` | Refused | 0 of 5 |
| `pageViewController` | Refused | 0 of 4 |
| `panGestureRecognizer` | Refused | 0 of 2 |
| `pasteControl` | Refused | none of its own |
| `pickerView` | Refused | none of its own |
| `pinchGestureRecognizer` | Refused | none of its own |
| `pongPressGestureRecognizer` | Refused | 0 of 4 |
| `progressView` | Refused | 0 of 6 |
| `refreshControl` | Refused | 0 of 1 |
| `rotationGestureRecognizer` | Refused | none of its own |
| `sceneKitView` | Refused | 0 of 1 |
| `screenEdgePanGestureRecognizer` | Refused | none of its own |
| `scrollView` | Refused | 0 of 17 |
| `searchBar` | Refused | 0 of 17 |
| `segmentedControl` | Refused | 0 of 3 |
| `slider` | Refused | 0 of 10 |
| `splitViewController` | Refused | 0 of 10 |
| `stackView` | Refused | 0 of 5 |
| `stepper` | Refused | 0 of 7 |
| `swipeGestureRecognizer` | Refused | 0 of 1 |
| `switch` | Refused | 0 of 5 |
| `tabBar` | Refused | 0 of 11 |
| `tabBarAppearance` | Refused | 0 of 3 |
| `tabBarController` | Same | none of its own |
| `tabBarItem` | Refused | 0 of 5 |
| `tabBarItemAppearance` | Refused | none of its own |
| `tableView` | Same | 20 of 20 |
| `tableViewCell` | Same | 8 of 9 |
| `tableViewController` | Same | 1 of 2 |
| `tapGestureRecognizer` | Refused | 0 of 3 |
| `textField` | Same | 23 of 24 |
| `textView` | Refused | 0 of 10 |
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

* **Refused** (3): `color`, `hidesWhenStopped`, `style`
* **Not tested** (1): `animating`

**`arView`** (view)

* **Not tested** (1): `enableRayTracedShadows`

**`avPlayerViewController`** (controller)

* **Refused** (1): `showsPlaybackControls`

**`barButtonItem`** (in toolbar items)

* **Refused** (15): `changesSelectionAsPrimaryAction`, `customView`, `enabled`, `hidden`, `image`, `imageInsets`, `largeContentSizeImage`, `largeContentSizeImageInsets`, `menu`, `style`, `systemItem`, `tag`, `tintColor`, `title`, `width`
* **Not tested** (1): `springLoaded`

**`button`** (view)

* **Refused** (2): `configuration`, `menu`
* **Same** (14): `adjustsImageWhenDisabled`, `adjustsImageWhenHighlighted`, `changesSelectionAsPrimaryAction`, `contentEdgeInsets`, `font`, `imageEdgeInsets`, `lineBreakMode`, `preferredBehavioralStyle`, `reversesTitleShadowWhenHighlighted`, `role`, `showsTouchWhenHighlighted`, `tintColor`, `titleEdgeInsets`, `titleShadowOffset`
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

* **Refused** (7): `contentHorizontalAlignment`, `contentVerticalAlignment`, `enabled`, `highlighted`, `selected`, `showsMenuAsPrimaryAction`, `toolTip`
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

* **Refused** (5): `currentPageIndicatorTintColor`, `defersCurrentPageDisplay`, `hidesForSinglePage`, `numberOfPages`, `pageIndicatorTintColor`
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

* **Refused** (6): `progress`, `progressImage`, `progressTintColor`, `progressViewStyle`, `trackImage`, `trackTintColor`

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

* **Refused** (17): `alwaysBounceHorizontal`, `alwaysBounceVertical`, `bounces`, `bouncesZoom`, `canCancelContentTouches`, `contentInsetAdjustmentBehavior`, `delaysContentTouches`, `directionalLockEnabled`, `indicatorStyle`, `keyboardDismissMode`, `maximumZoomScale`, `minimumZoomScale`, `pagingEnabled`, `scrollEnabled`, `scrollIndicatorInsets`, `showsHorizontalScrollIndicator`, `showsVerticalScrollIndicator`
* **Not tested** (5): `contentInsetMaxX`, `contentInsetMaxY`, `contentInsetMinX`, `contentInsetMinY`, `useScrollViewLayoutGuides`

**`searchBar`** (view)

* **Refused** (17): `backgroundImage`, `barStyle`, `barTintColor`, `enabled`, `placeholder`, `prompt`, `scopeBarBackgroundImage`, `searchBarStyle`, `searchFieldBackgroundPositionAdjustment`, `searchTextPositionAdjustment`, `showsBookmarkButton`, `showsCancelButton`, `showsScopeBar`, `showsSearchResultsButton`, `text`, `tintColor`, `translucent`
* **Not tested** (5): `scopeButtonTitles`, `searchFieldBackgroundPositionHorizontalAdjustment`, `searchFieldBackgroundPositionVerticalAdjustment`, `searchTextPositionHorizontalAdjustment`, `searchTextPositionVerticalAdjustment`

**`segmentedControl`** (view)

* **Refused** (3): `apportionsSegmentWidthsByContent`, `momentary`, `selectedSegmentTintColor`
* **Not tested** (10): `contentXOffsetsForInspectedSegment`, `contentYOffsetsForInspectedSegment`, `imageForInspectedSegment`, `isEnabledForInspectedSegment`, `isSelectedForInspectedSegment`, `numberOfSegments`, `segmentControlStyle`, `springLoaded`, `titleForInspectedSegment`, `widthForInspectedSegment`

**`slider`** (view)

* **Refused** (10): `continuous`, `maxValue`, `maximumTrackTintColor`, `maximumValueImage`, `minValue`, `minimumTrackTintColor`, `minimumValueImage`, `preferredBehavioralStyle`, `thumbTintColor`, `value`
* **Not tested** (2): `maximumValue`, `minimumValue`

**`splitViewController`** (controller)

* **Refused** (10): `maximumPrimaryColumnWidth`, `maximumSupplementaryColumnWidth`, `minimumPrimaryColumnWidth`, `minimumSupplementaryColumnWidth`, `preferredDisplayMode`, `preferredPrimaryColumnWidthFraction`, `preferredSupplementaryColumnWidthFraction`, `presentsWithGesture`, `primaryBackgroundStyle`, `primaryEdge`
* **Not tested** (3): `preferredSplitBehavior`, `style`, `usesCompactViewController`

**`stackView`** (view)

* **Refused** (5): `alignment`, `axis`, `baselineRelativeArrangement`, `distribution`, `spacing`

**`stepper`** (view)

* **Refused** (7): `autorepeat`, `continuous`, `maximumValue`, `minimumValue`, `stepValue`, `value`, `wraps`

**`swipeGestureRecognizer`** (object)

* **Refused** (1): `numberOfTouchesRequired`
* **Not tested** (1): `direction`

**`switch`** (view)

* **Refused** (5): `on`, `onTintColor`, `preferredStyle`, `thumbTintColor`, `title`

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

* **Refused** (1): `allowsEditingTextAttributes`
* **Same** (23): `adjustsFontSizeToFit`, `autocapitalizationType`, `autocorrectionType`, `background`, `borderStyle`, `clearButtonMode`, `clearsOnBeginEditing`, `disabledBackground`, `enablesReturnKeyAutomatically`, `font`, `keyboardAppearance`, `keyboardType`, `minimumFontSize`, `placeholder`, `returnKeyType`, `secureTextEntry`, `smartDashesType`, `smartInsertDeleteType`, `smartQuotesType`, `spellCheckingType`, `text`, `textAlignment`, `textColor`
* **Not tested** (4): `adjustsFontForContentSizeCategory`, `attributedText`, `fontDescription`, `sizingRule`

**`textView`** (view)

* **Refused** (10): `adjustsFontForContentSizeCategory`, `allowsEditingTextAttributes`, `dataDetectorTypes`, `editable`, `findInteractionEnabled`, `font`, `selectable`, `text`, `textAlignment`, `textColor`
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
* **Refused** (4): attributed text, font for a size class, menu of a button, constraint to the keyboard
* **Same** (12): accessibility label, font of a text style, font weight, system colour, constraint to the safe area, constraint with a multiplier and a priority, constraint that is an inequality, `outlet`, outlet collection, custom class of a view, static table cells, table cell to reuse

## Kinds of set in an asset catalogue

* **Lost** (6): `glyphset`, `iconbadgeset`, `iconstack`, `iconstackgroup`, `modelset`, `sidebariconset`
* **Refused** (13): `arresourcegroup`, `brandassets`, `cubetextureset`, `dataset`, `iconset`, `imagestack`, `launchimage`, `solidimagestack`, `spriteatlas`, `stickerpack`, `stickersiconset`, `symbolset`, `textureset`
* **Same** (3): `appiconset`, `colorset`, `imageset`

## Files that a compiler of Xcode reads

* **Not known** (1): `.nib~` (IBPostprocessor)
* **Refused** (20): `.aimodel` (AIModel), `.air` (MetalLinker), `.atlas` (GenerateTextureAtlas), `.dae` (SceneKitTools), `.defs` (MiG), `.imagecatalog` (AssetCatalogCompiler), `.intentdefinition` (Intents), `.metal` (MetalCompiler), `.mig` (MiG), `.mlkitmodel` (CoreML), `.mlmodel` (CoreML), `.mlpackage` (CoreML), `.referenceobject` (ReferenceObject), `.rkassets` (RealityAssets), `.skybox` (CompileSkybox), `.xcappextensionpoints` (XCAppExtensionPoints), `.xcdatamodel` (CoreData), `.xcdatamodeld` (CoreData), `.xcmappingmodel` (CoreData), `.xcstickers` (AssetCatalogCompiler)
* **Known** (28): `.C` (Clang, DefaultCompiler), `.M` (Clang, DefaultCompiler), `.c` (Clang, DefaultCompiler), `.c++` (Clang, DefaultCompiler), `.cc` (Clang, DefaultCompiler), `.cp` (Clang, DefaultCompiler), `.cpp` (Clang, DefaultCompiler), `.cxx` (Clang, DefaultCompiler), `.dict` (CopyPlistFile), `.docc` (Documentation), `.icon` (AssetCatalogCompiler), `.m` (Clang, DefaultCompiler), `.mm` (Clang, DefaultCompiler), `.nib` (IBPostprocessor), `.plist` (CopyPlistFile), `.png` (CopyPNGFile), `.s` (Clang, DefaultCompiler), `.scnassets` (SceneKitTools), `.scncache` (SceneKitTools), `.storyboard` (IBStoryboardCompiler), `.storyboardc` (IBStoryboardLinker, IBStoryboardPostprocessor), `.strings` (CopyStringsFile), `.stringsdict` (CopyStringsFile), `.swift` (Swift), `.tcc` (Clang, DefaultCompiler), `.xcassets` (AssetCatalogCompiler), `.xcstrings` (XCStrings), `.xib` (IBCompiler)

## Product types

* **Not known** (18): `com.apple.product-type.app-extension`, `com.apple.product-type.app-extension.messages`, `com.apple.product-type.app-extension.messages-sticker-pack`, `com.apple.product-type.application.messages`, `com.apple.product-type.application.on-demand-install-capable`, `com.apple.product-type.bundle`, `com.apple.product-type.bundle.external-test`, `com.apple.product-type.bundle.ui-testing`, `com.apple.product-type.extensionkit-extension`, `com.apple.product-type.framework.static`, `com.apple.product-type.in-app-purchase-content`, `com.apple.product-type.library.dynamic`, `com.apple.product-type.metal-library`, `com.apple.product-type.objfile`, `com.apple.product-type.pluginkit-plugin`, `com.apple.product-type.tool`, `org.swift.product-type.common.object`, `org.swift.product-type.library.object`
* **Known** (5): `com.apple.product-type.application`, `com.apple.product-type.bundle.unit-test`, `com.apple.product-type.framework`, `com.apple.product-type.library.static`, `org.swift.product-type.library.static`

## Options of `xcodebuild`

* **Refused** (105): `-allowProvisioningDeviceRegistration`, `-allowProvisioningUpdates`, `-alltargets`, `-arch`, `-architecture`, `-authenticationKeyID`, `-authenticationKeyIssuerID`, `-authenticationKeyPath`, `-checkFirstLaunchStatus`, `-clonedSourcePackagesDirPath`, `-codesizeProfileOutputDir`, `-collect-test-diagnostics`, `-convert-project`, `-create-xcframework`, `-default-test-execution-time-allowance`, `-defaultLanguage`, `-defaultPackageRegistryURL`, `-deleteComponent`, `-destination-timeout`, `-disableAutomaticPackageResolution`, `-disablePackageRepositoryCache`, `-downloadAllPlatforms`, `-downloadComponent`, `-downloadPlatform`, `-enableAddressSanitizer`, `-enableCodeCoverage`, `-enableCodesizeProfile`, `-enablePerformanceTestsDiagnostics`, `-enableThreadSanitizer`, `-enableUndefinedBehaviorSanitizer`, `-enumerate-tests`, `-exportArchive`, `-exportLanguage`, `-exportLocalizations`, `-exportNotarizedApp`, `-exportOptionsPlist`, `-exportPath`, `-find-executable`, `-find-library`, `-help`, `-hideShellScriptEnvironment`, `-importComponent`, `-importLocalizations`, `-importPath`, `-importPlatform`, `-jobs`, `-json`, `-license`, `-localizationPath`, `-maximum-concurrent-test-device-destinations`, `-maximum-concurrent-test-simulator-destinations`, `-maximum-parallel-testing-workers`, `-maximum-test-execution-time-allowance`, `-modelCode`, `-only-test-configuration`, `-only-testing`, `-onlyUsePackageVersionsFromResolvedFile`, `-osVersion`, `-packageAuthorizationProvider`, `-packageCachePath`, `-packageDependencySCMToRegistryTransformation`, `-packageFingerprintPolicy`, `-packageSigningEntityPolicy`, `-parallel-testing-enabled`, `-parallel-testing-worker-count`, `-parallelizeTargets`, `-platform`, `-prepareDeviceSupport`, `-resolvePackageDependencies`, `-resultBundlePath`, `-resultBundleVersion`, `-resultStreamPath`, `-retry-tests-on-failure`, `-run-tests-until-failure`, `-runFirstLaunch`, `-scmProvider`, `-showBuildSettingsForIndex`, `-showBuildTimingSummary`, `-showComponent`, `-showTestPlans`, `-showdestinations`, `-showsdks`, `-skip-test-configuration`, `-skip-testing`, `-skipMacroValidation`, `-skipPackagePluginValidation`, `-skipPackageSignatureValidation`, `-skipPackageUpdates`, `-skipUnavailableActions`, `-test-enumeration-format`, `-test-enumeration-output-path`, `-test-enumeration-style`, `-test-iterations`, `-test-repetition-relaunch-enabled`, `-test-timeouts-enabled`, `-testLanguage`, `-testPlan`, `-testProductsPath`, `-testRegion`, `-toolchain`, `-usage`, `-verbose`, `-workspace`, `-xcconfig`, `-xctestrun`
* **Known** (12): `-archivePath`, `-configuration`, `-derivedDataPath`, `-destination`, `-list`, `-project`, `-quiet`, `-scheme`, `-sdk`, `-showBuildSettings`, `-target`, `-version`

## Build settings that Xcode writes into a new project

* **Not known** (76): `ALWAYS_SEARCH_USER_PATHS`, `ASSETCATALOG_COMPILER_GENERATE_SWIFT_ASSET_SYMBOL_EXTENSIONS`, `BUILD_LIBRARY_FOR_DISTRIBUTION`, `CLANG_ANALYZER_NONNULL`, `CLANG_ANALYZER_NUMBER_OBJECT_CONVERSION`, `CLANG_CXX_LANGUAGE_STANDARD`, `CLANG_ENABLE_OBJC_WEAK`, `CLANG_WARN_BLOCK_CAPTURE_AUTORELEASING`, `CLANG_WARN_BOOL_CONVERSION`, `CLANG_WARN_COMMA`, `CLANG_WARN_CONSTANT_CONVERSION`, `CLANG_WARN_DEPRECATED_OBJC_IMPLEMENTATIONS`, `CLANG_WARN_DIRECT_OBJC_ISA_USAGE`, `CLANG_WARN_DOCUMENTATION_COMMENTS`, `CLANG_WARN_EMPTY_BODY`, `CLANG_WARN_ENUM_CONVERSION`, `CLANG_WARN_INFINITE_RECURSION`, `CLANG_WARN_INT_CONVERSION`, `CLANG_WARN_NON_LITERAL_NULL_CONVERSION`, `CLANG_WARN_OBJC_IMPLICIT_RETAIN_SELF`, `CLANG_WARN_OBJC_LITERAL_CONVERSION`, `CLANG_WARN_OBJC_ROOT_CLASS`, `CLANG_WARN_QUOTED_INCLUDE_IN_FRAMEWORK_HEADER`, `CLANG_WARN_RANGE_LOOP_ANALYSIS`, `CLANG_WARN_STRICT_PROTOTYPES`, `CLANG_WARN_SUSPICIOUS_MOVE`, `CLANG_WARN_UNGUARDED_AVAILABILITY`, `CLANG_WARN_UNREACHABLE_CODE`, `CLANG_WARN__DUPLICATE_METHOD_MATCH`, `COPY_PHASE_STRIP`, `CURRENT_PROJECT_VERSION`, `DEBUG_INFORMATION_FORMAT`, `DEFINES_MODULE`, `DYLIB_COMPATIBILITY_VERSION`, `DYLIB_CURRENT_VERSION`, `DYLIB_INSTALL_NAME_BASE`, `ENABLE_MODULE_VERIFIER`, `ENABLE_NS_ASSERTIONS`, `ENABLE_PREVIEWS`, `ENABLE_STRICT_OBJC_MSGSEND`, `ENABLE_TESTABILITY`, `ENABLE_USER_SCRIPT_SANDBOXING`, `GCC_C_LANGUAGE_STANDARD`, `GCC_DYNAMIC_NO_PIC`, `GCC_NO_COMMON_BLOCKS`, `GCC_OPTIMIZATION_LEVEL`, `GCC_PREPROCESSOR_DEFINITIONS`, `GCC_WARN_64_TO_32_BIT_CONVERSION`, `GCC_WARN_ABOUT_RETURN_TYPE`, `GCC_WARN_UNDECLARED_SELECTOR`, `GCC_WARN_UNINITIALIZED_AUTOS`, `GCC_WARN_UNUSED_FUNCTION`, `GCC_WARN_UNUSED_VARIABLE`, `GENERATE_INFOPLIST_FILE`, `INSTALL_PATH`, `LOCALIZATION_PREFERS_STRING_CATALOGS`, `MARKETING_VERSION`, `MODULE_VERIFIER_SUPPORTED_LANGUAGES`, `MODULE_VERIFIER_SUPPORTED_LANGUAGE_STANDARDS`, `MTL_ENABLE_DEBUG_INFO`, `MTL_FAST_MATH`, `ONLY_ACTIVE_ARCH`, `PRODUCT_BUNDLE_IDENTIFIER`, `RUN_CLANG_STATIC_ANALYZER`, `SKIP_INSTALL`, `STRING_CATALOG_GENERATE_SYMBOLS`, `SWIFT_APPROACHABLE_CONCURRENCY`, `SWIFT_COMPILATION_MODE`, `SWIFT_DEFAULT_ACTOR_ISOLATION`, `SWIFT_EMIT_LOC_STRINGS`, `SWIFT_INSTALL_MODULE`, `SWIFT_INSTALL_OBJC_HEADER`, `SWIFT_UPCOMING_FEATURE_MEMBER_IMPORT_VISIBILITY`, `SWIFT_VERSION`, `VERSIONING_SYSTEM`, `VERSION_INFO_PREFIX`
* **Known** (8): `ASSETCATALOG_COMPILER_APPICON_NAME`, `ASSETCATALOG_COMPILER_GLOBAL_ACCENT_COLOR_NAME`, `CLANG_ENABLE_MODULES`, `CLANG_ENABLE_OBJC_ARC`, `INFOPLIST_FILE`, `PRODUCT_NAME`, `SWIFT_ACTIVE_COMPILATION_CONDITIONS`, `SWIFT_OPTIMIZATION_LEVEL`

## All build settings

The names are in `crates/inventory/apple.tsv`.

| Specification | Settings | Known |
| --- | ---: | ---: |
| AIModel | 1 | 0 |
| AppIntentsMetadata | 21 | 1 |
| AppIntentsNLTraining | 3 | 0 |
| AppShortcutStringsMetadata | 3 | 0 |
| AssetCatalogCompiler | 45 | 3 |
| BuiltInCompilers | 5 | 0 |
| Clang | 311 | 5 |
| ClangStatCache | 1 | 0 |
| ClangSymbolExtractor | 21 | 0 |
| ClangVerifier | 13 | 1 |
| CodeSign | 5 | 0 |
| CompileSkybox | 2 | 1 |
| CopyPNGFile | 2 | 0 |
| CopyPlistFile | 2 | 0 |
| CopyStringsFile | 4 | 0 |
| CoreBuildSystem | 385 | 30 |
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
| Ld | 64 | 1 |
| Lex | 5 | 0 |
| Libtool | 9 | 0 |
| MetalCompiler | 21 | 0 |
| MetalLinker | 5 | 0 |
| MiG | 3 | 0 |
| NativeBuildSystem | 91 | 17 |
| ObjectLibraryAssembler | 1 | 0 |
| PBXCp | 11 | 0 |
| ReferenceObject | 1 | 0 |
| SceneKitTools | 1 | 0 |
| Swift | 130 | 3 |
| SwiftBuildSettings | 3 | 0 |
| TAPI | 29 | 0 |
| XCStrings | 2 | 0 |
| Yacc | 3 | 0 |
| iOSDevice | 5 | 0 |
| swift-stdlib-tool | 15 | 1 |

* **Known** (63): `ARCHS`, `ASSETCATALOG_COMPILER_APPICON_NAME`, `ASSETCATALOG_COMPILER_GLOBAL_ACCENT_COLOR_NAME`, `DEVELOPMENT_LANGUAGE`, `CLANG_ENABLE_MODULES`, `CLANG_ENABLE_OBJC_ARC`, `OTHER_CFLAGS`, `OTHER_CPLUSPLUSFLAGS`, `SDKROOT`, `TARGET_TEMP_DIR`, `PLATFORM_NAME`, `ACTION`, `BUILD_DIR`, `BUILD_ROOT`, `BUILT_PRODUCTS_DIR`, `CODE_SIGN_ENTITLEMENTS`, `CONFIGURATION`, `CONFIGURATION_BUILD_DIR`, `DERIVED_FILE_DIR`, `DERIVED_SOURCES_DIR`, `DEVELOPMENT_TEAM`, `EXECUTABLE_PREFIX`, `FRAMEWORK_SEARCH_PATHS`, `FULL_PRODUCT_NAME`, `HEADER_SEARCH_PATHS`, `HOME`, `INFOPLIST_FILE`, `MACH_O_TYPE`, `OBJROOT`, `OTHER_LDFLAGS`, `PRODUCT_MODULE_NAME`, `PRODUCT_NAME`, `PROJECT_DIR`, `PROJECT_NAME`, `SOURCE_ROOT`, `SRCROOT`, `SYMROOT`, `TARGET_BUILD_DIR`, `TARGET_NAME`, `TEMP_DIR`, `WRAPPER_EXTENSION`, `SWIFT_RESOURCE_DIR`, `CODESIGNING_FOLDER_PATH`, `CONTENTS_FOLDER_PATH`, `CURRENT_ARCH`, `CURRENT_VARIANT`, `DERIVED_FILES_DIR`, `EXECUTABLE_FOLDER_PATH`, `EXECUTABLE_NAME`, `EXECUTABLE_PATH`, `EXECUTABLE_SUFFIX`, `FRAMEWORKS_FOLDER_PATH`, `INFOPLIST_PATH`, `PLUGINS_FOLDER_PATH`, `PRODUCT_TYPE`, `TARGETED_DEVICE_FAMILY`, `UNLOCALIZED_RESOURCES_FOLDER_PATH`, `WRAPPER_NAME`, `WRAPPER_SUFFIX`, `OTHER_SWIFT_FLAGS`, `SWIFT_ACTIVE_COMPILATION_CONDITIONS`, `SWIFT_OPTIMIZATION_LEVEL`, `DEVELOPER_DIR`
