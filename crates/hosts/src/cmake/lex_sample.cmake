# A comment for the sample.
#[[ A bracket comment
over two lines. ]]
#[=[ A bracket comment with a ]] inside it. ]=]
cmake_minimum_required(VERSION 3.10)
project(foo LANGUAGES CXX)

function(greet)
  # Inside a function.
endfunction()

macro(shout)
endmacro()
set(WIDGET_COUNT 3)
message(STATUS "Configuring the widgets")
