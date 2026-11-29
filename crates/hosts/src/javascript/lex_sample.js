#!/usr/bin/env node
/**
 * Formats a greeting for the people who asked for one.
 * @param {string} person whom to greet
 */
import { readFile } from "node:fs/promises";
import "./side-effects.css";
export { greet, Counter } from "./greeting.js";
const path = require("node:path");
const fixture = await import("./fixtures/people.json");

// A line comment that says why.
/* A block comment
   over two lines. */

const greeting = "Hello, world", farewell = 'Goodbye for now';
let count = 0;
var legacy = `Hello ${person.name}, you have ${items.map((item) => `one ${item}`)} messages`;
const pattern = /quick brown/gi, ratio = total / parts / 2;
const flags = new RegExp("[a-z]+", "gims");

function greet(person, title = "friend", ...others) {
  return `Dear ${title} ${person}`;
}

function* generateNumbers(limit) {
  yield limit;
}

const double = (value) => value * 2;
const triple = amount => amount * 3;
const settings = { verbose: true, retries: 3, describe() { return "settings"; } };
configure({ optionName: true }, (callbackArg) => callbackArg);

for (const looped of items) {}
for (let index = 0, length = items.length; index < length; index++) {}
const { destructured } = source;

class Counter extends Base {
  total = 0;
  #secret = "hidden text";
  static instances = 0;

  constructor(start, step) {
    super();
    this.total = start;
  }

  increment(amount) {
    return this.total + amount;
  }

  get current() {
    return this.total;
  }

  delete(key) {}
}

const element = (
  <section className="card" title="A tooltip for readers">
    Visible text for readers {count} more words&nbsp;here
    <Button label="Press me" onClick={() => greet("someone")} />
  </section>
);
