module My.Module

open System

/// Greets whoever asks.
type Greeter(name: string) =
    let mutable count = 0
    // line comment
    (* block comment (* nested *) still a comment *)
    let verbatim = @"verb\atim"
    let tri = """triple quoted text"""
    let interp = $"Hi {name}"
    let message = "Hello world again"
    let product = (*) 2 3

type Rec = { Field: int; Other: string }

let rec factorial n = if n = 0 then 1 else n * factorial (n - 1)
let add (a: int) = a + 1
let ch = 'c'
[<Literal>]
let Thing = 3
