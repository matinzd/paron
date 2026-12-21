// A unit-test bundle: XCTest cases linked against the platform's XCTest.

#import <XCTest/XCTest.h>

@interface GreetingTests : XCTestCase
@end

@implementation GreetingTests

- (void)testAddition {
    XCTAssertEqual(2 + 2, 4);
}

- (void)testStringEquality {
    XCTAssertEqualObjects(@"hello", [@"hel" stringByAppendingString:@"lo"]);
}

- (void)testFailureIsReported {
    // Deliberately failing, so the runner's output proves failures are reported.
    XCTAssertEqual(1, 2, @"this one is meant to fail");
}

@end
