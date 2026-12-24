// The share sheet of another app shows this extension for a text.
#import <UIKit/UIKit.h>

@interface Share : UIViewController
@end

@implementation Share

- (void)viewDidLoad {
    [super viewDidLoad];
    self.view.backgroundColor = UIColor.systemBackgroundColor;
    UILabel *label = [[UILabel alloc] initWithFrame:self.view.bounds];
    label.autoresizingMask = UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight;
    label.textAlignment = NSTextAlignmentCenter;
    label.text = @"Hello from the extension";
    [self.view addSubview:label];
}

@end
