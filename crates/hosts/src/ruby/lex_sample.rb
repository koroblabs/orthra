#!/usr/bin/env ruby
# frozen_string_literal: true

# Greeting helpers, a comment above the code.
require "active_support/core_ext"

module Greetings
  # @param person [String] who is greeted
  # @return [String] the greeting
  class Greeter
    def greet(person, times = 1, *rest, key: 1)
      puts "Hello there, #{person} and my friend"
      puts 'single quoted words', %q(quoted words here), %Q(more #{person} words)
      puts :"a symbol", `ls -la`
      %w[alpha beta gamma].each do |name|
        puts name
      end
    end

    def shout(text)
      text.upcase
    end
  end
end
