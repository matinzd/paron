#include "Words.hpp"

#include "Letters.hpp"

// What C++ uses of Swift.
#include "HelloCxx-Swift.h"

std::string joined(const Sentence &sentence) {
  std::string text;
  for (const auto &word : sentence.words) {
    text += text.empty() ? word : " " + word;
  }
  return static_cast<std::string>(HelloCxx::shout(text));
}

int countLetters(const Sentence &sentence) {
  int count = 0;
  for (const auto &word : sentence.words) {
    count += letters(Part(word.data(), word.size()));
  }
  return count;
}
