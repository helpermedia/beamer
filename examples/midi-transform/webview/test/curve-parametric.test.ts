import { expect, test } from "bun:test";
import { sampleCurve, valueFunction, withPointAddedNextTo } from "../src/curve";
import { effectiveHandles, withHandleMoved, withHandleReset } from "../src/curve/parametric";
import type { Curve, CurveHandle, CurvePoint, CurveShape } from "../src/model-types";

const curveOf = (shape: CurveShape, points: [number, number][]): Curve => ({
  shape,
  points: points.map(([x, y]) => ({ x, y })),
});

// The values at `steps + 1` evenly spaced x from 0 to 1.
const sampled = (curve: Curve, steps: number) => {
  const valueAt = valueFunction(curve);
  return Array.from({ length: steps + 1 }, (_, step) => valueAt(step / steps));
};

// The largest difference between two curves over 0 to 1.
const largestDifference = (a: Curve, b: Curve) => {
  const left = sampled(a, 2000);
  const right = sampled(b, 2000);
  return Math.max(...left.map((value, index) => Math.abs(value - right[index])));
};

const handle = (dx: number, dy: number): CurveHandle => ({ dx, dy });

// A Bezier curve with handles of all kinds: automatic, explicit, straight
// up or down and too long for their segment.
const bezier: Curve = {
  shape: "bezier",
  points: [
    { x: 0, y: 0.1, after: handle(0.2, 0.5) },
    { x: 0.3, y: 0.2 },
    { x: 0.45, y: 0.8, before: handle(-0.1, 0.2), after: handle(0, -0.3), aligned: false },
    { x: 0.7, y: 0.6, before: handle(-0.5, 0.1) },
    { x: 1, y: 1, before: handle(-0.1, 0.4) },
  ],
};

test("the editor computes the parametric curves the processor plays", () => {
  // The same values as test_values_the_web_ui_checks in parametric.rs of
  // beamer-core's curve module.
  const points: [number, number][] = [[0, 0.1], [0.3, 0.2], [0.45, 0.8], [0.7, 0.6], [1, 1]];
  const bSpline = valueFunction(curveOf("b_spline", points));
  const quadratic = valueFunction(curveOf("b_spline", [[0.1, 0], [0.3, 1], [0.9, 0.4]]));
  const bezierAt = valueFunction(bezier);
  const expected: [(x: number) => number, number, number][] = [
    [bSpline, 0.1, 0.1446851339125278],
    [bSpline, 0.35, 0.4079685870016406],
    [bSpline, 0.5, 0.620823446185583],
    [bSpline, 0.65, 0.6819310787258973],
    [bSpline, 0.9, 0.8771705921744496],
    [quadratic, 0.2, 0.3455844122715716],
    [quadratic, 0.5, 0.6249223594996214],
    [quadratic, 0.8, 0.4911688245431431],
    [bezierAt, 0.1, 0.29795216660029655],
    [bezierAt, 0.35, 0.5279810060990935],
    [bezierAt, 0.5, 0.6053703127243922],
    [bezierAt, 0.6, 0.6112717934407426],
    [bezierAt, 0.9, 0.8202621596278644],
  ];
  for (const [valueAt, x, y] of expected) expect(Math.abs(valueAt(x) - y)).toBeLessThan(1e-12);
});

test("the parametric shapes run into their first and last point", () => {
  const points: [number, number][] = [[0.1, 0.2], [0.3, 0.9], [0.6, 0.1], [0.9, 0.7]];
  for (const shape of ["b_spline", "bezier"] as const) {
    const valueAt = valueFunction(curveOf(shape, points));
    // Just inside the end points, where the curve no longer holds.
    expect(valueAt(0.1 + 1e-9)).toBeCloseTo(0.2, 6);
    expect(valueAt(0.9 - 1e-9)).toBeCloseTo(0.7, 6);
  }
});

test("a Bezier curve runs through every point", () => {
  for (const point of bezier.points) expect(valueFunction(bezier)(point.x)).toBeCloseTo(point.y, 12);
});

test("a B-spline of two points is a line and of three a quadratic", () => {
  const line = valueFunction(curveOf("b_spline", [[0.2, 0.1], [0.8, 0.7]]));
  for (const x of [0.3, 0.5, 0.75]) expect(line(x)).toBeCloseTo(x - 0.1, 12);
  const quadratic = valueFunction(curveOf("b_spline", [[0, 0], [0.3, 1], [1, 0.2]]));
  for (const t of [0.1, 0.25, 0.5, 0.8]) {
    const s = 1 - t;
    expect(quadratic(2 * s * t * 0.3 + t * t)).toBeCloseTo(2 * s * t + t * t * 0.2, 12);
  }
});

test("a Bezier curve with automatic handles is the monotone curve", () => {
  const points: [number, number][] = [[0, 0.1], [0.3, 0.2], [0.45, 0.8], [0.7, 0.6], [0.72, 0.6], [1, 1]];
  expect(largestDifference(curveOf("bezier", points), curveOf("monotone", points))).toBeLessThan(1e-12);
});

test("the effective handles are scaled to fit their segment and 0 to 1", () => {
  const handles = effectiveHandles(bezier.points);
  // No segment before the first point or after the last.
  expect(handles[0].before).toBeNull();
  expect(handles[4].after).toBeNull();
  // Within its segment and 0 to 1, as it is.
  expect(handles[0].after).toEqual(handle(0.2, 0.5));
  // Upward from y 1, so nothing is left of it.
  expect(handles[4].before?.dx).toBeCloseTo(0, 12);
  expect(handles[4].before?.dy).toBeCloseTo(0, 12);
  // Straight down is held by y alone and fits.
  expect(handles[2].after).toEqual(handle(0, -0.3));
  // Twice as wide as its segment.
  expect(handles[3].before?.dx).toBeCloseTo(-0.25, 12);
  expect(handles[3].before?.dy).toBeCloseTo(0.05, 12);
  // An automatic handle: a third of its segment, along the monotone slope.
  expect(handles[1].before?.dx).toBeCloseTo(-0.1, 12);
});

test("a point added from the keyboard keeps a Bezier curve exactly", () => {
  const curves: Curve[] = [
    bezier,
    curveOf("bezier", [[0, 0], [0.4, 0.7], [0.6, 0.65], [1, 1]]),
    {
      shape: "bezier",
      points: [
        { x: 0, y: 0, after: handle(0.3, 0.6) },
        { x: 0.5, y: 0.4, before: handle(-0.1, -0.2), after: handle(0.2, 0) },
        { x: 1, y: 0.9, before: handle(-0.1, 0.05) },
      ],
    },
  ];
  for (const curve of curves) {
    for (let index = 0; index < curve.points.length; index++) {
      const added = withPointAddedNextTo(curve, index);
      if (typeof added === "string") throw new Error(added);
      expect(largestDifference(added.curve, curve)).toBeLessThan(1e-12);
      // The new point's handles come from the split, aligned.
      const point = added.curve.points[added.index];
      expect(point.before).toBeDefined();
      expect(point.after).toBeDefined();
      expect(point.aligned).toBeUndefined();
      expect(point.x * 127).toBeCloseTo(Math.round(point.x * 127), 9);
    }
  }
});

test("a point added to a Bezier curve stores the automatic handles it would change", () => {
  const curve = curveOf("bezier", [[0, 0], [0.2, 0.3], [0.4, 0.5], [0.6, 0.8], [0.8, 0.9], [1, 1]]);
  const stored = (point: CurvePoint) => [point.before != null, point.after != null];
  const storedAfterAdding = (index: number) => {
    const added = withPointAddedNextTo(curve, index);
    if (typeof added === "string") throw new Error(added);
    return added.curve.points.map(stored);
  };
  // Besides the new point and the facing handles of its neighbors, the
  // handles of the neighbors that follow their slopes, which the new point
  // changes. The slope at an end point follows the two points next to it.
  const none = [false, false];
  const both = [true, true];
  expect(storedAfterAdding(2)).toEqual([none, none, both, both, both, none, none]);
  expect(storedAfterAdding(0)).toEqual([[false, true], both, both, none, none, none, none]);
  expect(storedAfterAdding(1)).toEqual([[false, true], both, both, both, none, none, none]);
  expect(storedAfterAdding(5)).toEqual([none, none, none, none, both, both, [true, false]]);
});

test("a handle moves and the other one turns along while they are aligned", () => {
  const curve = curveOf("bezier", [[0, 0], [0.5, 0.5], [1, 1]]);
  const moved = withHandleMoved(curve, 1, "after", 0.1, 0.1);
  const point = moved.points[1];
  expect(point.after).toEqual(handle(0.1, 0.1));
  // The automatic handle before was a third of 0.5 by x along a slope of
  // 1. It keeps that length.
  const length = Math.hypot(0.5 / 3, 0.5 / 3);
  expect(point.before?.dx).toBeCloseTo(-length / Math.SQRT2, 12);
  expect(point.before?.dy).toBeCloseTo(-length / Math.SQRT2, 12);
  expect(point.aligned).toBeUndefined();

  // A stored handle keeps its own length too.
  const turned = withHandleMoved(moved, 1, "before", 0, -0.3).points[1];
  expect(turned.before).toEqual(handle(0, -0.3));
  expect(turned.after?.dx).toBeCloseTo(0, 12);
  expect(turned.after?.dy).toBeCloseTo(0.1 * Math.SQRT2, 12);
});

test("a handle moved alone breaks the alignment", () => {
  const curve = curveOf("bezier", [[0, 0], [0.5, 0.5], [1, 1]]);
  const alone = withHandleMoved(curve, 1, "after", 0.1, 0.3, true);
  expect(alone.points[1]).toEqual({ x: 0.5, y: 0.5, after: handle(0.1, 0.3), aligned: false });
  // Not aligned, a later move leaves the other handle too.
  expect(withHandleMoved(alone, 1, "before", -0.2, 0).points[1]).toEqual({
    x: 0.5,
    y: 0.5,
    before: handle(-0.2, 0),
    after: handle(0.1, 0.3),
    aligned: false,
  });
});

test("a handle points away from its point and an end point turns no handle it lacks", () => {
  const curve = curveOf("bezier", [[0, 0], [0.5, 0.5], [1, 1]]);
  // Dragged past its point by x, a handle stands straight up or down.
  expect(withHandleMoved(curve, 1, "before", 0.2, 0.1, true).points[1].before).toEqual(handle(0, 0.1));
  expect(withHandleMoved(curve, 1, "after", -0.2, -0.1, true).points[1].after).toEqual(handle(0, -0.1));
  // The first point has no segment before it.
  expect(withHandleMoved(curve, 0, "after", 0.1, 0.2).points[0]).toEqual({ x: 0, y: 0, after: handle(0.1, 0.2) });
});

test("a reset handle is automatic again and both reset are aligned again", () => {
  const curve: Curve = {
    shape: "bezier",
    points: [{ x: 0, y: 0 }, { x: 0.5, y: 0.5, before: handle(-0.1, 0), after: handle(0.1, 0.3), aligned: false }, { x: 1, y: 1 }],
  };
  const one = withHandleReset(curve, 1, "after");
  expect(one.points[1]).toEqual({ x: 0.5, y: 0.5, before: handle(-0.1, 0), aligned: false });
  const both = withHandleReset(one, 1, "before");
  expect(both.points[1]).toEqual({ x: 0.5, y: 0.5 });
  // Fully automatic, the curve is the monotone one again.
  expect(largestDifference(both, { ...both, shape: "monotone" })).toBeLessThan(1e-12);
});

test("the drawn parametric curves stay within 0 to 1", () => {
  const turning: Curve = {
    shape: "bezier",
    points: [{ x: 0, y: 0.5, after: handle(0.3, 2) }, { x: 1, y: 0.5, before: handle(-0.3, -2) }],
  };
  for (const curve of [bezier, turning, curveOf("b_spline", [[0, 0], [0.1, 1], [0.2, 0], [1, 1]])]) {
    for (const point of sampleCurve(curve, 500)) {
      expect(point.y).toBeGreaterThanOrEqual(0);
      expect(point.y).toBeLessThanOrEqual(1);
    }
  }
});
