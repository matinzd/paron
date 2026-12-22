// Prints what the build settings change.
#import <Foundation/Foundation.h>

#import "UserOnly.h"
#import <Outer.h>

extern long language_version(void);
extern int has_rtti(void);
extern int number_of_other(void);
// Xcode writes these for `VERSIONING_SYSTEM`.
extern const unsigned char HelloSettingsVersionString[];
extern const double HelloSettingsVersionNumber;

static int asserts(void) {
    @try {
        NSCAssert(NO, @"stops here");
    } @catch (NSException *exception) {
        return 1;
    }
    return 0;
}

int main(void) {
#ifdef __OPTIMIZE_SIZE__
    int is_small = 1;
#else
    int is_small = 0;
#endif
    printf("name %s, sum %d\n", NAME, 2 * SUM);
    printf("headers %d %d %d\n", FROM_DEEP_FOLDER, FROM_USER_FOLDER, FROM_PREFIX_HEADER);
    printf("languages %ld %ld, rtti %d\n", __STDC_VERSION__, language_version(), has_rtti());
    printf("char %d, small %d, asserts %d, other %d\n", (char)-1, is_small, asserts(),
           number_of_other());
    printf("version %g %s", HelloSettingsVersionNumber, (const char *)HelloSettingsVersionString);
    return 0;
}
