import { expect, test } from "bun:test";
import {
  IDENTITY,
  hasIdentityPoints,
  withIdentityPoints,
  MAX_POINTS,
  MIN_GAP,
  sampleCurve,
  valueFunction,
  withPointAdded,
  withPointAddedNextTo,
  withPointMoved,
  withPointRemoved,
} from "../src/curve";
import type { AddRefusal, PointAdded } from "../src/curve";
import type { Curve, CurveShape } from "../src/model-types";

// The result of an add that the test expects to succeed.
function pointAdded(result: PointAdded | AddRefusal): PointAdded {
  if (typeof result === "string") throw new Error(result);
  return result;
}

const monotone = (points: [number, number][]): Curve => ({
  shape: "monotone",
  points: points.map(([x, y]) => ({ x, y })),
});

test("the linear shape runs straight and holds beyond its points", () => {
  const valueAt = valueFunction({ shape: "linear", points: [{ x: 0.2, y: 0.3 }, { x: 0.6, y: 0.5 }] });
  expect(valueAt(0)).toBe(0.3);
  expect(valueAt(0.4)).toBeCloseTo(0.4, 12);
  expect(valueAt(1)).toBe(0.5);
  expect(valueAt(Number.NaN)).toBe(0.3);
});

test("every shape holds the values of its end points beyond them", () => {
  const shapes: CurveShape[] = ["linear", "monotone", "catmull_rom", "natural", "b_spline", "bezier", "bend"];
  for (const shape of shapes) {
    const valueAt = valueFunction({ shape, points: [{ x: 0.2, y: 0.3 }, { x: 0.6, y: 0.5 }, { x: 0.8, y: 0.9 }] });
    expect([valueAt(0), valueAt(0.1), valueAt(-1), valueAt(Number.NaN)]).toEqual([0.3, 0.3, 0.3, 0.3]);
    expect([valueAt(0.9), valueAt(1), valueAt(2)]).toEqual([0.9, 0.9, 0.9]);
  }
});

test("the drawn curve keeps the corners of the linear shape", () => {
  const curve: Curve = { shape: "linear", points: [{ x: 0, y: 0 }, { x: 0.333, y: 0.9 }, { x: 1, y: 1 }] };
  const drawn = sampleCurve(curve, 10);
  expect(drawn).toContainEqual({ x: 0.333, y: 0.9 });
  expect(drawn[0]).toEqual({ x: 0, y: 0 });
  expect(drawn[drawn.length - 1]).toEqual({ x: 1, y: 1 });
});

test("a point moves no closer to its neighbors than MIN_GAP", () => {
  const curve = monotone([[0, 0], [0.5, 0.5], [1, 1]]);
  expect(withPointMoved(curve, 1, 0, 2).points[1]).toEqual({ x: MIN_GAP, y: 1 });
  expect(withPointMoved(curve, 1, 1, -1).points[1]).toEqual({ x: 1 - MIN_GAP, y: 0 });
  // The end points move within 0 to 1.
  expect(withPointMoved(curve, 0, -0.5, 0.2).points[0]).toEqual({ x: 0, y: 0.2 });
  expect(withPointMoved(curve, 2, 0.9, 0.8).points[2]).toEqual({ x: 0.9, y: 0.8 });
});

test("a moved point keeps its bend and its handles", () => {
  const curve: Curve = {
    shape: "bezier",
    points: [{ x: 0, y: 0, bend: 0.4 }, { x: 0.5, y: 0.5, before: { dx: -0.1, dy: 0 }, after: null, aligned: false }, { x: 1, y: 1 }],
  };
  expect(withPointMoved(curve, 0, 0, 0.2).points[0]).toEqual({ x: 0, y: 0.2, bend: 0.4 });
  expect(withPointMoved(curve, 1, 0.4, 0.6).points[1]).toEqual({
    x: 0.4,
    y: 0.6,
    before: { dx: -0.1, dy: 0 },
    after: null,
    aligned: false,
  });
});

test("a point closer to its neighbors than MIN_GAP still moves by y", () => {
  const curve = monotone([[0.5, 0], [0.501, 0.5], [0.502, 1]]);
  expect(withPointMoved(curve, 1, 0.9, 0.7).points[1]).toEqual({ x: 0.501, y: 0.7 });
  // Away from a neighbor it is too close to, but not toward it.
  const near = monotone([[0, 0], [0.002, 0.5], [1, 1]]);
  expect(withPointMoved(near, 1, 0.001, 0.5).points[1].x).toBe(0.002);
  expect(withPointMoved(near, 1, 0.5, 0.5).points[1].x).toBe(0.5);
});

test("a point is added in its place by x", () => {
  const quarter = pointAdded(withPointAdded(IDENTITY, 0.25, 0.6));
  expect(quarter.index).toBe(1);
  expect(quarter.curve.points.map((point) => point.x)).toEqual([0, 0.25, 1]);
  // Not on top of another point.
  expect(withPointAdded(IDENTITY, MIN_GAP / 2, 0.5)).toBe("no_room");
});

test("a curve takes no more than MAX_POINTS", () => {
  let curve = IDENTITY;
  for (let step = 1; step < MAX_POINTS - 1; step++) {
    curve = pointAdded(withPointAdded(curve, step / MAX_POINTS, 0.5)).curve;
  }
  expect(curve.points.length).toBe(MAX_POINTS);
  expect(withPointAdded(curve, 0.95, 0.5)).toBe("full");
});

test("a curve keeps at least two points", () => {
  const three = monotone([[0, 0], [0.5, 0.8], [1, 1]]);
  const two = withPointRemoved(three, 1);
  expect(two.points.map((point) => point.x)).toEqual([0, 1]);
  expect(withPointRemoved(two, 0)).toBe(two);
});

test("a key adds a point midway to the right neighbor on the velocity grid", () => {
  const curve: Curve = { shape: "linear", points: [{ x: 0, y: 0.1 }, { x: 0.5, y: 0.6 }, { x: 1, y: 0.9 }] };
  const added = withPointAddedNextTo(curve, 0);
  if (typeof added === "string") throw new Error(added);
  expect(added.index).toBe(1);
  // Midway is 31.75 of 127, which snaps to 32.
  expect(added.curve.points[1].x).toBe(32 / 127);
  // On the line, so the sound stays the same.
  expect(added.curve.points[1].y).toBeCloseTo(0.1 + 32 / 127, 15);
  // Next to the last point it goes to the left neighbor.
  const last = withPointAddedNextTo(curve, 2);
  if (typeof last === "string") throw new Error(last);
  expect(last.index).toBe(2);
  expect(last.curve.points.map((point) => point.x)).toEqual([0, 0.5, 95 / 127, 1]);
});

test("a key adds a point between two that lie two velocities apart", () => {
  // For most velocities, such as 100 and 102, the distance to the one
  // between falls short of `1 / 127` by rounding.
  expect(101 / 127 - 100 / 127).toBeLessThan(MIN_GAP);
  for (let velocity = 1; velocity <= 124; velocity++) {
    const curve = monotone([[0, 0], [velocity / 127, 0.2], [(velocity + 2) / 127, 0.4], [1, 1]]);
    const added = withPointAddedNextTo(curve, 1);
    if (typeof added === "string") throw new Error(`${added} at ${velocity}`);
    expect(added.curve.points[2].x).toBe((velocity + 1) / 127);
    // A click there adds it too.
    expect(pointAdded(withPointAdded(curve, (velocity + 1) / 127, 0.3)).index).toBe(2);
  }
  // The same for points off the grid, as long as a step lies a velocity
  // from both.
  const offGrid = monotone([[0, 0], [0.3, 0.2], [0.3 + 2 / 127, 0.4], [1, 1]]);
  expect(withPointAddedNextTo(offGrid, 1)).toBe("no_room");
  const wider = monotone([[0, 0], [0.3, 0.2], [0.3 + 3 / 127, 0.4], [1, 1]]);
  const between = withPointAddedNextTo(wider, 1);
  if (typeof between === "string") throw new Error(between);
  expect(between.curve.points[2].x).toBe(40 / 127);
});

test("a key adds no point where no velocity lies free or when the curve is full", () => {
  const curve = monotone([[0, 0], [10 / 127, 0.2], [11 / 127, 0.4], [1, 1]]);
  expect(withPointAddedNextTo(curve, 1)).toBe("no_room");
  const almost = monotone(Array.from({ length: MAX_POINTS - 1 }, (_, index) => [index / (MAX_POINTS - 2), 0.5]));
  const full = withPointAddedNextTo(almost, 0);
  if (typeof full === "string") throw new Error(full);
  expect(full.curve.points.length).toBe(MAX_POINTS);
  expect(withPointAddedNextTo(full.curve, 3)).toBe("full");
});

test("a point added by a key keeps the sound of the linear and the bend shape exactly", () => {
  for (const shape of ["linear", "bend"] as const) {
    const curve: Curve = {
      shape,
      points: [{ x: 0, y: 0.1, bend: 0.7 }, { x: 0.4, y: 0.9, bend: -0.5 }, { x: 1, y: 0.3 }],
    };
    const added = withPointAddedNextTo(curve, 0);
    if (typeof added === "string") throw new Error(added);
    const before = valueFunction(curve);
    const after = valueFunction(added.curve);
    for (let step = 0; step <= 254; step++) {
      expect(Math.abs(after(step / 254) - before(step / 254))).toBeLessThan(1e-14);
    }
  }
});

test("a point added by a key lies on the curve of every shape but the B-spline", () => {
  const points: [number, number][] = [[0, 0.1], [0.3, 0.2], [0.45, 0.8], [0.7, 0.6], [1, 1]];
  for (const shape of ["monotone", "catmull_rom", "natural"] as const) {
    const curve: Curve = { shape, points: points.map(([x, y]) => ({ x, y })) };
    const added = withPointAddedNextTo(curve, 3);
    if (typeof added === "string") throw new Error(added);
    const point = added.curve.points[4];
    expect(point.y).toBeCloseTo(valueFunction(curve)(point.x), 15);
  }
  // A B-spline's new control point lies on the line between its two
  // neighbors.
  const bSpline: Curve = { shape: "b_spline", points: [{ x: 0, y: 0 }, { x: 0.5, y: 1 }, { x: 1, y: 0 }] };
  const added = withPointAddedNextTo(bSpline, 0);
  if (typeof added === "string") throw new Error(added);
  expect(added.curve.points[1]).toEqual({ x: 32 / 127, y: 64 / 127 });
});

test("a point added by a click splits the bend of its segment", () => {
  const curve: Curve = { shape: "bend", points: [{ x: 0, y: 0, bend: 0.6 }, { x: 1, y: 1 }] };
  const split = pointAdded(withPointAdded(curve, 0.3, 0.9));
  expect(split.curve.points[0].bend).toBeCloseTo(0.2049978814687217, 12);
  expect(split.curve.points[1].bend).toBeCloseTo(0.4504008506480095, 12);
  // A straight segment stays straight, with no bend written.
  const straight = pointAdded(withPointAdded(IDENTITY, 0.5, 0.5));
  expect(straight.curve.points).toEqual([{ x: 0, y: 0 }, { x: 0.5, y: 0.5 }, { x: 1, y: 1 }]);
  // Beyond the last point the new segment runs straight.
  const beyond = pointAdded(withPointAdded({ shape: "bend", points: [{ x: 0, y: 0 }, { x: 0.5, y: 1, bend: 0.4 }] }, 0.8, 0.5));
  expect(beyond.curve.points.map((point) => point.bend ?? 0)).toEqual([0, 0, 0]);
  // Before the first point too.
  const first = pointAdded(withPointAdded({ shape: "bend", points: [{ x: 0.5, y: 0, bend: 0.4 }, { x: 1, y: 1 }] }, 0.2, 0.5));
  expect(first.index).toBe(0);
  expect(first.curve.points).toEqual([{ x: 0.2, y: 0.5 }, { x: 0.5, y: 0, bend: 0.4 }, { x: 1, y: 1 }]);
});

test("a removed point merges the bends of its two segments", () => {
  const curve: Curve = {
    shape: "bend",
    points: [{ x: 0, y: 0, bend: 0.3 }, { x: 0.4, y: 0.7, bend: -0.7 }, { x: 0.7, y: 0.2, bend: 0.5 }, { x: 1, y: 1 }],
  };
  const merged = withPointRemoved(curve, 1);
  expect(merged.points.map((point) => point.x)).toEqual([0, 0.7, 1]);
  expect(merged.points[0].bend).toBeCloseTo(-0.5063291139240506, 12);
  // Without the last point, the new last one has no segment for its bend.
  expect(withPointRemoved(curve, 3).points[2]).toEqual({ x: 0.7, y: 0.2 });
  // Without the first point, the second keeps its bend.
  expect(withPointRemoved(curve, 0).points[0]).toEqual({ x: 0.4, y: 0.7, bend: -0.7 });
});

test("a point added and removed again gives the bend curve back", () => {
  const curve: Curve = { shape: "bend", points: [{ x: 0, y: 0.2, bend: -0.8 }, { x: 1, y: 0.9 }] };
  const added = withPointAddedNextTo(curve, 0);
  if (typeof added === "string") throw new Error(added);
  const removed = withPointRemoved(added.curve, added.index);
  expect(removed.points[0].bend).toBeCloseTo(-0.8, 14);
  expect(removed.points[1]).toEqual({ x: 1, y: 0.9 });
});

test("a reset puts the points of IDENTITY back and keeps the shape", () => {
  const curve: Curve = {
    shape: "bend",
    points: [{ x: 0, y: 0.1, bend: 0.5 }, { x: 0.4, y: 0.7, before: { dx: -0.1, dy: 0 }, after: null, aligned: false }, { x: 1, y: 1 }],
  };
  expect(hasIdentityPoints(curve)).toBe(false);
  const reset = withIdentityPoints(curve);
  expect(reset).toEqual({ shape: "bend", points: IDENTITY.points });
  expect(hasIdentityPoints(reset)).toBe(true);
  // Every shape runs straight through those points.
  const shapes: CurveShape[] = ["linear", "monotone", "catmull_rom", "natural", "b_spline", "bezier", "bend"];
  for (const shape of shapes) {
    const valueAt = valueFunction(withIdentityPoints({ ...curve, shape }));
    for (const x of [0.1, 0.5, 0.9]) expect(valueAt(x)).toBeCloseTo(x, 9);
  }
  // A point of the line with a bend or a handle set is no longer the line.
  expect(hasIdentityPoints({ shape: "monotone", points: [{ x: 0, y: 0, bend: 0.2 }, { x: 1, y: 1 }] })).toBe(false);
  // The reset copies the points, so that an edit of one leaves IDENTITY alone.
  expect(reset.points[0]).not.toBe(IDENTITY.points[0]);
});
