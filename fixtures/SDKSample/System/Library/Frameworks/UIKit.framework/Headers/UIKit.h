// A tiny stand-in for a real UIKit header, used by the SDK inventory tests.

@class UIColor, UIWindow;

@interface UIResponder : NSObject
- (void)touchesBegan:(NSSet *)touches withEvent:(UIEvent *)event;
@end

@interface UIView : UIResponder
@property(nullable, nonatomic, copy) UIColor *backgroundColor;
- (void)addSubview:(UIView *)view;
- (void)insertSubview:(UIView *)view atIndex:(NSUInteger)index;
- (void)removeFromSuperview;
+ (void)beginAnimations:(NSString *)name;
@end

@interface UILabel : UIView
@property(nullable, nonatomic, copy) NSString *text;
@end
