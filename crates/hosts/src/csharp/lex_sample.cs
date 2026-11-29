using System;
using System.Collections.Generic;

namespace Example.Greet;

/// <summary>Greets whoever asks.</summary>
public class Greeter
{
    // Print it.
    /* A plain block. */
    private int counts;
    private long total = 0;

    /** Builds the greeting. */
    public void Greet(int length)
    {
        char letter = 'x';
        Console.WriteLine("Hello\nworld");
        Console.WriteLine("recieve this");
        Console.WriteLine($"Counted greetings today");
        Console.WriteLine("""
            A raw string
            with quotes inside.
            """);
    }

    public enum Color { Red, Green = 2, Blue }

    public interface IListener { }

    public struct Point { public double X; }
}
