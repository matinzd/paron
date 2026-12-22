// Prints one number of each source file, so that a file that is left out shows.
#include <iostream>
#include <vector>

#import "Engine.h"

int main() {
    @autoreleasepool {
        std::vector<int> numbers = {engine_c(), engine_cpp(), answer(), flagged(), shared()};
        for (int number : numbers) {
            std::cout << number << " ";
        }
        std::cout << std::endl;
    }
    return 0;
}
