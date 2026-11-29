/** Greets whoever asks. */
#import <Foundation/Foundation.h>
#import "Greeter.h"
#define GREET_MAX 4

/// A greeter.
@interface Greeter : NSObject
@end

@protocol Listener <NSObject>
@end

struct greeter {
    int counts;
    long total;
};

enum color { ColorRed, ColorGreen = 2, ColorBlue };

/*!
 * Builds the greeting.
 */
int greet(int length) {
    // Print it.
    /* A plain block. */
    char letter = 'x';
    unsigned long index = 0;
    NSLog(@"Hello\nworld %d", length);
    NSLog(@"recieve this");
    puts("plain");
    return index;
}
