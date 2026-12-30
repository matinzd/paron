// Loads every scene of the storyboards in the app, and prints where its views are:
// first as they come out of the nib, then on the screen. `scripts/check-storyboards.sh`
// compares the output for the nibs of Paron with the output for the ones of ibtool.
// The output goes to the file in the first argument, or to the console without one.
#import <ARKit/ARKit.h>
#import <AVKit/AVKit.h>
#import <GLKit/GLKit.h>
#import <MapKit/MapKit.h>
#import <MetalKit/MetalKit.h>
#import <SceneKit/SceneKit.h>
#import <SpriteKit/SpriteKit.h>
#import <UIKit/UIKit.h>
#import <WebKit/WebKit.h>

// A colour in the light and in the dark appearance.
static NSString *Describe(UIColor *colour) {
    if (!colour) return @"none";
    NSMutableArray<NSString *> *looks = [NSMutableArray array];
    for (NSNumber *style in @[ @(UIUserInterfaceStyleLight), @(UIUserInterfaceStyleDark) ]) {
        UITraitCollection *traits =
            [UITraitCollection traitCollectionWithUserInterfaceStyle:style.integerValue];
        CGFloat red = 0, green = 0, blue = 0, alpha = 0;
        [[colour resolvedColorWithTraitCollection:traits] getRed:&red
                                                           green:&green
                                                            blue:&blue
                                                           alpha:&alpha];
        [looks addObject:[NSString stringWithFormat:@"%.9g %.9g %.9g %.9g", red, green, blue, alpha]];
    }
    return [looks componentsJoinedByString:@" / "];
}

@class CollectionSource;
static void FillCollections(UIView *view, CollectionSource *source);

// Asks a collection view for one of each cell, and for the header and footer of
// Collections.storyboard.
@interface CollectionSource : NSObject <UICollectionViewDataSource>
@property (nonatomic) NSArray<NSString *> *cells;
@end

@implementation CollectionSource

- (NSInteger)collectionView:(UICollectionView *)view numberOfItemsInSection:(NSInteger)section {
    return self.cells.count;
}

- (UICollectionViewCell *)collectionView:(UICollectionView *)view
                  cellForItemAtIndexPath:(NSIndexPath *)path {
    UICollectionViewCell *cell =
        [view dequeueReusableCellWithReuseIdentifier:self.cells[path.item] forIndexPath:path];
    FillCollections(cell.contentView, self);
    return cell;
}

- (UICollectionReusableView *)collectionView:(UICollectionView *)view
           viewForSupplementaryElementOfKind:(NSString *)kind
                                 atIndexPath:(NSIndexPath *)path {
    BOOL isHeader = [kind isEqualToString:UICollectionElementKindSectionHeader];
    return [view dequeueReusableSupplementaryViewOfKind:kind
                                    withReuseIdentifier:isHeader ? @"Header" : @"Footer"
                                           forIndexPath:path];
}

@end

// The source of every collection view with a flow layout, which is the only one here that
// shows something.
static void FillCollections(UIView *view, CollectionSource *source) {
    if ([view isKindOfClass:UICollectionView.class]) {
        UICollectionView *collection = (UICollectionView *)view;
        if ([collection.collectionViewLayout isKindOfClass:UICollectionViewFlowLayout.class]) {
            collection.dataSource = source;
        }
        return;
    }
    for (UIView *subview in view.subviews) FillCollections(subview, source);
}

// The outlet of a cell of Collections.storyboard.
@implementation UICollectionViewCell (Outlets)

- (void)setTitle:(UILabel *)title {
    title.text = [title.text stringByAppendingString:@" title"];
}

@end

static void PrintView(UIView *view, int depth);

// The backgrounds of Backgrounds.storyboard. The one of a selected cell is not on the screen.
static void PrintBackgrounds(UIView *view) {
    if ([view isKindOfClass:UICollectionView.class]) {
        UICollectionView *collection = (UICollectionView *)view;
        PrintView(collection.backgroundView, 0);
        for (NSInteger item = 0; item < 2; item++) {
            NSIndexPath *path = [NSIndexPath indexPathForItem:item inSection:0];
            UICollectionViewCell *cell = [collection cellForItemAtIndexPath:path];
            printf("item %ld %s\n", (long)item, NSStringFromClass(cell.class).UTF8String);
            if (cell.backgroundView) PrintView(cell.backgroundView, 1);
            if (cell.selectedBackgroundView) PrintView(cell.selectedBackgroundView, 1);
        }
    } else if ([view isKindOfClass:UITableView.class]) {
        UITableView *table = (UITableView *)view;
        PrintView(table.backgroundView, 0);
        for (NSString *identifier in @[ @"One", @"Two" ]) {
            UITableViewCell *cell = [table dequeueReusableCellWithIdentifier:identifier];
            printf("cell %s\n", identifier.UTF8String);
            PrintView(cell, 1);
            if (cell.selectedBackgroundView) PrintView(cell.selectedBackgroundView, 1);
        }
    } else {
        for (UIView *subview in view.subviews) PrintBackgrounds(subview);
    }
}

static void PrintLayout(UICollectionView *view, int depth) {
    printf("%*s  layout %s, prefetches %d, springs %d\n", depth * 2, "",
           NSStringFromClass(view.collectionViewLayout.class).UTF8String, view.prefetchingEnabled,
           view.springLoaded);
    if (![view.collectionViewLayout isKindOfClass:UICollectionViewFlowLayout.class]) return;
    UICollectionViewFlowLayout *flow = (UICollectionViewFlowLayout *)view.collectionViewLayout;
    printf("%*s  item %s estimated %s spacing %g %g header %s footer %s inset %s from %ld direction %ld\n",
           depth * 2, "", NSStringFromCGSize(flow.itemSize).UTF8String,
           NSStringFromCGSize(flow.estimatedItemSize).UTF8String, flow.minimumLineSpacing,
           flow.minimumInteritemSpacing, NSStringFromCGSize(flow.headerReferenceSize).UTF8String,
           NSStringFromCGSize(flow.footerReferenceSize).UTF8String,
           NSStringFromUIEdgeInsets(flow.sectionInset).UTF8String, (long)flow.sectionInsetReference,
           (long)flow.scrollDirection);
}

// The effect view with a class of its own in Effects.storyboard.
@interface SampleEffect : UIVisualEffectView
@end

@implementation SampleEffect
@end

// The segmented control with a class of its own in Pickers.storyboard.
@interface SampleSegments : UISegmentedControl
@end

@implementation SampleSegments
@end

// What the picker in Pickers.storyboard asks its controller.
@interface UIViewController (SampleRows) <UIPickerViewDataSource, UIPickerViewDelegate>
@end

@implementation UIViewController (SampleRows)
- (NSInteger)numberOfComponentsInPickerView:(UIPickerView *)picker {
    return 2;
}
- (NSInteger)pickerView:(UIPickerView *)picker numberOfRowsInComponent:(NSInteger)component {
    return 5;
}
- (NSString *)pickerView:(UIPickerView *)picker
             titleForRow:(NSInteger)row
            forComponent:(NSInteger)component {
    return [NSString stringWithFormat:@"Row %ld", (long)row];
}
@end

// Without the addresses of the objects, which are others each time.
static NSString *WithoutAddresses(NSString *text) {
    return [text stringByReplacingOccurrencesOfString:@"0x[0-9a-f]+"
                                           withString:@"0x"
                                              options:NSRegularExpressionSearch
                                                range:NSMakeRange(0, text.length)];
}

// The settings of a view of another framework, or nil if it is not one of them.
static NSArray<NSString *> *FrameworkSettings(UIView *view) {
    if ([view isKindOfClass:WKWebView.class]) {
        return @[
            @"allowsBackForwardNavigationGestures", @"customUserAgent", @"allowsLinkPreview",
            @"findInteractionEnabled", @"configuration.suppressesIncrementalRendering",
            @"configuration.applicationNameForUserAgent",
            @"configuration.allowsAirPlayForMediaPlayback", @"configuration.dataDetectorTypes",
            @"configuration.allowsInlineMediaPlayback",
            @"configuration.mediaTypesRequiringUserActionForPlayback",
            @"configuration.selectionGranularity", @"configuration.ignoresViewportScaleLimits",
            @"configuration.allowsPictureInPictureMediaPlayback",
            @"configuration.preferences.minimumFontSize",
            @"configuration.preferences.javaScriptCanOpenWindowsAutomatically",
            @"configuration.defaultWebpagePreferences.allowsContentJavaScript",
        ];
    }
    if ([view isKindOfClass:MKMapView.class]) {
        return @[
            @"mapType", @"zoomEnabled", @"scrollEnabled", @"rotateEnabled", @"pitchEnabled",
            @"showsCompass", @"showsScale", @"showsTraffic", @"showsBuildings",
            @"showsUserLocation", @"preferredConfiguration.class",
            @"preferredConfiguration.elevationStyle",
        ];
    }
    if ([view isKindOfClass:SCNView.class]) {
        return @[
            @"playing", @"loops", @"autoenablesDefaultLighting", @"jitteringEnabled",
            @"allowsCameraControl", @"antialiasingMode", @"scene",
        ];
    }
    if ([view isKindOfClass:SKView.class]) {
        return @[
            @"preferredFramesPerSecond", @"paused", @"asynchronous", @"allowsTransparency",
            @"ignoresSiblingOrder", @"shouldCullNonVisibleNodes", @"scene",
        ];
    }
    if ([view isKindOfClass:MTKView.class]) {
        return @[
            @"colorPixelFormat", @"depthStencilPixelFormat", @"sampleCount", @"clearDepth",
            @"clearStencil", @"preferredFramesPerSecond", @"enableSetNeedsDisplay", @"paused",
            @"autoResizeDrawable", @"framebufferOnly", @"presentsWithTransaction",
        ];
    }
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
    if ([view isKindOfClass:GLKView.class]) {
#pragma clang diagnostic pop
        return @[
            @"drawableColorFormat", @"drawableDepthFormat", @"drawableStencilFormat",
            @"drawableMultisample", @"enableSetNeedsDisplay",
        ];
    }
    return nil;
}

// The settings of a control that picks something, or nil if it is not one of them.
static NSArray<NSString *> *PickerSettings(UIView *view) {
    if ([view isKindOfClass:UISegmentedControl.class]) {
        return @[
            @"selectedSegmentIndex", @"momentary", @"apportionsSegmentWidthsByContent",
            @"springLoaded", @"numberOfSegments",
        ];
    }
    if ([view isKindOfClass:UIDatePicker.class]) {
        // The date of one that shows the current time is another one each time.
        BOOL isNow = fabs(((UIDatePicker *)view).date.timeIntervalSinceNow) < 86400;
        return [@[
            @"datePickerMode", @"preferredDatePickerStyle", @"datePickerStyle", @"minuteInterval",
            @"countDownDuration", @"locale.localeIdentifier", @"minimumDate", @"maximumDate",
        ] arrayByAddingObjectsFromArray:isNow ? @[] : @[ @"date" ]];
    }
    if ([view isKindOfClass:UIPickerView.class]) return @[ @"numberOfComponents" ];
    if ([view isKindOfClass:UIColorWell.class]) return @[ @"title", @"supportsAlpha" ];
    if ([view isKindOfClass:UIPasteControl.class]) {
        return @[ @"configuration.displayMode", @"configuration.cornerStyle", @"target" ];
    }
    if ([view isKindOfClass:UIRefreshControl.class]) {
        return @[ @"refreshing", @"attributedTitle" ];
    }
    return nil;
}

// What a control that picks something shows, and what it tells when that changes.
static void PrintPicker(UIView *view, int depth) {
    if ([view isKindOfClass:UISegmentedControl.class]) {
        UISegmentedControl *control = (UISegmentedControl *)view;
        printf("%*s  selected %s\n", depth * 2, "",
               Describe(control.selectedSegmentTintColor).UTF8String);
        for (NSUInteger index = 0; index < control.numberOfSegments; index++) {
            printf("%*s  segment %s image %s width %g offset %s enabled %d\n", depth * 2, "",
                   [control titleForSegmentAtIndex:index].UTF8String ?: "none",
                   NSStringFromCGSize([control imageForSegmentAtIndex:index].size).UTF8String,
                   [control widthForSegmentAtIndex:index],
                   NSStringFromCGSize([control contentOffsetForSegmentAtIndex:index]).UTF8String,
                   [control isEnabledForSegmentAtIndex:index]);
        }
    }
    if ([view isKindOfClass:UIColorWell.class]) {
        printf("%*s  colour %s\n", depth * 2, "",
               Describe(((UIColorWell *)view).selectedColor).UTF8String);
    }
    if (![view isKindOfClass:UIControl.class]) return;
    UIControl *control = (UIControl *)view;
    printf("%*s  enabled %d tint %s aligned %ld %ld\n", depth * 2, "", control.enabled,
           Describe(control.tintColor).UTF8String, (long)control.contentHorizontalAlignment,
           (long)control.contentVerticalAlignment);
    for (id target in control.allTargets) {
        NSArray *actions = [control actionsForTarget:target
                                     forControlEvent:UIControlEventValueChanged];
        printf("%*s  tells %s %s\n", depth * 2, "",
               NSStringFromClass([target class]).UTF8String,
               [actions componentsJoinedByString:@" "].UTF8String ?: "nothing");
    }
}

// The table of Rows.storyboard, which has an outlet to one of its cells.
@interface SampleRows : UITableViewController
@property(nonatomic, weak) IBOutlet UITableViewCell *row;
@end

@implementation SampleRows
@end

// The texts of a cell, and the look that their style gives them.
static void PrintText(NSString *name, UIListContentTextProperties *look, NSString *text, int depth) {
    printf("%*s  %s '%s' font %s %g colour %s lines %ld smallest %g transform %ld\n", depth * 2, "",
           name.UTF8String, text.UTF8String ?: "none", look.font.fontName.UTF8String,
           look.font.pointSize, Describe(look.color).UTF8String, (long)look.numberOfLines,
           look.minimumScaleFactor, (long)look.transform);
}

static void PrintContent(UIListContentConfiguration *content, int depth) {
    PrintText(@"text", content.textProperties, content.text, depth);
    PrintText(@"second text", content.secondaryTextProperties, content.secondaryText, depth);
    NSDirectionalEdgeInsets margins = content.directionalLayoutMargins;
    printf("%*s  content margins %s side by side %d padding %g %g %g\n", depth * 2, "",
           NSStringFromDirectionalEdgeInsets(margins).UTF8String,
           content.prefersSideBySideTextAndSecondaryText, content.imageToTextPadding,
           content.textToSecondaryTextHorizontalPadding, content.textToSecondaryTextVerticalPadding);
}

static void PrintView(UIView *view, int depth) {
    printf("%*s%s %s mask %lu%s\n", depth * 2, "", NSStringFromClass(view.class).UTF8String,
           NSStringFromCGRect(view.frame).UTF8String, (unsigned long)view.autoresizingMask,
           view.hidden ? " hidden" : "");
    printf("%*s  margins %s background %s alpha %g tag %ld corner %g border %g z %g\n", depth * 2, "",
           NSStringFromUIEdgeInsets(view.layoutMargins).UTF8String,
           Describe(view.backgroundColor).UTF8String, view.alpha, (long)view.tag,
           view.layer.cornerRadius, view.layer.borderWidth, view.layer.zPosition);
    if ([view isKindOfClass:UITableView.class]) {
        printf("%*s  separators %ld\n", depth * 2, "", (long)((UITableView *)view).separatorStyle);
    }
    if ([view isKindOfClass:UITableViewCell.class]) {
        id content = ((UITableViewCell *)view).contentConfiguration;
        if ([content isKindOfClass:UIListContentConfiguration.class]) PrintContent(content, depth);
    }
    if ([view isKindOfClass:UICollectionView.class]) PrintLayout((UICollectionView *)view, depth);
    if ([view isKindOfClass:UIImageView.class]) {
        UIImage *image = ((UIImageView *)view).image;
        printf("%*s  image of %s, rendered %ld\n", depth * 2, "",
               NSStringFromCGSize(image.size).UTF8String, (long)image.renderingMode);
    }
    if ([view isKindOfClass:UILabel.class]) {
        UILabel *label = (UILabel *)view;
        printf("%*s  font %s %g colour %s\n", depth * 2, "", label.font.fontName.UTF8String,
               label.font.pointSize, Describe(label.textColor).UTF8String);
    }
    if ([view isKindOfClass:UIStackView.class]) {
        UIStackView *stack = (UIStackView *)view;
        printf("%*s  axis %ld alignment %ld distribution %ld spacing %g holds %lu\n", depth * 2, "",
               (long)stack.axis, (long)stack.alignment, (long)stack.distribution, stack.spacing,
               (unsigned long)stack.arrangedSubviews.count);
    }
    if ([view isKindOfClass:UISwitch.class]) {
        printf("%*s  on %s\n", depth * 2, "", Describe(((UISwitch *)view).onTintColor).UTF8String);
    }
    if ([view isKindOfClass:UIVisualEffectView.class]) {
        UIVisualEffectView *effect = (UIVisualEffectView *)view;
        printf("%*s  effect %s, content tint %s\n", depth * 2, "",
               WithoutAddresses(effect.effect.description).UTF8String,
               Describe(effect.contentView.tintColor).UTF8String);
    }
    NSArray<NSString *> *settings = PickerSettings(view);
    if (settings) PrintPicker(view, depth);
    settings = settings ?: FrameworkSettings(view);
    for (NSString *setting in settings) {
        printf("%*s  %s %s\n", depth * 2, "", setting.UTF8String,
               WithoutAddresses([[view valueForKeyPath:setting] description]).UTF8String ?: "none");
    }
    if ([view isKindOfClass:MTKView.class]) {
        MTLClearColor clear = ((MTKView *)view).clearColor;
        printf("%*s  clearColor %g %g %g %g\n", depth * 2, "", clear.red, clear.green, clear.blue,
               clear.alpha);
    }
    // What is inside a bar, such a control or a view of another framework belongs to the system,
    // not to the nib.
    if ([view isKindOfClass:UINavigationBar.class] || [view isKindOfClass:UIToolbar.class]) return;
    if (settings) return;
    for (UIView *subview in view.subviews) PrintView(subview, depth + 1);
}

static NSString *DescribeText(NSDictionary<NSAttributedStringKey, id> *look) {
    UIFont *font = look[NSFontAttributeName];
    NSShadow *shadow = look[NSShadowAttributeName];
    return [NSString stringWithFormat:@"font %@ %g colour %@ shadow %@ %@", font.fontName,
                                      font.pointSize, Describe(look[NSForegroundColorAttributeName]),
                                      NSStringFromCGSize(shadow.shadowOffset),
                                      Describe(shadow.shadowColor)];
}

static void PrintMenu(UIMenu *menu, int depth) {
    printf("%*smenu %s\n", depth * 2, "", menu.title.UTF8String);
    for (UIMenuElement *child in menu.children) {
        if ([child isKindOfClass:UIMenu.class]) {
            PrintMenu((UIMenu *)child, depth + 1);
            continue;
        }
        UICommand *command = (UICommand *)child;
        printf("%*scommand %s action %s attributes %lu state %ld\n", depth * 2 + 2, "",
               command.title.UTF8String, NSStringFromSelector(command.action).UTF8String,
               (unsigned long)command.attributes, (long)command.state);
    }
}

static void PrintButton(const char *place, UIBarButtonItem *button) {
    if (!button) return;
    printf("%s button %s style %ld tag %ld width %g%s%s%s%s identifier %s\n", place,
           button.title.UTF8String ?: "without a title", (long)button.style, (long)button.tag,
           button.width, button.enabled ? "" : " disabled", button.hidden ? " hidden" : "",
           button.springLoaded ? " springs" : "",
           button.changesSelectionAsPrimaryAction ? " selects" : "",
           button.accessibilityIdentifier.UTF8String ?: "none");
    printf("  images %s %s %s insets %s %s %s tint %s\n",
           NSStringFromCGSize(button.image.size).UTF8String,
           NSStringFromCGSize(button.landscapeImagePhone.size).UTF8String,
           NSStringFromCGSize(button.largeContentSizeImage.size).UTF8String,
           NSStringFromUIEdgeInsets(button.imageInsets).UTF8String,
           NSStringFromUIEdgeInsets(button.landscapeImagePhoneInsets).UTF8String,
           NSStringFromUIEdgeInsets(button.largeContentSizeImageInsets).UTF8String,
           Describe(button.tintColor).UTF8String);
    if (button.menu) PrintMenu(button.menu, 1);
    if (button.customView) PrintView(button.customView, 1);
    if (!button.action) return;
    // What a tap does. The target of a segue has a private class.
    printf("  sends %s to a %s\n", NSStringFromSelector(button.action).UTF8String,
           NSStringFromClass([button.target class]).UTF8String);
    [UIApplication.sharedApplication sendAction:button.action
                                             to:button.target
                                           from:button
                                       forEvent:nil];
}

static void PrintItem(UINavigationItem *item) {
    printf("item %s prompt %s large title %ld style %ld supplements %d\n",
           item.title.UTF8String ?: "without a title", item.prompt.UTF8String ?: "none",
           (long)item.largeTitleDisplayMode, (long)item.style, item.leftItemsSupplementBackButton);
    PrintButton("back", item.backBarButtonItem);
    for (UIBarButtonItem *button in item.leftBarButtonItems) PrintButton("left", button);
    if (item.titleView) PrintView(item.titleView, 1);
    for (UIBarButtonItemGroup *group in item.centerItemGroups) {
        printf("group of %lu\n", (unsigned long)group.barButtonItems.count);
        PrintButton("representative", group.representativeItem);
        for (UIBarButtonItem *button in group.barButtonItems) PrintButton("center", button);
    }
    for (UIBarButtonItem *button in item.rightBarButtonItems) PrintButton("right", button);
}

static void PrintAppearance(const char *name, UIBarAppearance *appearance) {
    printf("%s appearance is a %s background %s shadow %s\n", name,
           appearance ? NSStringFromClass(appearance.class).UTF8String : "nil",
           Describe(appearance.backgroundColor).UTF8String,
           Describe(appearance.shadowColor).UTF8String);
    if (![appearance isKindOfClass:UINavigationBarAppearance.class]) return;
    UINavigationBarAppearance *look = (UINavigationBarAppearance *)appearance;
    printf("  title %s\n  large title %s\n  offset %g %g\n",
           DescribeText(look.titleTextAttributes).UTF8String,
           DescribeText(look.largeTitleTextAttributes).UTF8String,
           look.titlePositionAdjustment.horizontal, look.titlePositionAdjustment.vertical);
}

static void PrintNavigationBar(UINavigationBar *bar) {
    printf("navigation bar style %ld translucent %d large titles %d tint %s bar tint %s\n",
           (long)bar.barStyle, bar.translucent, bar.prefersLargeTitles,
           Describe(bar.tintColor).UTF8String, Describe(bar.barTintColor).UTF8String);
    printf("  images %s %s %s\n  title %s\n  large title %s\n",
           NSStringFromCGSize(bar.shadowImage.size).UTF8String,
           NSStringFromCGSize(bar.backIndicatorImage.size).UTF8String,
           NSStringFromCGSize(bar.backIndicatorTransitionMaskImage.size).UTF8String,
           DescribeText(bar.titleTextAttributes).UTF8String,
           DescribeText(bar.largeTitleTextAttributes).UTF8String);
    PrintAppearance("standard", bar.standardAppearance);
    PrintAppearance("compact", bar.compactAppearance);
    PrintAppearance("scroll edge", bar.scrollEdgeAppearance);
    for (UINavigationItem *item in bar.items) PrintItem(item);
}

static void PrintToolbar(UIToolbar *bar) {
    printf("toolbar style %ld translucent %d tint %s bar tint %s\n", (long)bar.barStyle,
           bar.translucent, Describe(bar.tintColor).UTF8String,
           Describe(bar.barTintColor).UTF8String);
    PrintAppearance("standard", bar.standardAppearance);
    PrintAppearance("compact", bar.compactAppearance);
    PrintAppearance("scroll edge", bar.scrollEdgeAppearance);
    for (UIBarButtonItem *button in bar.items) PrintButton("toolbar", button);
}

static void PrintTabBar(UITabBar *bar) {
    printf("tab bar style %ld translucent %d positioning %ld width %g spacing %g bar tint %s\n",
           (long)bar.barStyle, bar.translucent, (long)bar.itemPositioning, bar.itemWidth,
           bar.itemSpacing, Describe(bar.barTintColor).UTF8String);
    PrintAppearance("standard", bar.standardAppearance);
    PrintAppearance("scroll edge", bar.scrollEdgeAppearance);
    for (UITabBarItem *item in bar.items) {
        printf("tab %s badge %s %s tag %ld image %s%s%s\n",
               item.title.UTF8String ?: "without a title", item.badgeValue.UTF8String ?: "none",
               Describe(item.badgeColor).UTF8String, (long)item.tag,
               NSStringFromCGSize(item.image.size).UTF8String, item.enabled ? "" : " disabled",
               item == bar.selectedItem ? " selected" : "");
    }
}

// The bars that are views in a storyboard, and not the ones of a controller.
static void PrintBarViews(UIView *view) {
    if ([view isKindOfClass:UINavigationBar.class]) return PrintNavigationBar((UINavigationBar *)view);
    if ([view isKindOfClass:UIToolbar.class]) return PrintToolbar((UIToolbar *)view);
    if ([view isKindOfClass:UITabBar.class]) return PrintTabBar((UITabBar *)view);
    for (UIView *subview in view.subviews) PrintBarViews(subview);
}

// The bars of a controller of Bars.storyboard, what it shows in them, and what a tap on each
// button does.
static void PrintBars(UIViewController *controller) {
    if ([controller isKindOfClass:UINavigationController.class]) {
        UINavigationController *navigation = (UINavigationController *)controller;
        printf("toolbar hidden %d, hides %d %d %d %d\n", navigation.toolbarHidden,
               navigation.hidesBarsOnSwipe, navigation.hidesBarsOnTap,
               navigation.hidesBarsWhenVerticallyCompact,
               navigation.hidesBarsWhenKeyboardAppears);
        PrintNavigationBar(navigation.navigationBar);
        PrintToolbar(navigation.toolbar);
        return;
    }
    if ([controller isKindOfClass:UITabBarController.class]) {
        PrintTabBar(((UITabBarController *)controller).tabBar);
        return;
    }
    PrintItem(controller.navigationItem);
    for (UIBarButtonItem *button in controller.toolbarItems) PrintButton("tool", button);
    PrintBarViews(controller.view);
}

// The recognizer with a class of its own in Gestures.storyboard.
@interface SampleTap : UITapGestureRecognizer
@end

@implementation SampleTap
@end

// The gesture recognizers of the views, with what each one waits for and what it does then.
static void PrintRecognizers(UIView *view) {
    for (UIGestureRecognizer *recognizer in view.gestureRecognizers) {
        // It has the targets and the actions, and also the addresses of the objects.
        NSString *text = WithoutAddresses(recognizer.description);
        printf("%s of a %s: %s\n  enabled %d cancels %d delays %d %d exclusive %d touches %s presses %s\n",
               NSStringFromClass(recognizer.class).UTF8String,
               NSStringFromClass(view.class).UTF8String, text.UTF8String, recognizer.enabled,
               recognizer.cancelsTouchesInView, recognizer.delaysTouchesBegan,
               recognizer.delaysTouchesEnded, recognizer.requiresExclusiveTouchType,
               [recognizer.allowedTouchTypes componentsJoinedByString:@" "].UTF8String,
               [recognizer.allowedPressTypes componentsJoinedByString:@" "].UTF8String);
        printf("  name %s delegate %s\n", recognizer.name.UTF8String ?: "none",
               NSStringFromClass([(id)recognizer.delegate class]).UTF8String ?: "none");
        if ([recognizer isKindOfClass:UITapGestureRecognizer.class]) {
            UITapGestureRecognizer *tap = (UITapGestureRecognizer *)recognizer;
            printf("  taps %lu touches %lu buttons %ld\n", (unsigned long)tap.numberOfTapsRequired,
                   (unsigned long)tap.numberOfTouchesRequired, (long)tap.buttonMaskRequired);
        }
        if ([recognizer isKindOfClass:UILongPressGestureRecognizer.class]) {
            UILongPressGestureRecognizer *press = (UILongPressGestureRecognizer *)recognizer;
            printf("  taps %lu touches %lu for %g moves %g\n",
                   (unsigned long)press.numberOfTapsRequired,
                   (unsigned long)press.numberOfTouchesRequired, press.minimumPressDuration,
                   press.allowableMovement);
        }
        if ([recognizer isKindOfClass:UIPanGestureRecognizer.class]) {
            UIPanGestureRecognizer *pan = (UIPanGestureRecognizer *)recognizer;
            printf("  touches %lu to %lu scrolls %ld\n", (unsigned long)pan.minimumNumberOfTouches,
                   (unsigned long)pan.maximumNumberOfTouches, (long)pan.allowedScrollTypesMask);
        }
        if ([recognizer isKindOfClass:UIScreenEdgePanGestureRecognizer.class]) {
            printf("  edges %lu\n",
                   (unsigned long)((UIScreenEdgePanGestureRecognizer *)recognizer).edges);
        }
        if ([recognizer isKindOfClass:UISwipeGestureRecognizer.class]) {
            UISwipeGestureRecognizer *swipe = (UISwipeGestureRecognizer *)recognizer;
            printf("  touches %lu direction %lu\n", (unsigned long)swipe.numberOfTouchesRequired,
                   (unsigned long)swipe.direction);
        }
    }
    for (UIView *subview in view.subviews) PrintRecognizers(subview);
}

// The controller with a class of its own in Controllers.storyboard.
@interface SampleHost : UIViewController
@end

@implementation SampleHost
@end

// What a controller says about itself, and about the ones inside.
static void PrintController(UIViewController *controller, int depth) {
    printf("%*s%s title %s, bar title %s, tab %s\n", depth * 2, "",
           NSStringFromClass(controller.class).UTF8String, controller.title.UTF8String ?: "none",
           controller.navigationItem.title.UTF8String ?: "none",
           controller.tabBarItem.title.UTF8String ?: "none");
    if ([controller isKindOfClass:UISplitViewController.class]) {
        UISplitViewController *split = (UISplitViewController *)controller;
        printf("  style %ld, primary %g to %g (%g)\n", (long)split.style,
               split.minimumPrimaryColumnWidth, split.maximumPrimaryColumnWidth,
               split.preferredPrimaryColumnWidthFraction);
        printf("  gesture %d edge %ld background %ld mode %ld\n", split.presentsWithGesture,
               (long)split.primaryEdge, (long)split.primaryBackgroundStyle,
               (long)split.preferredDisplayMode);
        // Only one with columns can tell the rest.
        if (split.style != UISplitViewControllerStyleUnspecified) {
            printf("  behaviour %ld\n", (long)split.preferredSplitBehavior);
            for (NSInteger column = 0; column < 4; column++) {
                UIViewController *inside = [split viewControllerForColumn:column];
                printf("  column %ld is %s\n", (long)column, inside.title.UTF8String ?: "none");
            }
        }
        if (split.style == UISplitViewControllerStyleTripleColumn) {
            printf("  supplementary %g to %g (%g)\n", split.minimumSupplementaryColumnWidth,
                   split.maximumSupplementaryColumnWidth,
                   split.preferredSupplementaryColumnWidthFraction);
        }
    }
    if ([controller isKindOfClass:UIPageViewController.class]) {
        UIPageViewController *pages = (UIPageViewController *)controller;
        printf("  transition %ld orientation %ld spine %ld double %d\n",
               (long)pages.transitionStyle, (long)pages.navigationOrientation,
               (long)pages.spineLocation, pages.doubleSided);
    }
    if ([controller isKindOfClass:AVPlayerViewController.class]) {
        AVPlayerViewController *player = (AVPlayerViewController *)controller;
        printf("  controls %d gravity %s\n", player.showsPlaybackControls,
               player.videoGravity.UTF8String);
    }
    if ([controller isKindOfClass:UIImagePickerController.class]) {
        printf("  edits %d\n", ((UIImagePickerController *)controller).allowsEditing);
    }
    if ([controller isKindOfClass:MKLookAroundViewController.class]) {
        MKLookAroundViewController *street = (MKLookAroundViewController *)controller;
        printf("  navigation %d labels %d\n", street.navigationEnabled, street.showsRoadLabels);
    }
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
    if ([controller isKindOfClass:GLKViewController.class]) {
        GLKViewController *frames = (GLKViewController *)controller;
        printf("  frames %ld pauses %d resumes %d\n", (long)frames.preferredFramesPerSecond,
               frames.pauseOnWillResignActive, frames.resumeOnDidBecomeActive);
    }
#pragma clang diagnostic pop
    for (UIViewController *child in controller.childViewControllers) {
        PrintController(child, depth + 1);
    }
}

// What the controllers in Older.storyboard say about their edges and their size.
static void PrintEdges(UIViewController *controller) {
    printf("edges %lu, size %s\n", (unsigned long)controller.edgesForExtendedLayout,
           NSStringFromCGSize(controller.preferredContentSize).UTF8String);
    if (![controller isKindOfClass:UITableViewController.class]) return;
    UIRefreshControl *refresh = ((UITableViewController *)controller).refreshControl;
    printf("the refresh control has the tint %s\n", Describe(refresh.tintColor).UTF8String);
}

// Performs each segue with an identifier, from the first screen of Controllers.storyboard.
static void PerformSegues(UIViewController *controller) {
    for (NSString *identifier in @[ @"button", @"bar", @"view", @"both", @"other", @"first" ]) {
        [controller performSegueWithIdentifier:identifier sender:nil];
        UIViewController *shown = controller.presentedViewController;
        printf("  now shows a %s\n", NSStringFromClass(shown.class).UTF8String ?: "nothing");
        [controller dismissViewControllerAnimated:NO completion:nil];
    }
}

// The object of the program in Objects.storyboard and Objects.xib.
@interface SampleHelper : NSObject
@property (nonatomic) UIView *panel;
@property (nonatomic, weak) UIViewController *controller;
@property (nonatomic) NSArray<UILabel *> *labels;
@end

@implementation SampleHelper

- (void)go:(id)sender {
    printf("  the helper got the action of a %s, panel %d controller %s\n",
           NSStringFromClass([sender class]).UTF8String, self.panel != nil,
           NSStringFromClass(self.controller.class).UTF8String ?: "none");
    for (UILabel *label in self.labels) printf("  label %s\n", label.text.UTF8String);
}

@end

// The controller in Objects.storyboard, and the owner of Objects.xib and Controllers.xib.
@interface SampleOwner : UIViewController
@property (nonatomic) UITextField *field;
@property (nonatomic) UIView *panel;
@property (nonatomic) UILabel *badge;
@property (nonatomic) SampleHelper *helper;
@property (nonatomic) UITableView *table;
@property (nonatomic) UIBarButtonItem *item;
@property (nonatomic) UIView *other;
@end

@implementation SampleOwner
@end

// Presses every button in a view.
static void PressButtons(UIView *view) {
    if ([view isKindOfClass:UIButton.class]) {
        [(UIButton *)view sendActionsForControlEvents:UIControlEventTouchUpInside];
        return;
    }
    for (UIView *subview in view.subviews) PressButtons(subview);
}

// The cells of a table, also the ones of a table or a collection view that is inside another
// cell.
static void PrintNested(UIView *view, CollectionSource *source, UIView *screen) {
    if ([view isKindOfClass:UITableView.class]) {
        for (NSString *identifier in @[ @"Row", @"Head", @"Inner" ]) {
            UITableViewCell *cell =
                [(UITableView *)view dequeueReusableCellWithIdentifier:identifier];
            if (!cell) continue;
            printf("cell %s\n", identifier.UTF8String);
            FillCollections(cell, source);
            // Below the bar, or a collection view has space at its top and shows no cell.
            cell.center = CGPointMake(200, 200);
            [screen addSubview:cell];
            [screen layoutIfNeeded];
            PrintView(cell, 1);
            PressButtons(cell);
            PrintNested(cell.contentView, source, screen);
            [cell removeFromSuperview];
        }
    } else if ([view isKindOfClass:UICollectionViewCell.class]) {
        PrintView(view, 1);
    }
    for (UIView *subview in view.subviews) PrintNested(subview, source, screen);
}

// What a view has for the preview of its segue.
static void PrintStorage(UIView *view, NSString *key) {
    id storage = [view valueForKey:key];
    if (!storage) return;
    UIView *sender = [storage valueForKey:@"sender"];
    id commit = [storage valueForKey:@"commitTemplate"];
    id preview = [storage valueForKey:@"previewTemplate"];
    printf("%s with tag %ld: %s '%s', then %s '%s'\n", key.UTF8String, (long)sender.tag,
           NSStringFromClass([preview class]).UTF8String,
           [[preview valueForKey:@"identifier"] UTF8String] ?: "",
           NSStringFromClass([commit class]).UTF8String,
           [[commit valueForKey:@"identifier"] UTF8String] ?: "");
}

static void PrintPreviews(UIView *view) {
    PrintStorage(view, @"previewingSegueTemplateStorage");
    if ([view isKindOfClass:UITableViewCell.class]) {
        PrintStorage(view, @"accessoryActionPreviewingSegueTemplateStorage");
    }
    for (UIView *subview in view.subviews) PrintPreviews(subview);
}

// Where a finger presses, as UIKit tells it.
@interface SamplePress : NSObject
@property(nonatomic) UIView *sourceView;
@property(nonatomic) CGRect sourceRect;
@end

@implementation SamplePress
@end

// The object that a nib has for such a view.
@protocol SampleRegistrant <NSObject>
@property(nonatomic, readonly) UIView *sourceView;
- (UIViewController *)previewingContext:(id)press viewControllerForLocation:(CGPoint)place;
@end

// Presses the middle of each view, and prints which controller UIKit shows for that.
static void PressViews(UIView *view, id<SampleRegistrant> registrant) {
    SamplePress *press = [SamplePress new];
    press.sourceView = registrant.sourceView;
    CGRect bounds = view.bounds;
    CGPoint middle = CGPointMake(bounds.origin.x + bounds.size.width / 2,
                                 bounds.origin.y + bounds.size.height / 2);
    CGPoint place = [press.sourceView convertPoint:middle fromView:view];
    if ([view isDescendantOfView:press.sourceView]) {
        UIViewController *shown = [registrant previewingContext:press
                                      viewControllerForLocation:place];
        if (shown) {
            printf("a press on the %s with tag %ld shows %s\n",
                   NSStringFromClass(view.class).UTF8String, (long)view.tag,
                   shown.nibName.UTF8String);
        }
    }
    for (UIView *subview in view.subviews) PressViews(subview, registrant);
}

@interface SampleConstraint : NSLayoutConstraint
@end

@implementation SampleConstraint
@end

// What Details.xib has and the views do not show: the TextKit of a text view, and the view that gets
// a touch where a switch and the text of its cell overlap.
static void PrintDetails(UIView *view) {
    if ([view isKindOfClass:UITextView.class]) {
        printf("  TextKit %d\n", ((UITextView *)view).textLayoutManager ? 2 : 1);
    }
    if ([view isKindOfClass:UITableViewCell.class]) {
        UIView *contents = ((UITableViewCell *)view).contentView;
        for (UIView *part in contents.subviews) {
            CGPoint centre = [view convertPoint:part.center fromView:contents];
            UIView *hit = [view hitTest:centre withEvent:nil];
            printf("  a touch on a %s goes to a %s\n", NSStringFromClass(part.class).UTF8String,
                   NSStringFromClass(hit.class).UTF8String);
        }
        return;
    }
    for (UIView *subview in view.subviews) PrintDetails(subview);
}

// The controller of Holders.storyboard. Its document leaves these constraints in views that are
// not always the ones that get them in the nib.
@interface SampleHolders : UIViewController
@property(nonatomic) NSLayoutConstraint *moved;
@property(nonatomic) NSLayoutConstraint *sibling;
@property(nonatomic) NSLayoutConstraint *far;
@end

@implementation SampleHolders
@end

// Shows which view holds the constraints of the outlets, and the classes of all of them.
static void PrintHolders(SampleHolders *controller, UIView *view) {
    for (NSLayoutConstraint *constraint in view.constraints) {
        for (NSString *name in @[ @"moved", @"sibling", @"far" ]) {
            if ([controller valueForKey:name] != constraint) continue;
            printf("%s is in the view at %s\n", name.UTF8String,
                   NSStringFromCGRect(view.frame).UTF8String);
        }
        if (constraint.class != NSLayoutConstraint.class) {
            printf("a %s has the constant %g\n", NSStringFromClass(constraint.class).UTF8String,
                   constraint.constant);
        }
    }
    for (UIView *subview in view.subviews) PrintHolders(controller, subview);
}

// Shows the objects beside a controller or a view, and uses them.
static void PrintObjects(SampleOwner *owner, UIView *inside) {
    if (owner.field) {
        // The guide of the nib, and the one of the view that follows the keyboard.
        for (NSLayoutConstraint *constraint in inside.constraints) {
            for (UILayoutGuide *guide in @[ constraint.firstItem ?: inside,
                                            constraint.secondItem ?: inside ]) {
                if (![guide isKindOfClass:UILayoutGuide.class]) continue;
                if (![guide.identifier isEqualToString:@"UIViewKeyboardLayoutGuide"]) continue;
                printf("the nib has a %s at %s, the one of the view %d\n",
                       NSStringFromClass(guide.class).UTF8String,
                       NSStringFromCGRect(guide.layoutFrame).UTF8String,
                       guide == inside.keyboardLayoutGuide);
            }
        }
        printf("the keyboard of the view is at %s\n",
               NSStringFromCGRect(inside.keyboardLayoutGuide.layoutFrame).UTF8String);
        printf("follows undocked %d\n", inside.keyboardLayoutGuide.followsUndockedKeyboard);
    }
    for (UIView *view in @[ owner.panel ?: UIView.new, owner.badge ?: UIView.new,
                            owner.other ?: UIView.new ]) {
        [inside addSubview:view];
        [inside layoutIfNeeded];
        printf("beside is a %s with %lu recognizers\n", NSStringFromClass(view.class).UTF8String,
               (unsigned long)view.gestureRecognizers.count);
        PrintView(view, 1);
    }
    if (owner.table) {
        UITableViewCell *cell = [owner.table dequeueReusableCellWithIdentifier:@"Row"];
        [inside addSubview:cell];
        PrintView(cell, 1);
    }
    PressButtons(inside);
    if (owner.item) {
        printf("item %s\n", owner.item.title.UTF8String);
        [UIApplication.sharedApplication sendAction:owner.item.action
                                                 to:owner.item.target
                                               from:owner.item
                                           forEvent:nil];
    }
}

static void PrintOutlet(NSString *key, id value) {
    printf("outlet %s is a %s\n", key.UTF8String,
           value ? NSStringFromClass([value class]).UTF8String : "nil");
}

// The storyboards connect outlets that a plain controller, view or recognizer does not have,
// and send actions.
@implementation UIViewController (Outlets)

// The storyboard lets the program make a controller with these.
- (UIViewController *)make:(NSCoder *)coder {
    printf("made by %s\n", NSStringFromClass(self.class).UTF8String);
    return [[UIViewController alloc] initWithCoder:coder];
}

- (UIViewController *)makeRoot:(NSCoder *)coder {
    printf("root made by %s\n", NSStringFromClass(self.class).UTF8String);
    return [[UIViewController alloc] initWithCoder:coder];
}

- (void)same:(id)sender {
    printf("  a %s got the action\n", NSStringFromClass(self.class).UTF8String);
}

- (void)setValue:(id)value forUndefinedKey:(NSString *)key {
    PrintOutlet(key, value);
}

@end

@implementation UIView (Outlets)

- (void)setValue:(id)value forUndefinedKey:(NSString *)key {
    PrintOutlet(key, value);
}

@end

@implementation UIBarButtonItem (Outlets)

- (void)setValue:(id)value forUndefinedKey:(NSString *)key {
    PrintOutlet(key, value);
}

@end

@implementation UIGestureRecognizer (Outlets)

- (void)setValue:(id)value forUndefinedKey:(NSString *)key {
    PrintOutlet(key, value);
}

@end

// Shows a controller in each pair of size classes, one after the other.
static void PrintSizeClasses(UIWindow *window, UIViewController *controller, const char *name) {
    UIViewController *parent = [UIViewController new];
    window.rootViewController = parent;
    [parent addChildViewController:controller];
    controller.view.frame = parent.view.bounds;
    [parent.view addSubview:controller.view];
    [controller didMoveToParentViewController:parent];
    NSArray<NSString *> *names = @[ @"compact", @"regular" ];
    for (int pair = 0; pair < 5; pair++) {
        // The first one comes back at the end.
        NSInteger width = pair & 1, height = pair >> 1 & 1;
        UITraitCollection *traits = [UITraitCollection traitCollectionWithTraitsFromCollections:@[
            [UITraitCollection traitCollectionWithHorizontalSizeClass:width + 1],
            [UITraitCollection traitCollectionWithVerticalSizeClass:height + 1],
        ]];
        [parent setOverrideTraitCollection:traits forChildViewController:controller];
        [window layoutIfNeeded];
        printf("== %s %s width, %s height\n", name, names[width].UTF8String,
               names[height].UTF8String);
        PrintView(controller.view, 0);
    }
}

// The first screen of Controllers.storyboard is a plain controller, so this is for all of them.
@implementation UIViewController (Segues)

#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wobjc-protocol-method-implementation"
- (void)prepareForSegue:(UIStoryboardSegue *)segue sender:(id)sender {
    UIViewController *shown = segue.destinationViewController;
    printf("segue %s is a %s to %s\n", segue.identifier.UTF8String ?: "none",
           NSStringFromClass(segue.class).UTF8String, shown.title.UTF8String ?: "none");
    if (shown.modalPresentationStyle != UIModalPresentationPopover) return;
    UIPopoverPresentationController *popover = shown.popoverPresentationController;
    printf("  points at a %s and %s, arrows %lu\n",
           NSStringFromClass(popover.sourceView.class).UTF8String ?: "nothing",
           popover.barButtonItem.title.UTF8String ?: "nothing",
           (unsigned long)popover.permittedArrowDirections);
}
#pragma clang diagnostic pop

@end

@interface AppDelegate : UIResponder <UIApplicationDelegate>
@end

@interface SceneDelegate : UIResponder <UIWindowSceneDelegate>
@property (nonatomic) UIWindow *window;
@end

@implementation AppDelegate
@end

@implementation SceneDelegate

- (void)scene:(UIScene *)scene
    willConnectToSession:(UISceneSession *)session
                 options:(UISceneConnectionOptions *)options {
    self.window = [[UIWindow alloc] initWithWindowScene:(UIWindowScene *)scene];
    [self.window makeKeyAndVisible];

    NSArray<NSURL *> *storyboards = [NSBundle.mainBundle URLsForResourcesWithExtension:@"storyboardc"
                                                                         subdirectory:nil];
    storyboards = [storyboards sortedArrayUsingComparator:^(NSURL *a, NSURL *b) {
        return [a.lastPathComponent compare:b.lastPathComponent];
    }];
    CollectionSource *source = [CollectionSource new];
    for (NSURL *url in storyboards) {
        NSString *name = url.lastPathComponent.stringByDeletingPathExtension;
        NSDictionary *info =
            [NSDictionary dictionaryWithContentsOfURL:[url URLByAppendingPathComponent:@"Info.plist"]
                                                error:nil];
        NSDictionary *scenes = info[@"UIViewControllerIdentifiersToNibNames"];
        if (scenes.count == 0) {
            printf("error: %s has no scene with an identifier\n", name.UTF8String);
            exit(1);
        }
        BOOL isVaried = [name isEqualToString:@"VariedCells"];
        source.cells = isVaried ? @[
            @"Constraints", @"Views", @"Settings", @"Frames", @"Nested", @"Left", @"Mode"
        ]
                                : @[ @"Old", @"New" ];
        UIStoryboard *storyboard = [UIStoryboard storyboardWithName:name bundle:nil];
        for (NSString *identifier in [scenes.allKeys sortedArrayUsingSelector:@selector(compare:)]) {
            UIViewController *controller =
                [storyboard instantiateViewControllerWithIdentifier:identifier];
            printf("== %s %s loaded\n", name.UTF8String, identifier.UTF8String);
            // On iOS 18 and 26 its view starts another process, and the app stops when the next
            // scene replaces the view before that process answers.
            if ([controller isKindOfClass:UIImagePickerController.class]) {
                PrintController(controller, 0);
                continue;
            }
            PrintView(controller.view, 0);
            FillCollections(controller.view, source);
            self.window.rootViewController = controller;
            [self.window layoutIfNeeded];
            printf("== %s %s on screen\n", name.UTF8String, identifier.UTF8String);
            PrintView(controller.view, 0);
            if ([name isEqualToString:@"Bars"]) PrintBars(controller);
            if ([name isEqualToString:@"Older"]) PrintEdges(controller);
            if ([controller isKindOfClass:SampleRows.class]) {
                UIListContentConfiguration *content =
                    (UIListContentConfiguration *)((SampleRows *)controller).row.contentConfiguration;
                printf("the outlet has the cell '%s'\n", content.text.UTF8String);
            }
            if ([name isEqualToString:@"Backgrounds"]) PrintBackgrounds(controller.view);
            if ([name isEqualToString:@"NestedCells"]) {
                // The static cells are only there now.
                FillCollections(controller.view, source);
                [controller.view layoutIfNeeded];
                PressButtons(controller.view);
                PrintNested(controller.view, source, controller.view);
            }
            if ([name isEqualToString:@"Holders"]) {
                PrintNested(controller.view, source, controller.view);
            }
            if ([name isEqualToString:@"Previews"]) {
                PrintNested(controller.view, source, controller.view);
                PrintPreviews(controller.view);
                for (id registrant in [controller valueForKey:@"storyboardPreviewingRegistrants"]) {
                    PressViews(controller.view, registrant);
                }
            }
            if ([controller isKindOfClass:SampleHolders.class]) {
                PrintHolders((SampleHolders *)controller, controller.view);
            }
            if ([name isEqualToString:@"Gestures"]) PrintRecognizers(controller.view);
            if ([name isEqualToString:@"Controllers"]) {
                PrintController(controller, 0);
                if ([identifier isEqualToString:@"Popovers"]) PerformSegues(controller);
            }
            if ([controller isKindOfClass:SampleOwner.class]) {
                PrintObjects((SampleOwner *)controller, controller.view);
            }
            if ([name isEqualToString:@"SizeClasses"] || isVaried) {
                self.window.rootViewController = nil;
                PrintSizeClasses(self.window, controller, identifier.UTF8String);
            }
        }
    }
    SampleOwner *owner = [SampleOwner new];
    self.window.rootViewController = owner;
    owner.view.backgroundColor = UIColor.whiteColor;
    UINib *nib = [UINib nibWithNibName:@"Objects" bundle:nil];
    for (NSObject *object in [nib instantiateWithOwner:owner options:nil]) {
        printf("== Objects.xib has a %s\n", NSStringFromClass(object.class).UTF8String);
        if ([object isKindOfClass:UIView.class]) PrintView((UIView *)object, 0);
    }
    PrintObjects(owner, owner.view);
    nib = [UINib nibWithNibName:@"Controllers" bundle:nil];
    for (UIViewController *controller in [nib instantiateWithOwner:owner options:nil]) {
        if (![controller isKindOfClass:UIViewController.class]) continue;
        printf("== Controllers.xib has one with the nib %s\n",
               controller.nibName.UTF8String ?: "none");
        PrintController(controller, 0);
        if (controller.nibName) continue;
        self.window.rootViewController = controller;
        PrintView(controller.view, 0);
        if ([controller isKindOfClass:SampleOwner.class]) {
            SampleOwner *first = (SampleOwner *)controller;
            printf("  badge %s item %s panel %d\n", first.badge.text.UTF8String,
                   first.item.title.UTF8String, first.panel == first.navigationItem.titleView);
        }
    }
    nib = [UINib nibWithNibName:@"Details" bundle:nil];
    for (UIView *view in [nib instantiateWithOwner:owner options:nil]) {
        printf("== Details.xib has a %s\n", NSStringFromClass(view.class).UTF8String);
        PrintView(view, 0);
        PrintDetails(view);
    }
    printf("DONE\n");
    exit(0);
}

@end

int main(int argc, char *argv[]) {
    if (argc > 1 && !freopen(argv[1], "w", stdout)) {
        perror(argv[1]);
        return 1;
    }
    // So that the last lines before a crash are not lost.
    setvbuf(stdout, NULL, _IOLBF, 0);
    @autoreleasepool {
        return UIApplicationMain(argc, argv, nil, NSStringFromClass(AppDelegate.class));
    }
}
