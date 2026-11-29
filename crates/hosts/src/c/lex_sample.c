/** Greets whoever asks. */
#include <stdio.h>
#include "greet.h"
#define GREET_MAX 4

/// A greeter.
struct greeter {
    int counts;
    long total;
};

enum color { COLOR_RED, COLOR_GREEN = 2, COLOR_BLUE };

/*!
 * Builds the greeting.
 * @param person who to greet
 * @return how many were greeted
 */
int greet(int length) {
    // Print it.
    /* A plain block. */
    char letter = 'x';
    unsigned long index = 0;
    printf("%s: %d\n", "Hello\nworld", length);
    puts("recieve");
    puts(L"wide text");
    __asm__("nop");
    return index;
}

/* Names declared after their type, which no keyword names. */
#include <string.h> /* memset and the like */
#define CLAMP(value, low, high) ((value) < (low) ? (low) : (value))
// NOLINT(readability-magic-numbers)
typedef unsigned long counter_t;
typedef struct {
    int width, height;
    char *caption;
    unsigned flags : 3;
} canvas_t;
typedef int (*visitor_fn)(const char *path, void *context);
static const char *const greetings[] = {"Hello", "Goodbye"};
size_t measure(const struct canvas *surface, size_t limit);
void register_handler(void (*handler)(int signal), int priority) {
    counter_t visits = 0, misses = 0;
    for (int attempt = 0; attempt < 3; attempt++) {
        visits += attempt;
    }
    memset(&visits, 0, sizeof visits);
}
Array(char) buffer;
