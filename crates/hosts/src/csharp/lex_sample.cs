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
        Console.WriteLine($"Total {length:N2} greetings and {Name} done");
        Console.WriteLine(@"A ""verbatim"" string\path here");
        Console.WriteLine("""
            A raw string
            with quotes inside.
            """);
    }

    public enum Color { Red, Green = 2, Blue }

    public interface IListener { }

    public struct Point { public double X; }
}

// Names declared after their type, which no keyword names.
public record Person(string Name, int Age);

public class Inventory<T> : Base where T : IComparable<T>
{
    private readonly Dictionary<string, List<int>> counts = new();
    public static int Visits = 0, Misses = 0;
    public string Owner { get; set; }
    public int? Limit { get; init; }
    public int Count => counts.Count;

    public Inventory(string owner, int capacity)
    {
        Owner = owner;
    }

    public async Task<string> DescribeAsync(CultureInfo culture, string[] details)
    {
        foreach (var detail in details)
        {
            Visits += 1;
        }
        using (var reader = Open(culture))
        {
            return await reader.ReadLineAsync();
        }
    }

    public IEnumerable<K> Collect<K>(Func<T, K> mapper) => items.Select(item => mapper(item));
}
