#import "Polite.h"
#import "Words.h"
#import <Greeting/Greeting-Swift.h>

@implementation Polite
+ (NSString *)goodbye:(NSString *)name {
    Greeter *greeter = [[Greeter alloc] initWithName:name];
    return [NSString stringWithFormat:@"%@, %@", GoodbyeWord, greeter.name];
}
@end
