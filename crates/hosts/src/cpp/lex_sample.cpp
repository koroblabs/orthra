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

// Names declared after their type, which no keyword names.
namespace geometry {
template <typename Scalar, class Allocator>
class Canvas : public Surface {
public:
    Canvas(int width, int height);
    std::vector<Scalar> points;
    const std::string &caption() const;
    bool operator==(const Canvas &other) const;
private:
    unsigned long visits = 0, misses = 0;
};
}  // namespace geometry
int geometry::Canvas::measure(std::size_t limit, void (*visitor)(int depth)) {
    for (auto &point : points) {
        visits += 1;
    }
    auto handler = [&](int signal) { return signal; };
    return 0;
}
