library greet;

import 'dart:async';
export 'src/greeter.dart';

/// Greets whoever asks.
class Greeter {
  // Print it.
  /* A plain block. */
  int counts = 0;
  var total = 0;

  /** Builds the greeting. */
  void greet(int length) {
    print('Hello\nworld');
    print("recieve this");
    print('Counted $length greetings and ${length + 1} more');
    print(r'raw \n text');
    print('''
      A multiline string
      with quotes inside.
    ''');
  }
}

enum Color { red, green, blue }

mixin Walker {}

typedef Callback = Function;
