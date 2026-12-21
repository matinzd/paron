// A tiny stand-in for a real Foundation header.

@interface NSObject
+ (instancetype)alloc;
- (instancetype)init;
@end

@interface NSString : NSObject
+ (instancetype)stringWithUTF8String:(const char *)bytes;
- (unsigned long)length;
@end
