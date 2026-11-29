//! Container docs.
const std = @import("std");
const Allocator = std.mem.Allocator;

/// A greeter.
pub const Greeter = struct {
    name: []const u8,
    count: u32 = 0,

    pub const max_count = 4;

    /// Says hello.
    pub fn greet(self: *Greeter, other: []const u8) !void {
        // A comment.
        //// not a doc
        const message = "Hello\nworld {s}";
        var index: usize = 0;
        const letter = 'x';
        const multi =
            \\multi line
            \\text here
        ;
        std.debug.print("recieve {s}\n", .{other});
        _ = message; _ = multi; _ = index; _ = letter;
    }
};

const Color = enum { red, green };
const Tag = union(enum) { a: i32, b };

test "greets teh world" {
    const x = 1;
    _ = x;
}

fn generic(comptime T: type, value: T) T { return value; }
