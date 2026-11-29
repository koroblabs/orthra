package com.example.greeting

import scala.collection.mutable.ListBuffer
import scala.util.{Try, Success}

/**
 * Greets whoever asks.
 * @param name who to greet
 * @tparam T the kind of item
 * @see [[Items]]
 */
class Greeter(val name: String, private var count: Int = 0) extends Base {
  // Says hello.
  def shout(loud: Boolean): String = {
    val message = "Hello\nworld and \"quoted\" text"
    val templated = s"Hi $name, you have ${count + 1} items left"
    val raw = """raw "text" here
      second line with words"""
    val letter = 'x'
    for (item <- items) {
      println(item)
    }
    /* outer /* nested */ still outer */
    message
  }
}

object Single

trait Shape { def area: Double }

enum Color {
  case Red
  case Green
}

type Handler = Int => Unit
given orderingByName: Ordering[User] = Ordering.by(_.name)
