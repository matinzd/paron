// What a compiler has to do in the same way as the one of a library that is already compiled:
// where a function gets its arguments, and which name it has. The open clang changed each of these
// in some version, and Apple's kept it.

// A copy constructor without `const`.
struct Changed {
  void *first, *second;
  Changed(Changed &) = default;
  Changed(const Changed &) = default;
};
Changed changed();
void take(Changed);

// Only its move constructor has code.
struct Moved {
  int number;
  Moved(Moved &&);
  Moved(const Moved &) = default;
};
Moved moved();
void take(Moved);

void pass() {
  take(changed());
  take(moved());
}

// The names of templates.
template <class T> concept Large = sizeof(T) > 1;
template <Large T> void large(T) {}
template void large(int);
template <class T> requires Large<T> void required(T) {}
template void required(int);
void constrained(Large auto) {}
template void constrained(int);

struct Outer {
  struct Middle {
    struct Inner { struct Last {}; };
    struct Other {};
  };
};
template <class T>
void nested(typename T::Middle::Inner, typename T::Middle::Other, typename T::Middle::Inner::Last) {}
template void nested<Outer>(Outer::Middle::Inner, Outer::Middle::Other, Outer::Middle::Inner::Last);

extern int numbers[3];
template <const int *> void at() {}
template void at<numbers>();
template <class T, T> void value() {}
template void value<long, 3>();
template <class T> void aligned(char (*)[__alignof__(T)]) {}
template void aligned<int>(char (*)[4]);
template <class T> auto deduced(T, T) {}
template auto deduced(int, int);
