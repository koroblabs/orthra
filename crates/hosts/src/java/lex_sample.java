package com.example.greet;

import java.util.List;

/** Greets whoever asks. */
public class Greeter {
    // Print it.
    /* A plain block. */
    private int counts;
    long total = 0;

    /**
     * Builds the greeting.
     * @param person who to greet
     */
    public void greet(int length) {
        char letter = 'x';
        System.out.println("Hello\nworld");
        System.out.println("recieve this");
        var block = """
            A text block
            with quotes inside.
            """;
    }

    enum Color { RED, GREEN, BLUE }

    interface Listener {}

    record Point(int x, int y) {}
}
