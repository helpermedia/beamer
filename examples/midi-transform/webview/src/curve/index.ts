// The velocity curve as beamer-core's `Curve` computes it, in TypeScript,
// so that the editor draws the curve the processor plays. Where the curve
// lowers a note below velocity 1 of 127, the processor sends 1. Also the
// edits of the editor, which keep the points as the processor accepts
// them: sorted by x and at least `MIN_GAP` apart (wider than the
// processor's `Curve::MIN_POINT_DISTANCE`), at least two, all from 0 to 1.
//
// The evaluators have a file each, as in beamer-core's curve module:
// hermite.ts (monotone, Catmull-Rom, natural), parametric.ts (B-spline,
// Bezier) and bend.ts.

import type { Curve, CurvePoint } from "../model-types";
import { bendExponent, bendValue, MAX_BEND, mergeBends, splitBend } from "./bend";
import { catmullRomSlopes, hermiteValue, monotoneSlopes, naturalSlopes } from "./hermite";
import { bSplineSpans, bezierSpans, parametricValue, withBezierKept } from "./parametric";

export { bendMiddle, bendThrough, MAX_BEND } from "./bend";
export { effectiveHandles, withHandleMoved, withHandleReset } from "./parametric";
export type { EffectiveHandles, HandleSide } from "./parametric";

// The most points the editor places.
export const MAX_POINTS = 12;

// The steps of a 7-bit velocity from 0 to 1: the grid a point added from
// the keyboard snaps to by x.
const VELOCITY_STEPS = 127;

// The closest two points come by x: one step of a 7-bit velocity.
export const MIN_GAP = 1 / VELOCITY_STEPS;

// How far, in steps of the velocity grid, an x may miss a step and still
// count as on it: far less than a step, far more than rounding, which
// makes `101 / 127 - 100 / 127` fall short of `1 / 127`.
const GRID_TOLERANCE = 1e-6;

// The straight line that leaves every velocity as it is: the curve the
// plugin starts with.
export const IDENTITY: Curve = {
  shape: "monotone",
  points: [
    { x: 0, y: 0 },
    { x: 1, y: 1 },
  ],
};

// Whether `curve` has the points of `IDENTITY`, with nothing set on them:
// whatever its shape, it then leaves every velocity as it is.
export function hasIdentityPoints(curve: Curve): boolean {
  return JSON.stringify(curve.points) === JSON.stringify(IDENTITY.points);
}

// The curve with the points of `IDENTITY`, its shape kept: what Reset
// Curve leaves.
export function withIdentityPoints(curve: Curve): Curve {
  return { ...curve, points: IDENTITY.points.map((point) => ({ ...point })) };
}

const clamp01 = (value: number) => Math.min(1, Math.max(0, value));

// How a curve runs within the segment from point `left` to the next one,
// at `t` from 0 to 1 across it.
type SegmentValue = (left: number, t: number) => number;

// How a curve runs at `x` between its first and its last point.
type ValueBetween = (x: number) => number;

// The curve between `points` from how it runs within each segment.
function bySegment(points: CurvePoint[], segmentValue: SegmentValue): ValueBetween {
  return (x) => {
    let right = 1;
    while (points[right].x <= x) right++;
    const left = right - 1;
    return segmentValue(left, (x - points[left].x) / (points[right].x - points[left].x));
  };
}

// What computes the curve between its first and its last point, as
// `Curve::new()` chooses it for the shape.
function valueBetween(curve: Curve): ValueBetween {
  const points = curve.points;
  switch (curve.shape) {
    case "linear":
      return bySegment(points, (left, t) => points[left].y + t * (points[left + 1].y - points[left].y));
    case "monotone": {
      const slopes = monotoneSlopes(points);
      return bySegment(points, (left, t) =>
        hermiteValue(points[left], points[left + 1], slopes[left], slopes[left + 1], t),
      );
    }
    case "catmull_rom": {
      const slopes = catmullRomSlopes(points);
      return bySegment(points, (left, t) =>
        hermiteValue(points[left], points[left + 1], slopes[left], slopes[left + 1], t),
      );
    }
    case "natural": {
      const slopes = naturalSlopes(points);
      return bySegment(points, (left, t) =>
        hermiteValue(points[left], points[left + 1], slopes[left], slopes[left + 1], t),
      );
    }
    case "bend": {
      const exponents = points.slice(0, -1).map((point) => bendExponent(point.bend ?? 0));
      return bySegment(points, (left, t) => bendValue(points[left], points[left + 1], exponents[left], t));
    }
    // The parametric spans do not need to start at the points: a B-spline
    // runs through its first and last point only.
    case "b_spline":
      return parametricValue(bSplineSpans(points));
    case "bezier":
      return parametricValue(bezierSpans(points));
  }
}

// The curve as a function from in to out, as `Curve::value_at()`: before
// the first point it holds that point's value, after the last one too.
export function valueFunction(curve: Curve): (x: number) => number {
  const points = curve.points;
  const valueAt = valueBetween(curve);
  const first = points[0];
  const last = points[points.length - 1];
  return (x) => {
    if (Number.isNaN(x) || x <= first.x) return first.y;
    if (x >= last.x) return last.y;
    // The output stays from 0 to 1, also for the shapes that can
    // overshoot their points.
    return clamp01(valueAt(x));
  };
}

// The curve from 0 to 1 as points to draw: `steps` evenly spaced plus
// every point of the curve, so that the corners of the linear shape stay
// sharp.
export function sampleCurve(curve: Curve, steps: number): CurvePoint[] {
  const valueAt = valueFunction(curve);
  const xs = new Set<number>();
  for (let step = 0; step <= steps; step++) xs.add(step / steps);
  for (const point of curve.points) xs.add(point.x);
  return [...xs].sort((a, b) => a - b).map((x) => ({ x, y: valueAt(x) }));
}

// Where point `index` may go by x: within 0 to 1 and between its
// neighbors, with `MIN_GAP` to each.
function xRange(points: CurvePoint[], index: number): [number, number] {
  const low = index > 0 ? points[index - 1].x + MIN_GAP : 0;
  const high = index < points.length - 1 ? points[index + 1].x - MIN_GAP : 1;
  return [low, high];
}

// The curve with point `index` moved as close to `x` and `y` as it may go.
// The point keeps its bend and its handles. A point that lies closer to a
// neighbor than `MIN_GAP` (in a curve the editor did not make) may stay
// where it is by x, so that it can still move by y.
export function withPointMoved(curve: Curve, index: number, x: number, y: number): Curve {
  const [low, high] = xRange(curve.points, index);
  const current = curve.points[index];
  const points = curve.points.slice();
  points[index] = {
    ...current,
    x: Math.min(Math.max(high, current.x), Math.max(Math.min(low, current.x), x)),
    y: clamp01(y),
  };
  return { ...curve, points };
}

// A point the editor added: the curve with it and the index it got.
export type PointAdded = { curve: Curve; index: number };

// Why the editor adds no point: the curve has `MAX_POINTS` already
// ("full"), or no step of the velocity grid lies at least `MIN_GAP` from
// both points the new one would go between ("no_room").
export type AddRefusal = "full" | "no_room";

// The point with `bend` for the segment after it, leaving the field out for
// a straight segment, as the processor's JSON does.
function withBend(point: CurvePoint, bend: number): CurvePoint {
  const { bend: _straight, ...rest } = point;
  return bend === 0 ? rest : { ...rest, bend };
}

// The curve with the segment after point `index` bent by `bend`, kept
// within `MAX_BEND`: 0 straightens it.
export function withSegmentBend(curve: Curve, index: number, bend: number): Curve {
  const points = curve.points.slice();
  points[index] = withBend(points[index], Math.min(MAX_BEND, Math.max(-MAX_BEND, bend)));
  return { ...curve, points };
}

// The points with `point` put in after point `left`, within the segment
// that starts there (or before the first point for -1, after the last one
// for the last index). The bend of the segment is split where the point
// lies by x, so that a bend curve keeps its bows (exactly, for a point on
// the curve). A new segment beyond an end point runs straight.
function pointsWithPointIn(points: CurvePoint[], left: number, point: CurvePoint): CurvePoint[] {
  if (left < 0) return [point, ...points];
  const before = points.slice(0, left);
  const start = points[left];
  if (left === points.length - 1) return [...before, withBend(start, 0), point];
  const after = points.slice(left + 1);
  const share = (point.x - start.x) / (after[0].x - start.x);
  const [leftBend, rightBend] = splitBend(start.bend ?? 0, share);
  return [...before, withBend(start, leftBend), withBend(point, rightBend), ...after];
}

// The curve with a point at `x` and `y` plus the index the point got, as a
// double click places it. Refused when the curve has `MAX_POINTS` already
// or when the point would come closer than `MIN_GAP` to another one by x.
export function withPointAdded(curve: Curve, x: number, y: number): PointAdded | AddRefusal {
  if (curve.points.length >= MAX_POINTS) return "full";
  const point = { x: clamp01(x), y: clamp01(y) };
  const tolerance = GRID_TOLERANCE / VELOCITY_STEPS;
  if (curve.points.some((other) => Math.abs(other.x - point.x) < MIN_GAP - tolerance)) return "no_room";
  const right = curve.points.findIndex((other) => other.x > point.x);
  const index = right < 0 ? curve.points.length : right;
  return { curve: { ...curve, points: pointsWithPointIn(curve.points, index - 1, point) }, index };
}

// The curve with a point added next to point `index`, as a key adds it:
// midway to its right neighbor (to its left one for the last point),
// snapped to the velocity grid by x and on the curve by y, so that the
// curve keeps its sound. That holds exactly for the linear and the bend
// shape. The Bezier shape keeps it too unless both handles of the segment
// reach over most of it (see `withBezierKept()`). The monotone, Catmull-Rom
// and natural slopes around the new point change a little. A B-spline gets
// the new control point on the line between its two neighbors.
export function withPointAddedNextTo(curve: Curve, index: number): PointAdded | AddRefusal {
  const points = curve.points;
  if (points.length >= MAX_POINTS) return "full";
  const left = index < points.length - 1 ? index : index - 1;
  const start = points[left];
  const end = points[left + 1];

  // The steps at least `MIN_GAP` from both points; of those the one nearest
  // the middle.
  const lowStep = Math.ceil(start.x * VELOCITY_STEPS + 1 - GRID_TOLERANCE);
  const highStep = Math.floor(end.x * VELOCITY_STEPS - 1 + GRID_TOLERANCE);
  if (lowStep > highStep) return "no_room";
  const middleStep = Math.round(((start.x + end.x) / 2) * VELOCITY_STEPS);
  const x = Math.min(highStep, Math.max(lowStep, middleStep)) / VELOCITY_STEPS;

  const share = (x - start.x) / (end.x - start.x);
  const y = curve.shape === "b_spline" ? start.y + share * (end.y - start.y) : valueFunction(curve)(x);
  const added = pointsWithPointIn(points, left, { x, y });
  // A Bezier curve keeps its sound with a de Casteljau split, which sets
  // the handles of the new point and of its neighbors.
  const kept = curve.shape === "bezier" ? withBezierKept(points, added, left) : added;
  return { curve: { ...curve, points: kept }, index: left + 1 };
}

// The curve without point `index`. A curve of two points keeps them. The
// two segments beside a point between others become one with their bends
// merged; when the last point goes, the new last point drops the bend it
// no longer has a segment for.
export function withPointRemoved(curve: Curve, index: number): Curve {
  const points = curve.points;
  if (points.length <= 2) return curve;
  if (index === 0) return { ...curve, points: points.slice(1) };
  const before = points.slice(0, index - 1);
  const after = points.slice(index + 1);
  const previous = points[index - 1];
  const bend = index === points.length - 1 ? 0 : mergeBends(previous.bend ?? 0, points[index].bend ?? 0);
  return { ...curve, points: [...before, withBend(previous, bend), ...after] };
}
