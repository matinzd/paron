#pragma once

/// A part of a text. A clang with the newest rules gives it to a function in another way than Apple's,
/// because its copy constructor has no `const`.
struct Part {
  const char *start;
  long length;
  Part(const char *start, long length) : start(start), length(length) {}
  Part(Part &) = default;
  Part(const Part &) = default;
};

int letters(Part part);
Part title();

/// The two clangs give this function another name in the library.
template <class T>
concept Number = requires(T number) { number + number; };
template <Number T> T twice(T number);
extern template int twice(int number);
