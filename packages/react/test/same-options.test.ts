import { expect, test } from "bun:test";
import type { UncomparableKeys } from "../src/option-keys";
import { sameOptions } from "../src/same-options";

test("options are the same by content, a list element by element", () => {
  expect(sameOptions({ wheelCap: 8, reset: ["ctrl-click"] }, { wheelCap: 8, reset: ["ctrl-click"] })).toBe(true);
  expect(sameOptions({ reset: ["ctrl-click"] }, { reset: ["alt-click"] })).toBe(false);
  expect(sameOptions({ reset: [] }, { reset: ["alt-click"] })).toBe(false);
  expect(sameOptions({ wheelCap: 8 }, { wheelCap: 9 })).toBe(false);
});

test("Infinity and NaN keep their values", () => {
  expect(sameOptions({ wheelCap: Infinity }, { wheelCap: Infinity })).toBe(true);
  expect(sameOptions({ wheelCap: NaN }, { wheelCap: NaN })).toBe(true);
  expect(sameOptions({ wheelCap: Infinity }, { wheelCap: NaN })).toBe(false);
  expect(sameOptions({ wheelCap: Infinity }, { wheelCap: -Infinity })).toBe(false);
});

test("a missing option and an undefined one are the same", () => {
  expect(sameOptions({ wheelCap: undefined }, {})).toBe(true);
  expect(sameOptions({}, { wheelCap: 8 })).toBe(false);
});

test("UncomparableKeys finds the options that are no plain values", () => {
  type Found = UncomparableKeys<{ cap?: number; reset?: string[]; text: () => string; shape?: { x: number } }>;
  const found: Found[] = ["text", "shape"];
  // @ts-expect-error A list of plain values is compared by content.
  const list: Found = "reset";
  // @ts-expect-error A plain value is compared by content.
  const plain: Found = "cap";
  expect([...found, list, plain]).toHaveLength(4);
});
