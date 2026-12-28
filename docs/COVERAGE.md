# Coverage

How much of what Apple's tools accept Paron handles, counted by a script.

<!-- This file is generated: do not edit it. `make coverage` writes it again, on any machine, and
a test fails when it is out of date. The website reads it too. -->

What a gap means for an app is in the [known limitations](LIMITATIONS.md), and what comes next is
in the [plan](PLAN.md).

Measured against Xcode 27.2 (27B52).

| Area | Xcode supports | Paron supports | Partly | Refused | Differs | Lost |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Storyboard elements | 71 | 69 | 0 | 2 | 0 | 0 |
| Settings of those elements | 380 | 375 | 4 | 1 | 0 | 0 |
| Segues | 9 | 9 | 0 | 0 | 0 | 0 |
| Layout attributes of a constraint | 20 | 20 | 0 | 0 | 0 | 0 |
| Control events of an action | 15 | 15 | 0 | 0 | 0 | 0 |
| Runtime attribute types | 10 | 10 | 0 | 0 | 0 | 0 |
| Types and states of a button | 11 | 11 | 0 | 0 | 0 | 0 |
| Other features | 18 | 18 | 0 | 0 | 0 | 0 |
| Kinds of set in an asset catalogue | 26 | 6 | 0 | 20 | 0 | 0 |

Not counted: 248 fields of Interface Builder's inspectors that match no setting found here. They are in the lists as **Not tested**.

| Area, by name | Xcode supports | Known | Refused | Not known |
| --- | ---: | ---: | ---: | ---: |
| Files that a compiler of Xcode reads | 49 | 33 | 16 | 0 |
| Options of `xcodebuild` | 117 | 13 | 104 | 0 |

What the columns mean:

* **Paron supports**: `paron` gives the same result as Apple's tool. The lists below call this
  **Same**.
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
  folder, of those that `paron` has a name for. Here, **Same** only means that `paron`
  compiles the set without a warning. What it leaves out of a set is in
  [`LIMITATIONS.md`](LIMITATIONS.md#asset-catalogues).

For the files of a project and the options of `xcodebuild` there is no small file to compare,
so the second table counts names. They come from the specification files of Xcode and from
`xcodebuild -help`:

* **Known**: `paron` takes it. It may still ignore a part of it.
* **Refused**: the build stops and names it.
* **Not known**: `paron` does not know the name.

Build settings and types of targets are not here: Swift Build applies them, and it is a part of
Xcode too. What `paron` cannot build with it is in [`SWIFT_BUILD.md`](SWIFT_BUILD.md).

## Storyboard elements

The settings of a class are on one element that has it, so those that every view
has are on `view`, and those of a control are on one control.

| Element | `paron` | Settings that are the same |
| --- | --- | ---: |
| `activityIndicatorView` | Same | 3 of 3 |
| `arView` | Refused | none of its own |
| `arscnView` | Same | none of its own |
| `avPlayerViewController` | Same | 1 of 1 |
| `barButtonItem` | Same | 15 of 15 |
| `barButtonItemAppearance` | Same | none of its own |
| `button` | Same | 15 of 16 |
| `buttonConfiguration` | Same | 13 of 13 |
| `collectionReusableView` | Same | 0 of 1 |
| `collectionView` | Same | 2 of 2 |
| `collectionViewCell` | Same | none of its own |
| `collectionViewController` | Same | 1 of 1 |
| `colorWell` | Same | 3 of 3 |
| `containerView` | Same | none of its own |
| `control` | Same | 7 of 7 |
| `datePicker` | Same | 4 of 4 |
| `gestureRecognizer` | Same | 4 of 4 |
| `glkView` | Same | 4 of 4 |
| `glkViewController` | Same | 3 of 3 |
| `hostingController` | Same | none of its own |
| `imagePickerController` | Same | 1 of 1 |
| `imageView` | Same | 6 of 6 |
| `label` | Same | 20 of 20 |
| `lookAroundViewController` | Same | 2 of 2 |
| `mapView` | Same | 12 of 12 |
| `menu` | Same | none of its own |
| `mtkView` | Same | 6 of 6 |
| `navigationBar` | Same | 11 of 11 |
| `navigationBarAppearance` | Same | 4 of 4 |
| `navigationController` | Same | 5 of 5 |
| `pageControl` | Same | 5 of 5 |
| `pageViewController` | Same | 4 of 4 |
| `panGestureRecognizer` | Same | 2 of 2 |
| `pasteControl` | Same | none of its own |
| `pickerView` | Same | none of its own |
| `pinchGestureRecognizer` | Same | none of its own |
| `pongPressGestureRecognizer` | Same | 4 of 4 |
| `progressView` | Same | 6 of 6 |
| `refreshControl` | Same | 1 of 1 |
| `rotationGestureRecognizer` | Same | none of its own |
| `sceneKitView` | Same | 1 of 1 |
| `screenEdgePanGestureRecognizer` | Same | none of its own |
| `scrollView` | Same | 17 of 17 |
| `searchBar` | Same | 17 of 17 |
| `segmentedControl` | Same | 3 of 3 |
| `slider` | Same | 10 of 10 |
| `splitViewController` | Same | 10 of 10 |
| `stackView` | Same | 5 of 5 |
| `stepper` | Same | 7 of 7 |
| `swipeGestureRecognizer` | Same | 1 of 1 |
| `switch` | Same | 5 of 5 |
| `tabBar` | Same | 11 of 11 |
| `tabBarAppearance` | Same | 3 of 3 |
| `tabBarController` | Same | none of its own |
| `tabBarItem` | Same | 5 of 5 |
| `tabBarItemAppearance` | Same | none of its own |
| `tableView` | Same | 20 of 20 |
| `tableViewCell` | Same | 8 of 9 |
| `tableViewController` | Same | 2 of 2 |
| `tapGestureRecognizer` | Same | 3 of 3 |
| `textField` | Same | 24 of 24 |
| `textView` | Same | 10 of 10 |
| `toolbar` | Same | 8 of 8 |
| `toolbarAppearance` | Same | 2 of 2 |
| `view` | Same | 23 of 23 |
| `viewController` | Same | 10 of 12 |
| `viewControllerPlaceholder` | Same | none of its own |
| `visualEffectView` | Same | none of its own |
| `webView` | Same | 2 of 2 |
| `window` | Refused | none of its own |
| `wkWebView` | Same | 4 of 4 |

### Settings of each element

**`activityIndicatorView`** (view)

* **Same** (3): `color`, `hidesWhenStopped`, `style`
* **Not tested** (1): `animating`

**`arView`** (view)

* **Not tested** (1): `enableRayTracedShadows`

**`avPlayerViewController`** (controller)

* **Same** (1): `showsPlaybackControls`

**`barButtonItem`** (in toolbar items)

* **Same** (15): `changesSelectionAsPrimaryAction`, `customView`, `enabled`, `hidden`, `image`, `imageInsets`, `largeContentSizeImage`, `largeContentSizeImageInsets`, `menu`, `style`, `systemItem`, `tag`, `tintColor`, `title`, `width`
* **Not tested** (1): `springLoaded`

**`button`** (view)

* **Refused** (1): `configuration`
* **Same** (15): `adjustsImageWhenDisabled`, `adjustsImageWhenHighlighted`, `changesSelectionAsPrimaryAction`, `contentEdgeInsets`, `font`, `imageEdgeInsets`, `lineBreakMode`, `menu`, `preferredBehavioralStyle`, `reversesTitleShadowWhenHighlighted`, `role`, `showsTouchWhenHighlighted`, `tintColor`, `titleEdgeInsets`, `titleShadowOffset`
* **Not tested** (24): `adjustsImageSizeForAccessibilityContentSizeCategory`, `buttonConfigurationButtonSize`, `buttonType`, `disabledAttributedTitle`, `disabledBackgroundImage`, `disabledImage`, `disabledTitle`, `disabledTitleColor`, `disabledTitleShadowColor`, `focusedAttributedTitle`, `focusedBackgroundImage`, `focusedImage`, `focusedTitle`, `focusedTitleColor`, `focusedTitleShadowColor`, `fontDescription`, `normalAttributedTitle`, `normalBackgroundImage`, `normalImage`, `normalTitle`, `normalTitleColor`, `normalTitleShadowColor`, `pointerInteractionEnabled`, `springLoaded`

**`buttonConfiguration`** (key button configuration)

* **Same** (13): `baseBackgroundColor`, `baseForegroundColor`, `buttonSize`, `contentInsets`, `cornerStyle`, `image`, `imagePadding`, `macIdiomStyle`, `showsActivityIndicator`, `subtitle`, `title`, `titleAlignment`, `titlePadding`
* **Not tested** (4): `attributedSubtitle`, `attributedTitle`, `imagePlacement`, `titleFontDescription`

**`collectionReusableView`** (view)

* **Partly** (1): `reuseIdentifier`
* **Not tested** (1): `referenceSize`

**`collectionView`** (view)

* **Same** (2): `backgroundView`, `prefetchingEnabled`
* **Not tested** (22): `cornerRadius`, `customClassName`, `estimatedItemSize`, `footerReferenceSize`, `hasSectionFooterView`, `hasSectionHeaderView`, `headerReferenceSize`, `interitemSpacing`, `itemSize`, `maskAmount`, `maskInset`, `minimumInteritemSpacing`, `minimumLineSpacing`, `numberOfCells`, `parallaxFactor`, `scrollDirection`, `sectionInsetMaxX`, `sectionInsetMaxY`, `sectionInsetMinX`, `sectionInsetMinY`, `sectionInsetReference`, `springLoaded`

**`collectionViewCell`** (view)

* **Not tested** (2): `customSize`, `usesContentView`

**`collectionViewController`** (controller)

* **Same** (1): `clearsSelectionOnViewWillAppear`

**`colorWell`** (view)

* **Same** (3): `selectedColor`, `supportsAlpha`, `title`

**`control`** (view)

* **Same** (7): `contentHorizontalAlignment`, `contentVerticalAlignment`, `enabled`, `highlighted`, `selected`, `showsMenuAsPrimaryAction`, `toolTip`
* **Not tested** (1): `ibToolTip`

**`datePicker`** (view)

* **Same** (4): `datePickerMode`, `maximumDate`, `minimumDate`, `minuteInterval`
* **Not tested** (7): `countDownDurationHours`, `countDownDurationMinutes`, `date`, `hasMaximumDate`, `hasMinimumDate`, `locale`, `preferredDatePickerStyle`

**`gestureRecognizer`** (object)

* **Same** (4): `cancelsTouchesInView`, `delaysTouchesBegan`, `delaysTouchesEnded`, `enabled`
* **Not tested** (2): `allowedPressTypes`, `requiresExclusiveTouchType`

**`glkView`** (view)

* **Same** (4): `drawableDepthFormat`, `drawableMultisample`, `drawableStencilFormat`, `enableSetNeedsDisplay`
* **Not tested** (1): `drawableColorFormat`

**`glkViewController`** (controller)

* **Same** (3): `pauseOnWillResignActive`, `preferredFramesPerSecond`, `resumeOnDidBecomeActive`

**`imagePickerController`** (controller)

* **Same** (1): `allowsImageEditing`
* **Not tested** (1): `sourceType`

**`imageView`** (view)

* **Same** (6): `adjustsImageWhenAncestorFocused`, `highlighted`, `highlightedImage`, `image`, `tintColor`, `userInteractionEnabled`
* **Not tested** (1): `adjustsImageSizeForAccessibilityContentSizeCategory`

**`label`** (view)

* **Same** (20): `adjustsFontForContentSizeCategory`, `adjustsFontSizeToFit`, `adjustsLetterSpacingToFitWidth`, `baselineAdjustment`, `enabled`, `enablesMarqueeWhenAncestorFocused`, `font`, `lineBreakMode`, `lineBreakStrategy`, `minimumFontSize`, `minimumScaleFactor`, `numberOfLines`, `preferredMaxLayoutWidth`, `shadowColor`, `shadowOffset`, `showsExpansionTextWhenTruncated`, `text`, `textAlignment`, `textColor`, `userInteractionEnabled`
* **Not tested** (5): `attributedText`, `fontDescription`, `highlighted`, `highlightedColor`, `sizingRule`

**`lookAroundViewController`** (controller)

* **Same** (2): `navigationEnabled`, `showsRoadLabels`
* **Not tested** (2): `pointOfInterestFilterExcludedCategories`, `pointOfInterestFilterIncludedCategories`

**`mapView`** (view)

* **Same** (12): `mapType`, `pitchButtonVisibility`, `pitchEnabled`, `rotateEnabled`, `scrollEnabled`, `showsCompass`, `showsPointsOfInterest`, `showsScale`, `showsTraffic`, `showsUserLocation`, `showsUserTrackingButton`, `zoomEnabled`
* **Not tested** (6): `hybridMapConfigurationShowsTraffic`, `preferredConfigurationElevationStyle`, `preferredConfigurationPointOfInterestFilterExcludedCategories`, `preferredConfigurationPointOfInterestFilterIncludedCategories`, `standardMapConfigurationEmphasisStyle`, `standardMapConfigurationShowsTraffic`

**`menu`** (key barButtonItem menu)

* **Not tested** (5): `identifier`, `isDesignatedMenu`, `options`, `systemMenuChildDeletions`, `title`

**`mtkView`** (view)

* **Same** (6): `autoResizeDrawable`, `clearDepth`, `enableSetNeedsDisplay`, `paused`, `preferredFramesPerSecond`, `sampleCount`
* **Not tested** (4): `clearColor`, `clearStencil`, `colorPixelFormat`, `depthStencilPixelFormat`

**`navigationBar`** (view)

* **Same** (11): `backIndicatorImage`, `backIndicatorTransitionMaskImage`, `barStyle`, `barTintColor`, `compactAppearance`, `compactScrollEdgeAppearance`, `scrollEdgeAppearance`, `shadowImage`, `standardAppearance`, `tintColor`, `translucent`
* **Not tested** (15): `hasCustomCompactAppearance`, `hasCustomCompactScrollEdgeAppearance`, `hasCustomScrollEdgeAppearance`, `hasCustomStandardAppearance`, `ibPrefersLargeTitles`, `largeTitleFontDescription`, `largeTitleTextColor`, `largeTitleTextShadowColor`, `largeTitleTextShadowHorizontalOffset`, `largeTitleTextShadowVerticalOffset`, `titleFontDescription`, `titleTextColor`, `titleTextShadowColor`, `titleTextShadowHorizontalOffset`, `titleTextShadowVerticalOffset`

**`navigationBarAppearance`** (key navigationBar standardAppearance)

* **Same** (4): `backButtonAppearance`, `buttonAppearance`, `doneButtonAppearance`, `titlePositionAdjustment`
* **Not tested** (12): `largeTitleFontDescription`, `largeTitleTextColor`, `largeTitleTextShadowColor`, `largeTitleTextShadowHorizontalOffset`, `largeTitleTextShadowVerticalOffset`, `titleFontDescription`, `titlePositionHorizontalAdjustment`, `titlePositionVerticalAdjustment`, `titleTextColor`, `titleTextShadowColor`, `titleTextShadowHorizontalOffset`, `titleTextShadowVerticalOffset`

**`navigationController`** (controller)

* **Same** (5): `hidesBarsOnSwipe`, `hidesBarsWhenKeyboardAppears`, `hidesBarsWhenVerticallyCompact`, `navigationBarHidden`, `toolbarHidden`
* **Not tested** (1): `hidesBarsOnTap`

**`pageControl`** (view)

* **Same** (5): `currentPageIndicatorTintColor`, `defersCurrentPageDisplay`, `hidesForSinglePage`, `numberOfPages`, `pageIndicatorTintColor`
* **Not tested** (1): `currentPage`

**`pageViewController`** (controller)

* **Same** (4): `doubleSided`, `navigationOrientation`, `spineLocation`, `transitionStyle`
* **Not tested** (1): `pageSpacing`

**`panGestureRecognizer`** (object)

* **Same** (2): `maximumNumberOfTouches`, `minimumNumberOfTouches`
* **Not tested** (1): `allowedScrollTypesMask`

**`pasteControl`** (view)

* **Not tested** (6): `configurationBaseBackgroundColor`, `configurationBaseForegroundColor`, `configurationCornerRadius`, `configurationCornerStyle`, `configurationDisplayMode`, `target`

**`pinchGestureRecognizer`** (object)

* **Not tested** (1): `scale`

**`pongPressGestureRecognizer`** (object)

* **Same** (4): `allowableMovement`, `minimumPressDuration`, `numberOfTapsRequired`, `numberOfTouchesRequired`

**`progressView`** (view)

* **Same** (6): `progress`, `progressImage`, `progressTintColor`, `progressViewStyle`, `trackImage`, `trackTintColor`

**`refreshControl`** (view)

* **Same** (1): `tintColor`
* **Not tested** (1): `attributedTitle`

**`rotationGestureRecognizer`** (object)

* **Not tested** (1): `rotationInDegrees`

**`sceneKitView`** (view)

* **Same** (1): `allowsCameraControl`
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

* **Same** (3): `apportionsSegmentWidthsByContent`, `momentary`, `selectedSegmentTintColor`
* **Not tested** (10): `contentXOffsetsForInspectedSegment`, `contentYOffsetsForInspectedSegment`, `imageForInspectedSegment`, `isEnabledForInspectedSegment`, `isSelectedForInspectedSegment`, `numberOfSegments`, `segmentControlStyle`, `springLoaded`, `titleForInspectedSegment`, `widthForInspectedSegment`

**`slider`** (view)

* **Same** (10): `continuous`, `maxValue`, `maximumTrackTintColor`, `maximumValueImage`, `minValue`, `minimumTrackTintColor`, `minimumValueImage`, `preferredBehavioralStyle`, `thumbTintColor`, `value`
* **Not tested** (2): `maximumValue`, `minimumValue`

**`splitViewController`** (controller)

* **Same** (10): `maximumPrimaryColumnWidth`, `maximumSupplementaryColumnWidth`, `minimumPrimaryColumnWidth`, `minimumSupplementaryColumnWidth`, `preferredDisplayMode`, `preferredPrimaryColumnWidthFraction`, `preferredSupplementaryColumnWidthFraction`, `presentsWithGesture`, `primaryBackgroundStyle`, `primaryEdge`
* **Not tested** (3): `preferredSplitBehavior`, `style`, `usesCompactViewController`

**`stackView`** (view)

* **Same** (5): `alignment`, `axis`, `baselineRelativeArrangement`, `distribution`, `spacing`

**`stepper`** (view)

* **Same** (7): `autorepeat`, `continuous`, `maximumValue`, `minimumValue`, `stepValue`, `value`, `wraps`

**`swipeGestureRecognizer`** (object)

* **Same** (1): `numberOfTouchesRequired`
* **Not tested** (1): `direction`

**`switch`** (view)

* **Same** (5): `on`, `onTintColor`, `preferredStyle`, `thumbTintColor`, `title`

**`tabBar`** (view)

* **Same** (11): `backgroundImage`, `barStyle`, `barTintColor`, `itemPositioning`, `itemSpacing`, `itemWidth`, `scrollEdgeAppearance`, `selectedImageTintColor`, `selectionIndicatorImage`, `standardAppearance`, `translucent`
* **Not tested** (3): `hasCustomScrollEdgeAppearance`, `hasCustomStandardAppearance`, `shadowImage`

**`tabBarAppearance`** (key tabBar standardAppearance)

* **Same** (3): `compactInlineLayoutAppearance`, `inlineLayoutAppearance`, `stackedLayoutAppearance`
* **Not tested** (5): `selectionIndicatorImage`, `selectionIndicatorTintColor`, `stackedItemPositioning`, `stackedItemSpacing`, `stackedItemWidth`

**`tabBarItem`** (in tabBar items)

* **Same** (5): `badgeColor`, `badgeValue`, `selectedImage`, `systemItem`, `titlePositionAdjustment`
* **Not tested** (3): `springLoaded`, `titlePositionHorizontalAdjustment`, `titlePositionVerticalAdjustment`

**`tableView`** (view)

* **Same** (20): `allowsMultipleSelection`, `allowsMultipleSelectionDuringEditing`, `allowsSelection`, `allowsSelectionDuringEditing`, `estimatedRowHeight`, `estimatedSectionFooterHeight`, `estimatedSectionHeaderHeight`, `rowHeight`, `sectionFooterHeight`, `sectionHeaderHeight`, `sectionIndexBackgroundColor`, `sectionIndexColor`, `sectionIndexMinimumDisplayRowCount`, `sectionIndexTrackingBackgroundColor`, `separatorColor`, `separatorInset`, `separatorStyle`, `style`, `tableFooterView`, `tableHeaderView`
* **Not tested** (6): `editingSelectionType`, `ibInsetsContentViewsToSafeArea`, `numberOfPrototypes`, `numberOfSections`, `selectionType`, `springLoaded`

**`tableViewCell`** (view)

* **Partly** (1): `reuseIdentifier`
* **Same** (8): `accessoryType`, `editingAccessoryType`, `focusStyle`, `indentationLevel`, `indentationWidth`, `selectionStyle`, `separatorInset`, `showsReorderControl`
* **Not tested** (3): `image`, `rowHeight`, `shouldIndentWhileEditing`

**`tableViewController`** (controller)

* **Same** (2): `clearsSelectionOnViewWillAppear`, `refreshControl`
* **Not tested** (1): `attributedTitle`

**`tapGestureRecognizer`** (object)

* **Same** (3): `buttonMaskRequired`, `numberOfTapsRequired`, `numberOfTouchesRequired`

**`textField`** (view)

* **Same** (24): `adjustsFontSizeToFit`, `allowsEditingTextAttributes`, `autocapitalizationType`, `autocorrectionType`, `background`, `borderStyle`, `clearButtonMode`, `clearsOnBeginEditing`, `disabledBackground`, `enablesReturnKeyAutomatically`, `font`, `keyboardAppearance`, `keyboardType`, `minimumFontSize`, `placeholder`, `returnKeyType`, `secureTextEntry`, `smartDashesType`, `smartInsertDeleteType`, `smartQuotesType`, `spellCheckingType`, `text`, `textAlignment`, `textColor`
* **Not tested** (4): `adjustsFontForContentSizeCategory`, `attributedText`, `fontDescription`, `sizingRule`

**`textView`** (view)

* **Same** (10): `adjustsFontForContentSizeCategory`, `allowsEditingTextAttributes`, `dataDetectorTypes`, `editable`, `findInteractionEnabled`, `font`, `selectable`, `text`, `textAlignment`, `textColor`
* **Not tested** (2): `attributedText`, `fontDescription`

**`toolbar`** (view)

* **Same** (8): `barStyle`, `barTintColor`, `compactAppearance`, `compactScrollEdgeAppearance`, `scrollEdgeAppearance`, `standardAppearance`, `tintColor`, `translucent`
* **Not tested** (4): `hasCustomCompactAppearance`, `hasCustomCompactScrollEdgeAppearance`, `hasCustomScrollEdgeAppearance`, `hasCustomStandardAppearance`

**`toolbarAppearance`** (key toolbar standardAppearance)

* **Same** (2): `buttonAppearance`, `doneButtonAppearance`

**`view`** (view)

* **Same** (23): `alpha`, `autoresizesSubviews`, `backgroundColor`, `clearsContextBeforeDrawing`, `clipsSubviews`, `contentMode`, `directionalLayoutMargins`, `hidden`, `horizontalCompressionResistancePriority`, `horizontalHuggingPriority`, `insetsLayoutMarginsFromSafeArea`, `layoutMargins`, `layoutMarginsFollowReadableWidth`, `multipleTouchEnabled`, `opaque`, `preservesSuperviewLayoutMargins`, `restorationIdentifier`, `semanticContentAttribute`, `tag`, `tintColor`, `userInteractionEnabled`, `verticalCompressionResistancePriority`, `verticalHuggingPriority`
* **Not tested** (17): `contentStretch_origin_x`, `contentStretch_origin_y`, `contentStretch_size_height`, `contentStretch_size_width`, `explicitDirectionalLayoutMargins`, `explicitLayoutMargins`, `explicitTintColor`, `frame`, `horizontalContentCompressionResistancePriority`, `horizontalContentHuggingPriority`, `installed`, `opaqueForDevice`, `useKeyboardLayoutGuide`, `useSafeAreaLayoutGuide`, `verticalContentCompressionResistancePriority`, `verticalContentHuggingPriority`, `viewLayoutMode`

**`viewController`** (controller)

* **Partly** (2): `interactionActivityTrackingBaseName`, `restorationIdentifier`
* **Same** (10): `automaticallyAdjustsScrollViewInsets`, `definesPresentationContext`, `extendedLayoutIncludesOpaqueBars`, `hidesBottomBarWhenPushed`, `modalPresentationStyle`, `modalTransitionStyle`, `providesPresentationContextTransitionStyle`, `tabBarItem`, `title`, `wantsFullScreenLayout`
* **Not tested** (10): `autoresizesArchivedViewToFullSize`, `contentSizeForViewInPopover`, `explicitStoryboardIdentifier`, `extendsLayoutUnderBottomBars`, `extendsLayoutUnderTopBars`, `freeformSize`, `isDesignatedEntryPoint`, `keyCommands`, `nibName`, `useStoryboardIdentifierAsRestorationIdentifier`

**`visualEffectView`** (view)

* **Not tested** (3): `blurEffectStyle`, `vibrancy`, `vibrancyEffectStyle`

**`webView`** (view)

* **Same** (2): `dataDetectorTypes`, `scalesPageToFit`
* **Not tested** (9): `allowsInlineMediaPlayback`, `gapBetweenPages`, `keyboardDisplayRequiresUserAction`, `mediaPlaybackAllowsAirPlay`, `mediaPlaybackRequiresUserAction`, `pageLength`, `paginationBreakingMode`, `paginationMode`, `suppressesIncrementalRendering`

**`window`** (view)

* **Not tested** (2): `resizesToFullScreen`, `visibleAtLaunch`

**`wkWebView`** (view)

* **Same** (4): `allowsBackForwardNavigationGestures`, `allowsLinkPreview`, `customUserAgent`, `findInteractionEnabled`
* **Not tested** (11): `allowsAirPlayForMediaPlayback`, `allowsInlineMediaPlayback`, `allowsPictureInPictureMediaPlayback`, `applicationNameForUserAgent`, `dataDetectorTypes`, `javaScriptCanOpenWindowsAutomatically`, `javaScriptEnabled`, `mediaTypesRequiringUserActionForPlayback`, `minimumFontSize`, `selectionGranularity`, `supportIncrementalRendering`

## Segues

* **Same** (9): `show`, `showDetail`, `presentation`, `popoverPresentation`, `embed`, `push`, `modal`, `custom`, `unwind`

## Layout attributes of a constraint

* **Same** (20): `left`, `right`, `top`, `bottom`, `leading`, `trailing`, `width`, `height`, `centerX`, `centerY`, `baseline`, `firstBaseline`, `leftMargin`, `rightMargin`, `topMargin`, `bottomMargin`, `leadingMargin`, `trailingMargin`, `centerXWithinMargins`, `centerYWithinMargins`

## Control events of an action

* **Same** (15): `touchDown`, `touchDownRepeat`, `touchDragInside`, `touchDragOutside`, `touchDragEnter`, `touchDragExit`, `touchUpInside`, `touchUpOutside`, `touchCancel`, `valueChanged`, `primaryActionTriggered`, `editingDidBegin`, `editingChanged`, `editingDidEnd`, `editingDidEndOnExit`

## Runtime attribute types

* **Same** (10): `boolean`, `number`, `string`, `point`, `size`, `rect`, `range`, `color`, `image`, `nil`

## Types and states of a button

* **Same** (11): `system`, `detailDisclosure`, `infoLight`, `infoDark`, `contactAdd`, `close`, `normal`, `highlighted`, `disabled`, `selected`, `focused`

## Other features

* **Same** (18): accessibility label, attributed text, custom font, font of a text style, font weight, font for a size class, system colour, menu of a button, constraint to the safe area, constraint to the keyboard, constraint with a multiplier and a priority, constraint that is an inequality, `outlet`, outlet collection, custom class of a view, static table cells, table cell to reuse, static table cell with a content configuration

## Kinds of set in an asset catalogue

* **Refused** (20): `arresourcegroup`, `brandassets`, `complicationset`, `cubetextureset`, `gcdashboardimage`, `gcleaderboard`, `gcleaderboardset`, `glyphset`, `iconbadgeset`, `iconset`, `iconstack`, `iconstackgroup`, `imagestack`, `launchimage`, `modelset`, `sidebariconset`, `solidimagestack`, `stickerpack`, `stickersiconset`, `textureset`
* **Same** (6): `appiconset`, `colorset`, `dataset`, `imageset`, `spriteatlas`, `symbolset`

## Files that a compiler of Xcode reads

* **Refused** (16): `.aimodel` (AIModel), `.air` (MetalLinker), `.dae` (SceneKitTools), `.defs` (MiG), `.imagecatalog` (AssetCatalogCompiler), `.intentdefinition` (Intents), `.metal` (MetalCompiler), `.mig` (MiG), `.mlkitmodel` (CoreML), `.mlmodel` (CoreML), `.mlpackage` (CoreML), `.referenceobject` (ReferenceObject), `.rkassets` (RealityAssets), `.skybox` (CompileSkybox), `.xcmappingmodel` (CoreData), `.xcstickers` (AssetCatalogCompiler)
* **Known** (33): `.C` (Clang, DefaultCompiler), `.M` (Clang, DefaultCompiler), `.atlas` (GenerateTextureAtlas), `.c` (Clang, DefaultCompiler), `.c++` (Clang, DefaultCompiler), `.cc` (Clang, DefaultCompiler), `.cp` (Clang, DefaultCompiler), `.cpp` (Clang, DefaultCompiler), `.cxx` (Clang, DefaultCompiler), `.dict` (CopyPlistFile), `.docc` (Documentation), `.icon` (AssetCatalogCompiler), `.m` (Clang, DefaultCompiler), `.mm` (Clang, DefaultCompiler), `.nib` (IBPostprocessor), `.nib~` (IBPostprocessor), `.plist` (CopyPlistFile), `.png` (CopyPNGFile), `.s` (Clang, DefaultCompiler), `.scnassets` (SceneKitTools), `.scncache` (SceneKitTools), `.storyboard` (IBStoryboardCompiler), `.storyboardc` (IBStoryboardLinker, IBStoryboardPostprocessor), `.strings` (CopyStringsFile), `.stringsdict` (CopyStringsFile), `.swift` (Swift), `.tcc` (Clang, DefaultCompiler), `.xcappextensionpoints` (XCAppExtensionPoints), `.xcassets` (AssetCatalogCompiler), `.xcdatamodel` (CoreData), `.xcdatamodeld` (CoreData), `.xcstrings` (XCStrings), `.xib` (IBCompiler)

## Options of `xcodebuild`

* **Refused** (104): `-allowProvisioningDeviceRegistration`, `-allowProvisioningUpdates`, `-alltargets`, `-arch`, `-architecture`, `-authenticationKeyID`, `-authenticationKeyIssuerID`, `-authenticationKeyPath`, `-checkFirstLaunchStatus`, `-clonedSourcePackagesDirPath`, `-codesizeProfileOutputDir`, `-collect-test-diagnostics`, `-convert-project`, `-create-xcframework`, `-default-test-execution-time-allowance`, `-defaultLanguage`, `-defaultPackageRegistryURL`, `-deleteComponent`, `-destination-timeout`, `-disableAutomaticPackageResolution`, `-disablePackageRepositoryCache`, `-downloadAllPlatforms`, `-downloadComponent`, `-downloadPlatform`, `-enableAddressSanitizer`, `-enableCodeCoverage`, `-enableCodesizeProfile`, `-enablePerformanceTestsDiagnostics`, `-enableThreadSanitizer`, `-enableUndefinedBehaviorSanitizer`, `-enumerate-tests`, `-exportArchive`, `-exportLanguage`, `-exportLocalizations`, `-exportNotarizedApp`, `-exportOptionsPlist`, `-exportPath`, `-find-executable`, `-find-library`, `-help`, `-hideShellScriptEnvironment`, `-importComponent`, `-importLocalizations`, `-importPath`, `-importPlatform`, `-jobs`, `-json`, `-license`, `-localizationPath`, `-maximum-concurrent-test-device-destinations`, `-maximum-concurrent-test-simulator-destinations`, `-maximum-parallel-testing-workers`, `-maximum-test-execution-time-allowance`, `-modelCode`, `-only-test-configuration`, `-only-testing`, `-onlyUsePackageVersionsFromResolvedFile`, `-osVersion`, `-packageAuthorizationProvider`, `-packageCachePath`, `-packageDependencySCMToRegistryTransformation`, `-packageFingerprintPolicy`, `-packageSigningEntityPolicy`, `-parallel-testing-enabled`, `-parallel-testing-worker-count`, `-parallelizeTargets`, `-platform`, `-prepareDeviceSupport`, `-resolvePackageDependencies`, `-resultBundlePath`, `-resultBundleVersion`, `-resultStreamPath`, `-retry-tests-on-failure`, `-run-tests-until-failure`, `-runFirstLaunch`, `-scmProvider`, `-showBuildSettingsForIndex`, `-showBuildTimingSummary`, `-showComponent`, `-showTestPlans`, `-showdestinations`, `-showsdks`, `-skip-test-configuration`, `-skip-testing`, `-skipMacroValidation`, `-skipPackagePluginValidation`, `-skipPackageSignatureValidation`, `-skipPackageUpdates`, `-skipUnavailableActions`, `-test-enumeration-format`, `-test-enumeration-output-path`, `-test-enumeration-style`, `-test-iterations`, `-test-repetition-relaunch-enabled`, `-test-timeouts-enabled`, `-testLanguage`, `-testPlan`, `-testProductsPath`, `-testRegion`, `-toolchain`, `-usage`, `-verbose`, `-xcconfig`, `-xctestrun`
* **Known** (13): `-archivePath`, `-configuration`, `-derivedDataPath`, `-destination`, `-list`, `-project`, `-quiet`, `-scheme`, `-sdk`, `-showBuildSettings`, `-target`, `-version`, `-workspace`
