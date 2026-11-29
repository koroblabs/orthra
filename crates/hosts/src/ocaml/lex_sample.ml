(* A comment. *)
(** Module doc. *)
open Stdlib

(* A comment with (* a nested one *) inside. *)
(** Doc for greet. *)
let greet ?(label = "x") person (a, b) ~named =
  let msg = "Hello world {|raw|}" in
  print_endline msg; Printf.printf "%d items" person

let rec fact n = if n = 0 then 1 else n * fact (n - 1)

type color = Red | Green of int
type tree = Leaf | Node of { left_side : tree; value : int }
type t = { mutable count : int; name : string }
exception My_error of string
module Foo = struct
  let inner = 1
end
module type S = sig
  val sig_val : int
end
class point x_init = object
  val mutable x = x_init
  method get_x = x
end
let f = function Some value -> value | None -> 0
let s = {|raw string|}
let c = 'a'
let nl = '\n'
let row = (***** not a doc *****)
[@@@ocaml.warning "-a"]
let x = 1 [@@deprecated "A deprecation message."]
let y = 2 [@@deriving show "skipped payload"]
