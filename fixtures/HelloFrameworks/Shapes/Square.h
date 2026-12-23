#import <Foundation/Foundation.h>

@interface Square : NSObject
@property (nonatomic, readonly) double side;
@property (nonatomic, readonly) double area;
- (nonnull instancetype)initWithSide:(double)side;
@end
