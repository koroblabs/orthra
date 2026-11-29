(** Interface doc. *)
(* plain *)
val greet : ?label:string -> string -> unit
(** Doc for greet. *)

type color = Red | Green of int
type t = { mutable count : int; name : string }
module type S = sig
  val inner : int
end
module Foo : S
exception My_error of string
class point : int -> object method get_x : int end
val old : int -> int [@@deprecated "Use the new one."]
