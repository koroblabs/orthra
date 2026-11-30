//! XML's: a word that is all its element holds is a value, an attribute's value is text with its
//! quotes, matched by its name as written and past a namespace's prefix, an entity's name holds
//! `-`, and a CDATA section is read past to its own close.

use expect_test::expect;

use super::check;

const XML: &str = r##"
[markup]
entity = "&"
values = true
quoted = true
cased = true
namespaces = true
attributes = ["text", "Header"]
"##;

/// A word alone in its element is a value, with the spaces around it; words with a space between
/// them, and a word beside other markup, are prose.
#[test]
fn a_word_alone_in_its_element_is_a_value() {
    check(
        XML,
        r##"<version>3.11.0</version>
<key>
  CFBundleName
</key>
<name>Apache Maven</name>
<mixed>Use <b>this</b> one</mixed>
<pair>left<!-- c -->right</pair>
"##,
        expect![[r#"
            Value "3.11.0"
            Prose "\n"
            Value "\n  CFBundleName\n"
            Prose "\n"
            Prose "Apache Maven"
            Prose "\n"
            Prose "Use "
            Value "this"
            Prose " one"
            Prose "\n"
            Prose "left"
            Comment "<!-- c -->"
            Prose "right"
            Prose "\n""#]],
    );
}

/// An attribute's value is read with its quotes, by its name as written and past a namespace's
/// prefix; an entity's name holds `-`; a CDATA section holds no text, a `>` in it as well.
#[test]
fn attributes_entities_and_cdata() {
    check(
        XML,
        r##"<a android:text="Hello" header="dbe" Header="Shown" xlink:Text="no">&jclark-xmltest;</a>
<s><![CDATA[ if (a > b) recieve(); ]]></s>
"##,
        expect![[r#"
            String "\"Hello\""
            String "\"Shown\""
            Prose "\n"
            Prose "\n""#]],
    );
}
