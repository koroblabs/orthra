//! A string by where it is: a block's label after its keyword, a script assigned to its key, a
//! close and what follows it an escape, and a dotted name's parts each a name.

use expect_test::expect;

use super::check;

const HCL: &str = r##"
[[string]]
open = '"'
close = '"'
follows = ["variable", 'resource "*"']
declares = true
cut = false
[[string]]
open = '"'
escape = '\'
"##;

/// A variable's label and a resource's second are declared; a resource's type, and a string
/// elsewhere, are text.
#[test]
fn a_blocks_label_is_declared() {
    check(
        HCL,
        r##"variable "region" {
resource "aws_vpc" "main" {
  description = "The main one"
"##,
        expect![[r#"
            Declaration "region"
            String "aws_vpc"
            Declaration "main"
            String "The main one""#]],
    );
}

pub(super) const NIX: &str = r##"
identifier = "-'"
[[string]]
open = "''"
interpolate = ["${"]
unless = ["$", "'"]
value = true
keys = ["*Phase", "pre*", "script"]
[[string]]
open = "''"
interpolate = ["${"]
unless = ["$", "'"]
[declare.statements]
assign = ["="]
blocks = ["{"]
paths = true
"##;

/// Each part of an attribute's path is declared, a name with a `-` whole; a script assigned to a
/// phase's key is a value and one assigned elsewhere is text, `prefix` no phase; a close and a `$`
/// after it are an escape.
#[test]
fn a_paths_parts_scripts_and_escaped_closes() {
    check(
        NIX,
        r##"{
  services.yubikey-agent.enable = true;
  buildPhase = ''make all'';
  prefix = ''some text'';
  doc = ''uses ''${name} here'';
}
"##,
        expect![[r#"
            Declaration "services"
            Declaration "yubikey-agent"
            Declaration "enable"
            Declaration "buildPhase"
            Value "make all"
            Declaration "prefix"
            String "some text"
            Declaration "doc"
            String "uses ''${name} here""#]],
    );
}
