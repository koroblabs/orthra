//! reStructuredText's: a paragraph, a title and a list are text, a literal block, a doctest, a
//! table, a target and a substitution are not, and a directive's content and argument only when
//! the rules say so.

use expect_test::expect;

use super::check;

const RST: &str = r##"
[rst]
prose = ["note"]
titled = ["note"]
options = ["caption"]
"##;

/// A title without its adornment, a paragraph and the sentence before its `::`, a comment over
/// its lines, an admonition's title and content, and a field's value; not a literal block, a
/// doctest, a table, a target, a substitution, nor a code block's content or options.
#[test]
fn text_and_what_is_not() {
    check(
        RST,
        r##"=====
Title
=====

A paragraph with ``code``.

.. A comment over
   two lines.

.. _target: https://example.com
.. |name| replace:: Something

.. note:: The title
   :class: tip

   The note's text.

.. code-block:: python
   :caption: Shown

   def recieve(): pass

Here is code::

    def recieve(): pass

>>> run()

+----+----+
| a  | b  |
+----+----+

* .. note:: In an item
:param name: Who to greet.
"##,
        expect![[r#"
            Prose "Title"
            Prose "A paragraph with ``code``."
            Comment "A comment over\n   two lines."
            Prose "The title"
            Prose "The note's text."
            Prose "Shown"
            Prose "Here is code::"
            Prose "In an item"
            Prose "Who to greet.""#]],
    );
}
