// An app with stickers for Messages. It shows the pack that is in its extension: the names of the
// stickers with their labels, and the pictures, of which one moves.
#import <ImageIO/ImageIO.h>
#import <UIKit/UIKit.h>

@interface SceneDelegate : UIResponder <UIWindowSceneDelegate>
@property (nonatomic) UIWindow *window;
@end

@implementation SceneDelegate

- (void)scene:(UIScene *)scene
    willConnectToSession:(UISceneSession *)session
                 options:(UISceneConnectionOptions *)options {
    NSURL *plugIns = NSBundle.mainBundle.builtInPlugInsURL;
    NSBundle *extension =
        [NSBundle bundleWithURL:[plugIns URLByAppendingPathComponent:@"Stickers.appex"]];
    NSString *path = [extension objectForInfoDictionaryKey:@"IMStickerPackPath"];
    NSBundle *pack = [NSBundle bundleWithURL:[extension.bundleURL URLByAppendingPathComponent:path]];

    UIStackView *stack = [[UIStackView alloc] init];
    stack.axis = UILayoutConstraintAxisVertical;
    stack.alignment = UIStackViewAlignmentCenter;
    stack.spacing = 12;
    stack.translatesAutoresizingMaskIntoConstraints = NO;
    void (^show)(NSString *) = ^(NSString *text) {
        UILabel *label = [[UILabel alloc] init];
        label.text = text;
        [stack addArrangedSubview:label];
    };
    show(pack.bundleIdentifier);
    show([pack objectForInfoDictionaryKey:@"IMStickerPackLayout"]);
    for (NSDictionary *sticker in [pack objectForInfoDictionaryKey:@"IMStickers"]) {
        NSString *name = sticker[@"IMStickerIdentifier"];
        NSURL *file = [pack.bundleURL URLByAppendingPathComponent:name];
        CGImageSourceRef source = CGImageSourceCreateWithURL((CFURLRef)file, NULL);
        size_t count = CGImageSourceGetCount(source);
        NSDictionary *properties =
            CFBridgingRelease(CGImageSourceCopyPropertiesAtIndex(source, count - 1, NULL));
        NSDictionary *png = properties[(id)kCGImagePropertyPNGDictionary];
        show([NSString stringWithFormat:@"%@: %@, frames: %zu, time: %@", name,
                                        sticker[@"IMStickerAccessibilityLabel"] ?: @"no label", count,
                                        png[(id)kCGImagePropertyAPNGUnclampedDelayTime] ?: @"none"]);
        // The last frame.
        CGImageRef image = CGImageSourceCreateImageAtIndex(source, count - 1, NULL);
        UIImageView *view = [[UIImageView alloc] initWithImage:[UIImage imageWithCGImage:image]];
        [view.widthAnchor constraintEqualToConstant:90].active = YES;
        [view.heightAnchor constraintEqualToConstant:90].active = YES;
        [stack addArrangedSubview:view];
        CGImageRelease(image);
        CFRelease(source);
    }

    UIViewController *controller = [[UIViewController alloc] init];
    controller.view.backgroundColor = UIColor.systemBackgroundColor;
    [controller.view addSubview:stack];
    [stack.centerXAnchor constraintEqualToAnchor:controller.view.centerXAnchor].active = YES;
    [stack.centerYAnchor constraintEqualToAnchor:controller.view.centerYAnchor].active = YES;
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
