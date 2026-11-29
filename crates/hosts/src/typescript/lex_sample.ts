/** Shapes and helpers, documented for the people who call them. */
import type { Settings } from "./settings";
import express = require("express");
export type * from "./types";

// A line comment that says why.
const greeting: string = "Hello, world";
let typed: Map<string, number> = new Map<string, number>();
const escaped = "Fetch the page — then the rest";

interface Shape {
  sides: number;
  area(scale: number): number;
  label?: string;
  readonly origin: { horizontal: number; vertical: number };
}

type Options = { verbose: boolean; level?: number };
type Outcome = { ok: true; value: string } | { ok: false; reason: string };
type Callback = (failure: Error) => void;

enum Colors {
  Crimson,
  Teal = "teal",
}

namespace Geometry {}

abstract class Widget<T> implements Shape {
  sides = 4;
  private readonly cache: Record<string, { hits: number }> = {};
  origin = { horizontal: 0, vertical: 0 };

  constructor(private readonly service: Service, other: number) {
    super();
  }

  area(scale: number): number {
    return scale;
  }

  abstract render(target: Element): void;
  overloaded(first: string): void;

  handler = (event: Event): void => {};
}

function generic<T>(parameter: T, ...rest: T[]): { result: T } {
  return { result: parameter };
}

const typedArrow = (amount: number): string => `${amount} items`;
const useIt = useRead<{ collection: Item[] }>(KEY);
const asserted = input as { identifier: string };
const configured = { colorful: true, wordy: false };
const constant = { first: "one", second: "two" } as const;
const ternary = condition ? (thing) : other;
const viaCall = request({ ignoredKey: 1 }, (handled) => handled);
