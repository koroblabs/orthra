package com.example

import groovy.transform.Field

/**
 * Greets whoever asks.
 * @param name who to greet
 * @return the greeting
 * @see Items
 */
class Greeter extends Base {
    def count = 1
    // Says hello.
    def shout() {
        def message = "Hello\n${name} and ${count + 1} there"
        def raw = '''raw text'''
        def typed = 'two words'
        println message
        for (x in xs) { x }
        /* a block comment */
        return 'plain words'
    }
}
interface Tr { }
enum Color { RED, GREEN }
