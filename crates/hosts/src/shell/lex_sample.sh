#!/usr/bin/env bash
# Greets whoever asks.
set -eu

function greet {
  local person
  echo "Hello there, my friend $person"
  echo "Done ${person} and more words"
}

export GREETING
for name in alice bob; do
  greet "$name"
done
