use expect_test::expect;

use crate::tests::check;

#[test]
fn nix_prose_is_comments_strings_and_the_names_an_expression_declares() {
    check(
        "/default.nix",
        r##"{ pkgs, lib ? pkgs.lib, ... }:
# Builds the greeter.
let
  version = "1.2.3";
  /** Seperates the greeting. */
  greet = name: "Hello ${name}, welcome\n";
in
pkgs.stdenv.mkDerivation {
  pname = "greeter";
  inherit version;
  src = pkgs.fetchurl {
    url = "https://example.com/greeter-${version}.tar.gz";
    hash = "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
  };
  buildPhase = ''
    make recieve
    echo "${greet "x"}"
  '';
  installPhase = ''
    mkdir -p $out/bin
  '';
  /* a block comment */
  meta.description = "A greeter that occured once";
  "quoted-key" = ./path/to/file.nix;
}
"##,
        expect![[r#"
            nix
            > { pkgs, lib ? pkgs.lib, ... }:
            > # Builds the greeter.
              ^^^^^^^^^^^^^^^^^^^^^ comment
            > let
            >   version = "1.2.3";
                ^^^^^^^ declaration
                           ^^^^^ value
            >   /** Seperates the greeting. */
                    ^^^^^^^^^^^^^^^^^^^^^^^^^^ doccomment
            >   greet = name: "Hello ${name}, welcome\n";
                ^^^^^ declaration
                        ^^^^ declaration
                               ^^^^^ string
                                            ^^^^^^^^^ string
            > in
            > pkgs.stdenv.mkDerivation {
            >   pname = "greeter";
                ^^^^^ declaration
                         ^^^^^^^ value
            >   inherit version;
            >   src = pkgs.fetchurl {
                ^^^ declaration
            >     url = "https://example.com/greeter-${version}.tar.gz";
                  ^^^ declaration
                         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ string
                                                               ^^^^^^^ string
            >     hash = "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
                  ^^^^ declaration
                          ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ value
            >   };
            >   buildPhase = ''
                ^^^^^^^^^^ declaration
            >     make recieve
                  ^^^^^^^^^^^^ value (+1 lines)
            >     echo "${greet "x"}"
                                 ^ value
                                    ^ value
            >   '';
            >   installPhase = ''
                ^^^^^^^^^^^^ declaration
            >     mkdir -p $out/bin
                  ^^^^^^^^^^^^^^^^^ value
            >   '';
            >   /* a block comment */
                ^^^^^^^^^^^^^^^^^^^^^ comment
            >   meta.description = "A greeter that occured once";
                ^^^^ declaration
                     ^^^^^^^^^^^ declaration
                                    ^^^^^^^^^^^^^^^^^^^^^^^^^^^ string
            >   "quoted-key" = ./path/to/file.nix;
                 ^^^^^^^^^^ value
            > }
        "#]],
    );
}
