// Loads every scene of the storyboards in the app, and prints where its views are:
// first as they come out of the nib, then on the screen. `scripts/check-storyboards.sh`
// compares the output for the nibs of Paron with the output for the ones of ibtool.
// The output goes to the file in the first argument, or to the console without one.
#import <UIKit/UIKit.h>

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

// Asks a collection view for one of each cell, header and footer of Collections.storyboard.
@interface CollectionSource : NSObject <UICollectionViewDataSource>
@end

@implementation CollectionSource

- (NSInteger)collectionView:(UICollectionView *)view numberOfItemsInSection:(NSInteger)section {
    return 2;
}

- (UICollectionViewCell *)collectionView:(UICollectionView *)view
                  cellForItemAtIndexPath:(NSIndexPath *)path {
    NSString *identifier = path.item == 0 ? @"Old" : @"New";
    return [view dequeueReusableCellWithReuseIdentifier:identifier forIndexPath:path];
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
    // What is inside a bar belongs to the system, not to the nib.
    if ([view isKindOfClass:UINavigationBar.class]) return;
    for (UIView *subview in view.subviews) PrintView(subview, depth + 1);
}

// The storyboards connect outlets that a plain controller does not have.
@implementation UIViewController (Outlets)

- (void)setValue:(id)value forUndefinedKey:(NSString *)key {
    printf("outlet %s is a %s\n", key.UTF8String,
           value ? NSStringFromClass([value class]).UTF8String : "nil");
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
        UIStoryboard *storyboard = [UIStoryboard storyboardWithName:name bundle:nil];
        for (NSString *identifier in [scenes.allKeys sortedArrayUsingSelector:@selector(compare:)]) {
            UIViewController *controller =
                [storyboard instantiateViewControllerWithIdentifier:identifier];
            printf("== %s %s loaded\n", name.UTF8String, identifier.UTF8String);
            PrintView(controller.view, 0);
            FillCollections(controller.view, source);
            self.window.rootViewController = controller;
            [self.window layoutIfNeeded];
            printf("== %s %s on screen\n", name.UTF8String, identifier.UTF8String);
            PrintView(controller.view, 0);
            if ([name isEqualToString:@"SizeClasses"]) {
                self.window.rootViewController = nil;
                PrintSizeClasses(self.window, controller, identifier.UTF8String);
            }
        }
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
