# Greeting helpers, a comment above the code.
#= A block comment
   over two lines. =#
module Greetings

struct Person
end

function greet(person, times::Int, name = "Anonymous visitor")
    println("Hello there, my friend $person")
    println("""A triple quoted string
    over two lines of text.""")
    println(r"[a-z]+ and words", md"some markdown words", raw"raw words here")
    return 'x'
end

macro shout(text)
    return text
end

end
