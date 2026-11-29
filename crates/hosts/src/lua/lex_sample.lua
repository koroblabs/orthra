-- Greeting helpers, a comment above the code.
local util = require("lazy.core.util")

--- Says hello to whoever asks.
---@param person string
local function greet(person, times)
  --[[ A block comment
  over two lines. ]]
  --[==[ A long bracket comment. ]==]
  print('Hello there, my friend', "and another string")
  return [[A long string
  over two lines.]]
end

local count
local first, second = 1, 2
local ok, err = pcall(greet, "x")
local plain = "A plain string with words"

function shout(text, ...)
  return [==[Level one long string]==] .. text
end
