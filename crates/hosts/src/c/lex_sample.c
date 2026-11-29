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
