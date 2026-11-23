import { expect, test } from "bun:test";
import { bendMiddle, bendThrough, MAX_BEND, valueFunction, withSegmentBend } from "../src/curve";
import { mergeBends, splitBend } from "../src/curve/bend";
import type { Curve, CurveShape } from "../src/model-types";

const curveOf = (shape: CurveShape, points: [number, number][]): Curve => ({
  shape,
  points: points.map(([x, y]) => ({ x, y })),
});

test("the editor computes the Hermite curves the processor plays", () => {
  // The same values as test_values_the_web_ui_checks in hermite.rs of
  // beamer-core's curve module.
  const points: [number, number][] = [[0, 0.1], [0.3, 0.2], [0.45, 0.8], [0.7, 0.6], [1, 1]];
  const monotone = valueFunction(curveOf("monotone", points));
  const floor = valueFunction(curveOf("monotone", [[0.2, 0], [0.5, 0.9], [1, 1]]));
  const catmullRom = valueFunction(curveOf("catmull_rom", points));
  const natural = valueFunction(curveOf("natural", points));
  // Where the natural spline overshoots, the output holds at 1.
  const steep = valueFunction(curveOf("natural", [[0, 0], [0.4, 0.95], [0.6, 0.98], [1, 0]]));
  const expected: [(x: number) => number, number, number][] = [
    [monotone, 0.1, 0.11083158630328444],
    [monotone, 0.35, 0.37064989517819696],
    [monotone, 0.5, 0.7792000000000001],
    [monotone, 0.65, 0.6208],
    [monotone, 0.9, 0.7853198653198653],
    [floor, 0.1, 0],
    [floor, 0.3, 0.4043445692883894],
    [floor, 0.45, 0.8474133895131085],
    [floor, 0.75, 0.9752808988764046],
    [catmullRom, 0.1, 0.10617283950617284],
    [catmullRom, 0.35, 0.37901234567901226],
    [catmullRom, 0.5, 0.8082909090909093],
    [catmullRom, 0.65, 0.6171636363636362],
    [catmullRom, 0.9, 0.8451178451178452],
    // Below 0, held at 0.
    [natural, 0.1, 0],
    [natural, 0.35, 0.4093776371308016],
    [natural, 0.5, 0.8621097046413503],
    [natural, 0.65, 0.6700210970464133],
    [natural, 0.9, 0.7651945616502578],
    [steep, 0.2, 0.5671428571428572],
    [steep, 0.5, 1],
    [steep, 0.8, 0.604642857142857],
  ];
  for (const [valueAt, x, y] of expected) {
    expect(valueAt(x)).toBeCloseTo(y, 12);
  }
});

test("the Hermite shapes and the bend run through every point", () => {
  const points: [number, number][] = [[0, 0.1], [0.3, 0.2], [0.45, 0.8], [0.7, 0.6], [1, 1]];
  for (const shape of ["monotone", "catmull_rom", "natural", "bend"] as const) {
    const valueAt = valueFunction(curveOf(shape, points));
    for (const [x, y] of points) expect(valueAt(x)).toBeCloseTo(y, 12);
  }
});

test("the editor computes the bend curve the processor plays", () => {
  // The same values as test_values_the_web_ui_checks in bend.rs of
  // beamer-core's curve module.
  const valueAt = valueFunction({
    shape: "bend",
    points: [
      { x: 0, y: 0.1, bend: 0.6 },
      { x: 0.3, y: 0.8, bend: -0.9 },
      { x: 0.7, y: 0.4, bend: 0.25 },
      { x: 1, y: 1 },
    ],
  });
  const expected: [number, number][] = [
    [0.1, 0.5503518036326028],
    [0.2, 0.7290740353431452],
    [0.35, 0.7987913359667447],
    [0.5, 0.78],
    [0.65, 0.6089894680165217],
    [0.8, 0.6705825054081134],
    [0.95, 0.937349503244868],
  ];
  for (const [x, y] of expected) expect(valueAt(x)).toBeCloseTo(y, 12);

  const [left, right] = splitBend(0.6, 0.3);
  expect(left).toBeCloseTo(0.2049978814687217, 12);
  expect(right).toBeCloseTo(0.4504008506480095, 12);
  expect(mergeBends(0.3, -0.7)).toBeCloseTo(-0.5063291139240506, 12);
});

test("a bend runs through the middle of its segment at its share", () => {
  for (const bend of [-MAX_BEND, -0.5, -1e-12, 0, 1e-12, 0.3, MAX_BEND]) {
    const valueAt = valueFunction({ shape: "bend", points: [{ x: 0.2, y: 0.1, bend }, { x: 0.6, y: 0.9 }] });
    expect(valueAt(0.4)).toBeCloseTo(0.1 + (0.8 * (1 + bend)) / 2, 12);
  }
});

test("a tiny bend runs straight, as in bend.rs", () => {
  // Bends whose exponent times x is subnormal would lose their precision in
  // the bow's ratio.
  for (const bend of [5e-324, -5e-324, 1e-320, 1e-300, 1e-17]) {
    const valueAt = valueFunction({ shape: "bend", points: [{ x: 0, y: 0, bend }, { x: 1, y: 1 }] });
    for (const x of [0.3, 0.7]) expect(Math.abs(valueAt(x) - x)).toBeLessThan(1e-15);
  }
});

test("a split bend keeps the curve and a merge undoes it", () => {
  for (const [bend, share] of [[0.6, 0.3], [-0.95, 0.5], [MAX_BEND, 0.9], [-0.2, 0.01]]) {
    const whole = valueFunction({ shape: "bend", points: [{ x: 0.1, y: 0.2, bend }, { x: 0.7, y: 0.95 }] });
    const x = 0.1 + 0.6 * share;
    const [left, right] = splitBend(bend, share);
    const parts = valueFunction({
      shape: "bend",
      points: [{ x: 0.1, y: 0.2, bend: left }, { x, y: whole(x), bend: right }, { x: 0.7, y: 0.95 }],
    });
    for (let step = 0; step <= 100; step++) expect(Math.abs(parts(step / 100) - whole(step / 100))).toBeLessThan(1e-14);
    expect(mergeBends(left, right)).toBeCloseTo(bend, 14);
  }
  // Bends that add up to more than the largest one give it; opposite ones
  // cancel; a straight segment leaves the other bend as it was.
  expect(mergeBends(0.9, 0.9)).toBe(MAX_BEND);
  expect(mergeBends(-0.9, -0.9)).toBe(-MAX_BEND);
  expect(mergeBends(0.5, -0.5)).toBeCloseTo(0, 15);
  expect(mergeBends(0.3, 0)).toBe(0.3);
  expect(mergeBends(0, -0.3)).toBe(-0.3);
});

test("a bend handle sits on the curve at the middle of its segment and sets the bend it is dragged to", () => {
  const start = { x: 0.2, y: 0.1 };
  const end = { x: 0.6, y: 0.9 };
  for (const bend of [-MAX_BEND, -0.5, 0, 0.3, MAX_BEND]) {
    const middle = bendMiddle(start, end, bend);
    const valueAt = valueFunction({ shape: "bend", points: [{ ...start, bend }, end] });
    expect(middle.x).toBeCloseTo(0.4, 15);
    expect(middle.y).toBeCloseTo(valueAt(0.4), 12);
    expect(bendThrough(start, end, middle.y)).toBeCloseTo(bend, 12);
  }
  // Up bows up whichever way the segment runs: on a falling segment a
  // higher middle is a negative bend.
  expect(bendThrough(start, end, 0.7)).toBeCloseTo(0.5, 12);
  expect(bendThrough(end, start, 0.7)).toBeCloseTo(-0.5, 12);
  // Beyond the ends the bend stops at the largest one; a flat segment
  // stays straight.
  expect(bendThrough(start, end, 1)).toBe(MAX_BEND);
  expect(bendThrough(start, end, 0)).toBe(-MAX_BEND);
  expect(bendThrough(start, { x: 0.6, y: 0.1 }, 0.5)).toBe(0);
});

test("a segment's bend is set within MAX_BEND and a straight one is left out", () => {
  const curve = { shape: "bend" as const, points: [{ x: 0, y: 0 }, { x: 0.5, y: 0.7, bend: 0.4 }, { x: 1, y: 1 }] };
  expect(withSegmentBend(curve, 0, 0.3).points[0]).toEqual({ x: 0, y: 0, bend: 0.3 });
  expect(withSegmentBend(curve, 0, 2).points[0]).toEqual({ x: 0, y: 0, bend: MAX_BEND });
  expect(withSegmentBend(curve, 1, 0).points[1]).toEqual({ x: 0.5, y: 0.7 });
  expect(curve.points[1].bend).toBe(0.4);
});
