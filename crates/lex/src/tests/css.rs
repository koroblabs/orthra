//! A stylesheet's declarations, its properties' names and its `content:` text, and nothing of its
//! selectors' uses or its values.

use expect_test::expect;

use super::check;

#[test]
fn a_stylesheet_declares_its_classes_ids_and_variables() {
    check(
        r##"
[[comment]]
open = "/*"
close = "*/"
[[comment]]
open = "//"
[css]
variables = ["$"]
placeholders = true
mixins = ["mixin"]
interpolations = ["#{"]
"##,
        r#"/* The card. */
.card:hover > #main-nav::before, a[type="checkbox"], :not(.active) {
  widht: 1px; // the width
  --brand-color: #336;
  content: "Hello\a world";
  background: url("icon.svg");
  .\32 xl\:order-2 { order: 2; }
}
$gap: 4px;
%message { color: red; }
@mixin button($size, $color: red) { padding: $size; }
@keyframes fade { from { opacity: 0; } }
.icon-#{$name}-big { display: none; }
"#,
        expect![[r#"
            Comment "/* The card. */"
            Declaration "card"
            Declaration "main-nav"
            Declaration "active"
            Value "widht"
            Comment "// the width"
            Declaration "--brand-color"
            Value "content"
            String "Hello"
            String "world"
            Value "background"
            Declaration "xl"
            Declaration "order-2"
            Value "order"
            Declaration "$gap"
            Declaration "message"
            Value "color"
            Declaration "button"
            Declaration "$size"
            Declaration "$color"
            Value "padding"
            Declaration "fade"
            Value "opacity"
            Declaration "icon-"
            Declaration "-big"
            Value "display""#]],
    );
}
