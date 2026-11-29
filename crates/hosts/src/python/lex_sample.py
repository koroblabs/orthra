#!/usr/bin/env python3
# Greeting helpers, a comment above the code.
import json
from os import path


class Greeter:
    # A comment inside the class.
    def greet(self, person: str, *args, times=1, **kwargs) -> str:
        # Another comment.
        return json.dumps('hello there, my friend')

    def shout(self, text='default words here'):
        return b'byte string content' + rb"raw bytes here" + f"formatted words"

    def long(self):
        return json.dumps("""A triple quoted string
        over several lines of text.""", '''Another triple quoted string, with "quotes" inside it.''')


def helper(first, second=None):
    return print("a string with no escapes, and more words after it")
