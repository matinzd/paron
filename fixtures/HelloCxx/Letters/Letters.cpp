#include "Letters.hpp"

int letters(Part part) {
  int count = 0;
  for (long index = 0; index < part.length; index++) {
    count += (part.start[index] | 32) >= 'a' && (part.start[index] | 32) <= 'z';
  }
  return count;
}

Part title() { return Part("Letters 1.0", 11); }

template <Number T> T twice(T number) { return number + number; }
template int twice(int number);
