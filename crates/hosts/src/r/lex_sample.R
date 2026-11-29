# Greeting helpers, a comment above the code.
library("dplyr")
require("stringr")

#' Says hello to whoever asks.
#'
#' @param person Who is greeted.
greet(function(person, times = 1, ...) {
  # Another comment.
  print('Hello there, my friend')
  print("and another string")
  print(r"(a raw string with words)")
})
