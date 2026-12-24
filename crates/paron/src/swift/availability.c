/* What `@available` and `#available` call to compare versions.
 *
 * On a Mac the function is in a library of Apple's compiler. No toolchain for Linux has that
 * library, so paron compiles this file for each app that it links there. The system has the
 * answer since iOS 13, and the SDK of Xcode 27 starts at iOS 15. */

struct version {
    unsigned int platform;
    unsigned int version;
};

extern _Bool _availability_version_check(unsigned int count, const struct version *versions);

__attribute__((visibility("hidden"))) int
__isPlatformVersionAtLeast(unsigned int platform, unsigned int major, unsigned int minor,
                           unsigned int patch) {
    struct version wanted = {platform, major << 16 | (minor & 0xff) << 8 | (patch & 0xff)};
    return _availability_version_check(1, &wanted);
}
