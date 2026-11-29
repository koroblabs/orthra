/** Greets whoever asks. */
#include <string>
#include "greet.hpp"
#define GREET_MAX 4

using namespace std;

namespace greet::detail {

/// A greeter.
class Greeter {
public:
    int counts;
};

struct Point { double x; };

enum class Color : int { Red, Green = 2, Blue };

template <typename Value, class Other>
class Box {};

} // namespace greet::detail

/*!
 * Builds the greeting.
 * @param person who to greet
 */
int greet(int length) {
    // Print it.
    /* A plain block. */
    char letter = 'x';
    unsigned long index = 0;
    puts("Hello\nworld");
    puts("recieve");
    puts(R"(raw "text" with \n)");
    return index;
}
