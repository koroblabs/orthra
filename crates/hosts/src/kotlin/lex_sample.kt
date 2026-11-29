package com.example.greeting

import kotlin.collections.List as Items
import org.example.*

/**
 * Greets whoever asks.
 * @param name who to greet
 * @property count how often
 * @author Vladislav Kisel
 * @see [Items]
 */
class Greeter(val name: String, private var count: Int = DEFAULT) : Base(name) {
    companion object Factory {
        const val MAX = 1
    }

    // Says hello.
    fun shout(loud: Boolean): String {
        val message = "Hello\n${name}, ${first + 1} there"
        val raw = """raw $second text with "quotes" inside"""
        val coordinate = "com.squareup.okio"
        val letter = 'x'
        for (entry in entries) {
            println(entry)
        }
        /* outer /* nested */ still outer */
        try {
            println(message + raw)
        } catch (failure: Exception) {
            throw failure
        }
        return message
    }

    enum class Color { RED, GREEN }
}

/** An empty one: */
object Single

/**/
typealias Handler = (Int) -> Unit
