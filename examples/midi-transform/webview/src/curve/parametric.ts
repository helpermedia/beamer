// The shapes whose spans are parametric cubics, x(t) and y(t): B-spline
// and Bezier, as parametric.rs in beamer-core's curve module, with the same
// operations in the same order, so that both agree to 1e-12. Also the
// edits of the Bezier handles: moving one (the other one turning along
// while the two are aligned), making one automatic again and keeping the
// curve when a point is added.

import type { Curve, CurveHandle, CurvePoint } from "../model-types";
import { monotoneSlopes } from "./hermite";

// How many times the solver halves t for a value: `PARAMETRIC_STEPS` in
// parametric.rs, so that both agree to 1e-12.
export const PARAMETRIC_STEPS = 48;

// The coefficients of a polynomial of at most the third degree, from the
// constant one up.
type Cubic = [number, number, number, number];

// A span of a parametric curve: x and y as cubics of t from 0 to 1.
export type Span = { x: Cubic; y: Cubic };

// One of the two Bezier handles of a point.
export type HandleSide = "before" | "after";

// The effective handles of a point: what the curve plays with, null where
// the point has no segment on that side.
export type EffectiveHandles = { before: CurveHandle | null; after: CurveHandle | null };

// The span of the cubic Bezier from `start` through the control points
// `first` and `second` to `end`.
function bezierSpan(start: CurvePoint, first: CurvePoint, second: CurvePoint, end: CurvePoint): Span {
  const coefficients = (p0: number, p1: number, p2: number, p3: number): Cubic => [
    p0,
    3 * (p1 - p0),
    3 * (p0 - 2 * p1 + p2),
    p3 - p0 + 3 * (p1 - p2),
  ];
  return {
    x: coefficients(start.x, first.x, second.x, end.x),
    y: coefficients(start.y, first.y, second.y, end.y),
  };
}

// The value of `cubic` at `t`, by Horner's rule.
function cubicAt(cubic: Cubic, t: number): number {
  return ((cubic[3] * t + cubic[2]) * t + cubic[1]) * t + cubic[0];
}

// The t at which the x of `span` reaches `x`: t halved `PARAMETRIC_STEPS`
// times, as `value_at()` in parametric.rs.
function solveT(span: Span, x: number): number {
  let low = 0;
  let high = 1;
  for (let step = 0; step < PARAMETRIC_STEPS; step++) {
    const middle = 0.5 * (low + high);
    if (cubicAt(span.x, middle) < x) low = middle;
    else high = middle;
  }
  return 0.5 * (low + high);
}

// The curve made of `spans` as a function of x, for x between the first
// and the last point: the span whose x starts at or before `x`, solved for
// t.
export function parametricValue(spans: Span[]): (x: number) => number {
  return (x) => {
    let index = 0;
    while (index < spans.length - 1 && spans[index + 1].x[0] <= x) index++;
    const span = spans[index];
    return cubicAt(span.y, solveT(span, x));
  };
}

// The spans of the clamped uniform B-spline with `points` as its control
// points, of degree `min(3, n - 1)`, as `b_spline_spans()` in
// parametric.rs: the basis functions over each span from the recursion of
// Cox and de Boor, with the knots counted in spans.
export function bSplineSpans(points: CurvePoint[]): Span[] {
  const count = points.length;
  const degree = Math.min(count - 1, 3);
  const spanCount = count - degree;
  const knot = (index: number) => Math.min(Math.max(index - degree, 0), spanCount);
  const zero = (): Cubic => [0, 0, 0, 0];

  const spans: Span[] = [];
  for (let span = 0; span < spanCount; span++) {
    // `basis[j]` is the basis function of control point `span + j` at the
    // degree reached so far.
    let basis: Cubic[] = [zero(), zero(), zero(), zero()];
    basis[degree] = [1, 0, 0, 0];
    for (let level = 1; level <= degree; level++) {
      const next: Cubic[] = [zero(), zero(), zero(), zero()];
      for (let j = degree - level; j <= degree; j++) {
        const index = span + j;
        // The part that rises from knot `index`.
        if (j > degree - level) {
          const width = knot(index + level) - knot(index);
          if (width > 0) addTimesLinear(next[j], basis[j], span - knot(index), 1, width);
        }
        // The part that falls to knot `index + level + 1`.
        if (j < degree) {
          const width = knot(index + level + 1) - knot(index + 1);
          if (width > 0) addTimesLinear(next[j], basis[j + 1], knot(index + level + 1) - span, -1, width);
        }
      }
      basis = next;
    }

    const x = zero();
    const y = zero();
    for (let j = 0; j <= degree; j++) {
      const point = points[span + j];
      for (let power = 0; power < 4; power++) {
        x[power] += basis[j][power] * point.x;
        y[power] += basis[j][power] * point.y;
      }
    }
    spans.push({ x, y });
  }
  return spans;
}

// Adds `polynomial` times `(constant + slope * t) / width` to `sum`.
function addTimesLinear(sum: Cubic, polynomial: Cubic, constant: number, slope: number, width: number): void {
  for (let power = 0; power < 4; power++) {
    const lower = power > 0 ? polynomial[power - 1] : 0;
    sum[power] += (constant * polynomial[power] + slope * lower) / width;
  }
}

// The automatic handle of point `index` on `side`: along the monotone
// slope at the point, a third of the segment on that side long by x.
function automaticHandle(points: CurvePoint[], slopes: number[], index: number, side: HandleSide): CurveHandle {
  if (side === "after") {
    const width = points[index + 1].x - points[index].x;
    return { dx: width / 3, dy: (slopes[index] * width) / 3 };
  }
  const width = points[index].x - points[index - 1].x;
  return { dx: -width / 3, dy: (-slopes[index] * width) / 3 };
}

// What `handle` of `point` does in a segment `width` wide, as
// `effective_handle()` in parametric.rs: scaled along its direction so that
// its x stays within the segment and its y within 0 to 1.
function effectiveHandle(point: CurvePoint, handle: CurveHandle, width: number): CurveHandle {
  let scale = 1;
  if (handle.dx !== 0) scale = Math.min(scale, width / Math.abs(handle.dx));
  if (handle.dy > 0) scale = Math.min(scale, (1 - point.y) / handle.dy);
  else if (handle.dy < 0) scale = Math.min(scale, point.y / -handle.dy);
  return { dx: handle.dx * scale, dy: handle.dy * scale };
}

// The handles the Bezier curve through `points` plays with: each stored
// handle or, where none is stored, the automatic one, scaled to fit its
// segment. The editor draws these, so that what shows is what plays.
export function effectiveHandles(points: CurvePoint[]): EffectiveHandles[] {
  const slopes = monotoneSlopes(points);
  const last = points.length - 1;
  return points.map((point, index) => ({
    before:
      index > 0
        ? effectiveHandle(
            point,
            point.before ?? automaticHandle(points, slopes, index, "before"),
            point.x - points[index - 1].x,
          )
        : null,
    after:
      index < last
        ? effectiveHandle(
            point,
            point.after ?? automaticHandle(points, slopes, index, "after"),
            points[index + 1].x - point.x,
          )
        : null,
  }));
}

// The spans of the Bezier curve through `points`, one per segment, as
// `bezier_spans()` in parametric.rs.
export function bezierSpans(points: CurvePoint[]): Span[] {
  const handles = effectiveHandles(points);
  const spans: Span[] = [];
  for (let index = 0; index < points.length - 1; index++) {
    const start = points[index];
    const end = points[index + 1];
    const after = handles[index].after as CurveHandle;
    const before = handles[index + 1].before as CurveHandle;
    spans.push(
      bezierSpan(start, { x: start.x + after.dx, y: start.y + after.dy }, { x: end.x + before.dx, y: end.y + before.dy }, end),
    );
  }
  return spans;
}

// `value` with a negative zero made positive, so that a handle straight up
// or down reads the same however it came about.
const unsigned = (value: number) => value + 0;

// The handle at the offset `dx` and `dy` turned to point the way `side`
// needs: before a point to the left, after it to the right.
function handleOn(side: HandleSide, dx: number, dy: number): CurveHandle {
  return { dx: unsigned(side === "before" ? Math.min(0, dx) : Math.max(0, dx)), dy: unsigned(dy) };
}

const otherSide = (side: HandleSide): HandleSide => (side === "before" ? "after" : "before");

// The curve with handle `side` of point `index` at the offset `dx` and `dy`
// from the point, stored as given but for its direction (a handle before a
// point points left, one after it right). While the point's handles are
// aligned, the other one turns to point the opposite way and keeps its own
// length; it is then stored too. `alone` moves the handle by itself and
// breaks the alignment.
export function withHandleMoved(
  curve: Curve,
  index: number,
  side: HandleSide,
  dx: number,
  dy: number,
  alone = false,
): Curve {
  const points = curve.points.slice();
  const point = points[index];
  const handle = handleOn(side, dx, dy);
  if (alone) {
    points[index] = { ...point, [side]: handle, aligned: false };
    return { ...curve, points };
  }

  const moved: CurvePoint = { ...point, [side]: handle };
  const other = otherSide(side);
  const otherHasSegment = other === "before" ? index > 0 : index < points.length - 1;
  const length = Math.hypot(handle.dx, handle.dy);
  if ((point.aligned ?? true) && otherHasSegment && length > 0) {
    const current = point[other] ?? automaticHandle(curve.points, monotoneSlopes(curve.points), index, other);
    const otherLength = Math.hypot(current.dx, current.dy);
    moved[other] = handleOn(other, (-handle.dx / length) * otherLength, (-handle.dy / length) * otherLength);
  }
  points[index] = moved;
  return { ...curve, points };
}

// The curve with handle `side` of point `index` automatic again. When both
// handles of the point are automatic, they are aligned again too.
export function withHandleReset(curve: Curve, index: number, side: HandleSide): Curve {
  const points = curve.points.slice();
  const point: CurvePoint = { ...points[index] };
  delete point[side];
  if (point[otherSide(side)] == null) delete point.aligned;
  points[index] = point;
  return { ...curve, points };
}

// The point between `a` and `b` at the share `t` of the way.
const between = (a: CurvePoint, b: CurvePoint, t: number): CurvePoint => ({
  x: a.x + (b.x - a.x) * t,
  y: a.y + (b.y - a.y) * t,
});

// `added` (the points of a Bezier curve with a point put in after point
// `left`) with the handles that keep the curve of `points` as it was. The
// segment is split at the t of the new point's x (de Casteljau): the new
// point gets the handles of the split, its two neighbors the facing
// handles of it. An automatic handle elsewhere that would change with the
// new point (it follows the slopes of the points around it) keeps what it
// was and is stored.
//
// The curve stays exactly as it was unless a handle of the split reaches
// past its part of the segment, which only happens when both handles of
// the segment reach over most of it. The rule that keeps handles within
// their segments then shortens it: the curve changes near the new point,
// by several velocities when both handles reach over nearly all of it.
export function withBezierKept(points: CurvePoint[], added: CurvePoint[], left: number): CurvePoint[] {
  const handles = effectiveHandles(points);
  const start = points[left];
  const end = points[left + 1];
  const startAfter = handles[left].after as CurveHandle;
  const endBefore = handles[left + 1].before as CurveHandle;
  const first = { x: start.x + startAfter.dx, y: start.y + startAfter.dy };
  const second = { x: end.x + endBefore.dx, y: end.y + endBefore.dy };
  const t = solveT(bezierSpan(start, first, second, end), added[left + 1].x);

  const startSide = between(start, first, t);
  const middle = between(first, second, t);
  const endSide = between(second, end, t);
  const beforeSplit = between(startSide, middle, t);
  const afterSplit = between(middle, endSide, t);
  const split = between(beforeSplit, afterSplit, t);

  const kept = added.slice();
  kept[left] = { ...kept[left], after: handleOn("after", startSide.x - start.x, startSide.y - start.y) };
  kept[left + 1] = {
    ...kept[left + 1],
    before: handleOn("before", beforeSplit.x - split.x, beforeSplit.y - split.y),
    after: handleOn("after", afterSplit.x - split.x, afterSplit.y - split.y),
  };
  kept[left + 2] = { ...kept[left + 2], before: handleOn("before", endSide.x - end.x, endSide.y - end.y) };

  const keptHandles = effectiveHandles(kept);
  points.forEach((point, index) => {
    const keptIndex = index <= left ? index : index + 1;
    for (const side of ["before", "after"] as const) {
      const was = handles[index][side];
      const now = keptHandles[keptIndex][side];
      const facing = (index === left && side === "after") || (index === left + 1 && side === "before");
      if (point[side] != null || facing || was === null || now === null) continue;
      if (was.dx !== now.dx || was.dy !== now.dy) kept[keptIndex] = { ...kept[keptIndex], [side]: was };
    }
  });
  return kept;
}
