//! Names declared after their type: variables, functions and their parameters, fields, function
//! pointers, and what a directive's line declares.

use expect_test::expect;

use super::check;

const C: &str = r##"
reserved = ["return", "if", "for", "sizeof"]
[[comment]]
open = "//"
[[string]]
open = '"'
escape = '\'
[declare]
after = ["struct", "define"]
skip = ["static", "const", "typedef"]
[declare.typed]
pointers = ["*", "**", "&"]
directive = "#"
after = ["for"]
keywords = ["void", "int", "char", "unsigned", "long"]
"##;

#[test]
fn a_name_after_its_type_is_declared_and_a_use_is_not() {
    check(
        C,
        r#"#define CLAMP(value, low) ((value) < (low) ? (low) : (value))
static unsigned long total = 0, *cursor;
typedef struct { int width; char *caption; } canvas_t;
int measure(const struct canvas *surface, void (*visit)(int depth)) {
    for (int attempt = 0; attempt < 3; attempt++) { total += attempt; }
    swap(*cursor, *other);
    return sizeof total;
}
Array(char) buffer;
ASSERT(one)
ASSERT(two)
"#,
        expect![[r#"
            Declaration "CLAMP"
            Declaration "value"
            Declaration "low"
            Declaration "total"
            Declaration "cursor"
            Declaration "width"
            Declaration "caption"
            Declaration "canvas_t"
            Declaration "measure"
            Declaration "canvas"
            Declaration "surface"
            Declaration "visit"
            Declaration "depth"
            Declaration "attempt"
            Declaration "buffer""#]],
    );
}
