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
#[==[ A bracket comment of a level
the close of another ]=] does not end. ]==]
option(USE_ZLIB "Use zlib for the archives" ON)
set(USE_PTHREADS ON CACHE BOOL
    "Use the pthreads library.")
set(CMAKE_CXX_STANDARD 17)
set(_private_flag 1)
MACRO (ADD_THING name sources)
  MESSAGE (SEND_ERROR
    "${name}::target is wrong: $ENV{CXX}")
ENDMACRO()
add_custom_command(OUTPUT out COMMAND sh -c \"make || exit\" COMMENT "Generating the output")
if(NAME STREQUAL "AppleClang")
endif()
