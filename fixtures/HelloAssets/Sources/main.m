// A minimal iOS application, for building a real .app bundle.
//
// It uses UIKit the way any iOS app does: an app delegate, a window, a view
// controller with a label. Nothing here is specific to Paron — it compiles against
// Apple's SDK and links against Apple's frameworks.

#import <SpriteKit/SpriteKit.h>
#import <UIKit/UIKit.h>

@interface AppDelegate : UIResponder <UIApplicationDelegate>
@end

@implementation AppDelegate

- (BOOL)application:(UIApplication *)application
    didFinishLaunchingWithOptions:(NSDictionary *)launchOptions {
    (void)application;
    (void)launchOptions;
    return YES;
}

@end

// The scene lifecycle, which current iOS requires: an app without a scene
// manifest is terminated at launch with a runtime issue rather than a warning.
@interface SceneDelegate : UIResponder <UIWindowSceneDelegate>
@property(nonatomic, strong) UIWindow *window;
@end

@implementation SceneDelegate

- (void)scene:(UIScene *)scene
    willConnectToSession:(UISceneSession *)session
                 options:(UISceneConnectionOptions *)connectionOptions {
    (void)session;
    (void)connectionOptions;
    if (![scene isKindOfClass:[UIWindowScene class]]) {
        return;
    }

    UIViewController *controller = [[UIViewController alloc] init];
    controller.view.backgroundColor = [UIColor whiteColor];

    // The image comes from the asset catalogue, compiled into `Assets.car`.
    UIImage *image = [UIImage imageNamed:@"Sample"];
    NSLog(@"assets: %@ %@", image ? @"loaded" : @"nil",
          NSStringFromCGSize(image.size));
    UIImageView *picture = [[UIImageView alloc] initWithFrame:CGRectMake(40, 140, 295, 295)];
    picture.image = image;
    picture.contentMode = UIViewContentModeScaleAspectFit;
    [controller.view addSubview:picture];

    // So does the symbol, a template that the app SF Symbols could have made. It has the size
    // and the weight of a text, and here also its two layers.
    UIImageSymbolConfiguration *style = [[UIImageSymbolConfiguration
        configurationWithPointSize:60 weight:UIImageSymbolWeightLight]
        configurationByApplyingConfiguration:[UIImageSymbolConfiguration
            configurationWithPaletteColors:@[ UIColor.systemBlueColor, UIColor.systemGreenColor ]]];
    UIImage *symbol = [UIImage imageNamed:@"Drop" inBundle:nil withConfiguration:style];
    NSLog(@"symbol: %@ %@", symbol.isSymbolImage ? @"loaded" : @"nil",
          NSStringFromCGSize(symbol.size));
    UIImageView *drop = [[UIImageView alloc] initWithFrame:CGRectMake(20, 560, 335, 90)];
    drop.image = symbol;
    drop.contentMode = UIViewContentModeCenter;
    [controller.view addSubview:drop];

    // And the data file, with its type.
    NSDataAsset *levels = [[NSDataAsset alloc] initWithName:@"Levels"];
    NSLog(@"data: %@ %@", levels.typeIdentifier,
          levels ? [NSJSONSerialization JSONObjectWithData:levels.data options:0 error:nil] : nil);

    // The images of the sprite atlas share one picture. SpriteKit finds them by the atlas, and
    // UIKit by their names.
    SKTextureAtlas *atlas = [SKTextureAtlas atlasNamed:@"Sprites"];
    NSArray<NSString *> *names = [atlas.textureNames sortedArrayUsingSelector:@selector(compare:)];
    NSLog(@"atlas: %@", [names componentsJoinedByString:@", "]);
    CGFloat left = 100;
    for (NSString *name in names) {
        SKTexture *texture = [atlas textureNamed:name];
        UIImage *sprite = [UIImage imageNamed:name];
        NSLog(@"sprite: %@ %@ %@", name, NSStringFromCGSize(texture.size),
              NSStringFromCGSize(sprite.size));
        for (UIImage *shown in @[ [UIImage imageWithCGImage:texture.CGImage], sprite ]) {
            UIImageView *view = [[UIImageView alloc] initWithFrame:CGRectMake(left, 660, 36, 40)];
            view.image = shown;
            view.contentMode = UIViewContentModeScaleAspectFit;
            view.backgroundColor = UIColor.systemGray5Color;
            [controller.view addSubview:view];
            left += 46;
        }
    }

    // A texture atlas is a folder of images by itself, not a part of the asset catalogue.
    SKTextureAtlas *coins = [SKTextureAtlas atlasNamed:@"Coins"];
    left = 100;
    for (NSString *name in @[ @"coin", @"tile" ]) {
        SKTexture *texture = [coins textureNamed:name];
        NSLog(@"texture: %@ %@", name, NSStringFromCGSize(texture.size));
        UIImageView *view = [[UIImageView alloc] initWithFrame:CGRectMake(left, 710, 36, 40)];
        view.image = [UIImage imageWithCGImage:texture.CGImage];
        view.contentMode = UIViewContentModeScaleAspectFit;
        view.backgroundColor = UIColor.systemGray5Color;
        [controller.view addSubview:view];
        left += 46;
    }

    UILabel *label = [[UILabel alloc] initWithFrame:CGRectMake(20, 500, 335, 40)];
    // A literal, not NSLocalizedString: without a strings table the lookup returns
    // nil and the screen stays blank.
    // Localised from the compiled string catalogue, which is what makes the
    // `de.lproj` copy reachable at all.
    label.text = NSLocalizedString(@"Hello from Linux", nil);
    label.textAlignment = NSTextAlignmentCenter;
    [controller.view addSubview:label];

    self.window = [[UIWindow alloc] initWithWindowScene:(UIWindowScene *)scene];
    self.window.rootViewController = controller;
    [self.window makeKeyAndVisible];
}

@end

int main(int argc, char *argv[]) {
    @autoreleasepool {
        return UIApplicationMain(argc, argv, nil,
                                 NSStringFromClass([AppDelegate class]));
    }
}
