// An app with a share extension. It shows the extensions that are in it, the team, and whether it
// can use the group of the keychain that its entitlements name.
#import <Security/Security.h>
#import <UIKit/UIKit.h>

static NSString *keychain(NSString *group) {
    NSDictionary *item = @{
        (id)kSecClass : (id)kSecClassGenericPassword,
        (id)kSecAttrService : @"HelloExtension",
        (id)kSecAttrAccessGroup : group,
    };
    SecItemDelete((CFDictionaryRef)item);
    OSStatus status = SecItemAdd((CFDictionaryRef)item, NULL);
    SecItemDelete((CFDictionaryRef)item);
    return [NSString stringWithFormat:@"Keychain: %d", (int)status];
}

@interface SceneDelegate : UIResponder <UIWindowSceneDelegate>
@property (nonatomic) UIWindow *window;
@end

@implementation SceneDelegate

- (void)scene:(UIScene *)scene
    willConnectToSession:(UISceneSession *)session
                 options:(UISceneConnectionOptions *)options {
    NSArray<NSURL *> *plugIns = [NSFileManager.defaultManager
          contentsOfDirectoryAtURL:NSBundle.mainBundle.builtInPlugInsURL
        includingPropertiesForKeys:nil
                           options:0
                             error:nil];
    NSMutableArray<NSString *> *lines = [NSMutableArray array];
    for (NSURL *plugIn in plugIns) {
        [lines addObject:[NSBundle bundleWithURL:plugIn].bundleIdentifier];
    }
    NSString *team = [NSBundle.mainBundle objectForInfoDictionaryKey:@"Team"];
    [lines addObject:team];
    [lines addObject:keychain([team stringByAppendingString:@"com.example.shared"])];

    UILabel *label = [[UILabel alloc] init];
    label.numberOfLines = 0;
    label.textAlignment = NSTextAlignmentCenter;
    label.text = [lines componentsJoinedByString:@"\n"];
    label.backgroundColor = UIColor.systemBackgroundColor;
    UIViewController *controller = [[UIViewController alloc] init];
    controller.view = label;
    self.window = [[UIWindow alloc] initWithWindowScene:(UIWindowScene *)scene];
    self.window.rootViewController = controller;
    [self.window makeKeyAndVisible];
}

@end

@interface AppDelegate : UIResponder <UIApplicationDelegate>
@end

@implementation AppDelegate
@end

int main(int argc, char *argv[]) {
    @autoreleasepool {
        return UIApplicationMain(argc, argv, nil, NSStringFromClass(AppDelegate.class));
    }
}
