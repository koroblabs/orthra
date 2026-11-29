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

// Names declared after their type, which no keyword names.
record Point(int horizontal, int vertical) {}

class Inventory<T extends Comparable<T>> extends Base {
    private final Map<String, List<Integer>> counts = new HashMap<>();
    protected static int visits = 0, misses = 0;
    public Map.Entry<String, Integer> latest;

    public Inventory(String owner, int capacity) {
        super(owner);
    }

    @Override
    public String describe(Locale locale, String... details) {
        for (String detail : details) {
            visits += 1;
        }
        try (BufferedReader reader = open(locale)) {
            return reader.readLine();
        } catch (IOException failure) {
            return null;
        }
    }

    public <K> List<K> collect(Function<T, K> mapper) {
        return items.stream().map(item -> mapper.apply(item)).toList();
    }
}
