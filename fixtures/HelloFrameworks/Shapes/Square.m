#import "Square+Private.h"

@implementation Square
- (instancetype)initWithSide:(double)side {
    if ((self = [super init])) {
        self.side = side;
    }
    return self;
}

- (double)area {
    return self.side * self.side;
}
@end
