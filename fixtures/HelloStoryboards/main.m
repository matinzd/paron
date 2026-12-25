// Loads every scene of the storyboards in the app, and prints where its views are:
// first as they come out of the nib, then on the screen. `scripts/check-storyboards.sh`
// compares the output for the nibs of Paron with the output for the ones of ibtool.
// The output goes to the file in the first argument, or to the console without one.
#import <UIKit/UIKit.h>

static void PrintView(UIView *view, int depth) {
    printf("%*s%s %s mask %lu\n", depth * 2, "", NSStringFromClass(view.class).UTF8String,
           NSStringFromCGRect(view.frame).UTF8String, (unsigned long)view.autoresizingMask);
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
            self.window.rootViewController = controller;
            [self.window layoutIfNeeded];
            printf("== %s %s on screen\n", name.UTF8String, identifier.UTF8String);
            PrintView(controller.view, 0);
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
