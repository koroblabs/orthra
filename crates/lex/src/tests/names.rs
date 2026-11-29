//! Which name a declaration declares where a language writes it in its own way: the last part of
//! a qualified name, the names after a type's union, a class's type parameters, generic parameters
//! in `<...>`, and what an annotation or a capital letter says.

use expect_test::expect;

use super::check;

#[test]
fn a_qualified_name_declares_its_last_part() {
    check(
        r##"
reserved = ["function", "end", "self"]
[declare]
after = ["function", "def", "class"]
qualified = [".", ":", "::"]
"##,
        "function M.greet() end\nfunction obj:run() end\ndef self.build end\nclass Rack::Builder end\nfunction plain() end\n",
        expect![[r#"
            Declaration "greet"
            Declaration "run"
            Declaration "build"
            Declaration "Builder"
            Declaration "plain""#]],
    );
}

const JAVA: &str = r##"
reserved = ["class", "enum", "return", "new", "throws", "extends", "catch", "try"]
[declare]
after = ["class", "enum"]
skip = ["public", "static"]
[declare.typed]
paths = ["."]
annotation = "@"
after = ["catch"]
keywords = ["void", "int"]
classes = ["class"]
unions = ["|"]
bodies_end = true
[[declare.scope]]
after = "enum"
open = "{"
mark = "first"
[[skip]]
word = "*"
after = "@"
args = "("
"##;

#[test]
fn a_union_s_types_name_one_and_a_class_s_body_ends_its_declaration() {
    check(
        JAVA,
        r#"class Shape {
  void area(int b) throws IOException, ParseException {
    try { } catch (IOException | ParseException error) { }
  }
  class Local {}
  total = compute();
  <E extends Element> E first() { return null; }
}
enum Gender {
  @SerializedName("boy") MALE,
  @SerializedName("girl") FEMALE
}
"#,
        expect![[r#"
            Declaration "Shape"
            Declaration "area"
            Declaration "b"
            Declaration "error"
            Declaration "Local"
            Declaration "first"
            Declaration "Gender"
            Skip "(\"boy\")"
            Declaration "MALE"
            Skip "(\"girl\")"
            Declaration "FEMALE""#]],
    );
}

#[test]
fn a_class_declares_each_of_its_type_parameters() {
    check(
        r##"
reserved = ["class", "interface", "in", "out"]
[declare]
after = ["class", "interface"]
[declare.typed]
classes = ["class", "interface"]
type_parameters = true
"##,
        "class Pair<K, V> {}\ninterface ISource<in T, out U> {}\n",
        expect![[r#"
            Declaration "Pair"
            Declaration "K"
            Declaration "V"
            Declaration "ISource"
            Declaration "T"
            Declaration "U""#]],
    );
}

#[test]
fn a_scope_opened_by_a_written_against_less_than_holds_generic_parameters() {
    check(
        r##"
[declare]
after = ["struct", "func"]
[[declare.scope]]
after = "struct"
open = "<"
mark = "first"
cancel = ["(", ":", "{"]
[[declare.scope]]
after = "func"
open = "<"
mark = "first"
cancel = ["(", ":", "{"]
"##,
        "struct Box<T: Equatable, U>: P {}\nfunc plain(x: Int) -> Array<Int> {}\nstruct C: P<X> {}\n",
        expect![[r#"
            Declaration "Box"
            Declaration "T"
            Declaration "U"
            Declaration "plain"
            Declaration "C""#]],
    );
}

#[test]
fn a_capitalized_type_begins_a_declaration_and_a_call_does_not() {
    check(
        r##"
[[string]]
open = '"'
[declare]
[declare.statements]
ends = "values"
[declare.typed]
capitalized = true
keywords = ["int"]
"##,
        "String message = \"x\"\nprintln message\nint count = 0\n",
        expect![[r#"
            Declaration "message"
            String "x"
            Declaration "count""#]],
    );
}

#[test]
fn a_directive_s_string_is_a_value() {
    check(
        r##"
[[string]]
open = '"'
escape = '\'
[declare]
after = ["define"]
skip = ["const"]
[declare.typed]
directive = "#"
pointers = ["*"]
keywords = ["char"]
"##,
        "#define AUTHORS \"R. Ierusalimschy\"\nconst char *s = \"recieve\";\n",
        expect![[r#"
            Declaration "AUTHORS"
            Value "R. Ierusalimschy"
            Declaration "s"
            String "recieve""#]],
    );
}
