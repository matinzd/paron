#import <Foundation/Foundation.h>

NS_ASSUME_NONNULL_BEGIN

/// Objective-C in a framework that also has Swift.
@interface Polite : NSObject
+ (NSString *)goodbye:(NSString *)name;
@end

NS_ASSUME_NONNULL_END
