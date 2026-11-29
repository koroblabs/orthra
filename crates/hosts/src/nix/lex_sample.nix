{ pkgs, lib ? pkgs.lib, ... }:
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
  description = ''
    A greeter that says hello to ${version} people.
  '';
  /* a block comment */
  meta.description = "A greeter that occured once";
  "quoted-key" = ./path/to/file.nix;
}
