extern "C" long language_version() { return __cplusplus; }

extern "C" int has_rtti() {
#ifdef __cpp_rtti
    return 1;
#else
    return 0;
#endif
}
