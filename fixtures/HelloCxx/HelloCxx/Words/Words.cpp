#include "Words.hpp"

// What C++ uses of Swift.
#include "HelloCxx-Swift.h"

std::string joined(const Sentence &sentence) {
  std::string text;
  for (const auto &word : sentence.words) {
    text += text.empty() ? word : " " + word;
  }
  return static_cast<std::string>(HelloCxx::shout(text));
}
