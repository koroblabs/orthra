//! Ruby's: heredocs whose opening line goes on as code, percent literals that nest, globals and
//! characters of one character, regular expressions over lines, names that end in `?` or `!`,
//! and the parameters of blocks and lambdas.

use expect_test::expect;

use super::check;

pub(super) const RUBY: &str = r##"
endings = "?!"
variable = "$"
specials = "\"'/0"
regex = { lines = true, after = ["when", "if"] }
reserved = ["def", "do", "end", "class", "if", "when", "case", "then", "self", "module"]
[[comment]]
open = "=begin"
close = "=end"
[[comment]]
open = "#"
[[string]]
open = '"'
escape = '\'
interpolate = ["#{"]
[[string]]
open = "'"
escape = '\'
escapes = "\\'"
cut = false
[[string]]
open = "%("
close = ")"
escape = '\'
interpolate = ["#{"]
nest = true
[[string]]
open = "%r{"
close = "}"
escape = '\'
interpolate = ["#{"]
nest = true
skip = true
[[char]]
quote = "?"
escape = '\'
prefix = true
[[heredoc]]
open = "<<~"
tight = true
skip = true
[[heredoc]]
open = "<<"
tight = true
capitalized = true
skip = true
[[skip]]
word = "require"
until = "\n"
line = true
[declare]
after = ["def", "class", "module"]
qualified = [".", "::"]
skip = [":", "*", "**", "&", "::"]
closure = "|"
[declare.statements]
ends = "lines"
assign = ["=", "||="]
blocks = ["{", "("]
heads = ["if"]
[[declare.scope]]
after = "def"
open = "("
mark = "params"
[[declare.scope]]
after = "->"
open = "("
mark = "params"
next = true
[[declare.list]]
after = "attr_reader"
mark = "first"
"##;

/// The rest of the line a heredoc opens on is code, and may open another, whose body follows the
/// first one's terminator: the `)` closes the call, and the line after both bodies is a
/// statement.
#[test]
fn a_heredoc_s_line_goes_on_as_code() {
    check(
        RUBY,
        r##"expect_offense(<<~RUBY, <<~TEXT)
  qzxv = "body"
RUBY
  more body
TEXT
total = 1 # after
"##,
        expect![[r##"
            Declaration "total"
            Comment "# after""##]],
    );
}

/// A heredoc's name is written right after its `<<`, and a bare `<<`'s is capitalized: `class <<
/// self` and `items <<item` open none.
#[test]
fn a_spaced_or_lowercase_name_opens_no_heredoc() {
    check(
        RUBY,
        r##"class << self
  def run; end
end
items <<item
count = 1
"##,
        expect![[r##"
            Declaration "run"
            Declaration "count""##]],
    );
}

/// A percent literal's brackets nest in it, and one that is skipped stays skipped after its
/// interpolation.
#[test]
fn a_percent_literal_s_brackets_nest() {
    check(
        RUBY,
        r##"text = %(a (nested) text)
pattern = %r{\d{3}#{name}more}
after = 1
"##,
        expect![[r#"
            Declaration "text"
            String "a (nested) text"
            Declaration "pattern"
            Skip "%r{\\d{3}#{"
            Declaration "after""#]],
    );
}

/// `$"` and `?"` hold no quote, `empty?` is one name and `!` before a `/` is a mark, and a
/// regular expression goes on over lines from where a line begins.
#[test]
fn globals_characters_and_regular_expressions_open_no_string() {
    check(
        RUBY,
        r##"loaded = $"
quote = ?"
empty = list.empty?
!/[a"]/.match?(x)
TAIL = /
  \d+ "
/x
done = 1
"##,
        expect![[r##"
            Declaration "loaded"
            Declaration "quote"
            Declaration "empty"
            Declaration "TAIL"
            Declaration "done""##]],
    );
}

/// A list goes on after a line's `,`; a lambda's and a block's parameters, `*args` and `&block`
/// among them, are declared; a keyword written as a key begins nothing; and a parameter's default
/// is no name.
#[test]
fn block_and_lambda_parameters_are_declared() {
    check(
        RUBY,
        r##"attr_reader :first,
            :second
add = ->(left, right) { left + right }
each { |*args, &block| args }
spec = { def: :inline, class: name.source }
def route(base = settings, other = nil)
end
"##,
        expect![[r##"
            Declaration "first"
            Declaration "second"
            Declaration "add"
            Declaration "left"
            Declaration "right"
            Declaration "args"
            Declaration "block"
            Declaration "spec"
            Declaration "route"
            Declaration "base"
            Declaration "other""##]],
    );
}

/// A one-line skip reads a string past whole: the `#` of its interpolation opens no comment.
#[test]
fn a_skipped_path_s_interpolation_opens_no_comment() {
    check(
        RUBY,
        r##"require "kramdown/#{type}"
=begin
Block of text.
=end
loaded = 1
"##,
        expect![[r##"
            Skip " \"kramdown/#{type}\""
            Comment "=begin\nBlock of text.\n=end"
            Declaration "loaded""##]],
    );
}
