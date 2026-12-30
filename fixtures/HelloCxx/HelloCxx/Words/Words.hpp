#pragma once

#include <string>
#include <vector>

/// What Swift uses of C++: a class, a container and a function.
class Sentence {
public:
  void add(const std::string &word) { words.push_back(word); }
  std::vector<std::string> words;
};

std::string joined(const Sentence &sentence);
int countLetters(const Sentence &sentence);
