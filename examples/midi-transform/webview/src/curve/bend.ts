// The bend shape: an exponential bow per segment, as the bend of the
// segment's first point says, as bend.rs in beamer-core's curve module.
// Also the rules that keep a bow when a segment is split in two or two are
// merged into one.

import type { CurvePoint } from "../model-types";

// The largest bend of a segment, either way: `Curve::MAX_BEND`. The editor
// keeps a bend within it.
export const MAX_BEND = 0.98;

// The exponent of a segment with `bend`: `-4 atanh(bend)`, as `exponent()`
// in bend.rs.
export function bendExponent(bend: number): number {
  return -4 * Math.atanh(bend);
}

// The bend of a segment with `exponent`, the inverse of `bendExponent()`,
// kept within `MAX_BEND`.
export function bendOfExponent(exponent: number): number {
  return Math.min(MAX_BEND, Math.max(-MAX_BEND, -Math.tanh(exponent / 4)));
}

// The value at `t`, from 0 to 1 across the segment from `start` to `end`,
// of the bow with `exponent`, as `value_at()` in bend.rs. `Math.expm1`
// keeps its accuracy for small exponents, where the plain form loses it.
// An exponent below `Number.EPSILON` runs straight: its bow differs from
// the line by less than rounding, while the ratio would lose its precision
// once `exponent * t` is subnormal.
export function bendValue(start: CurvePoint, end: CurvePoint, exponent: number, t: number): number {
  const share = Math.abs(exponent) < Number.EPSILON ? t : Math.expm1(exponent * t) / Math.expm1(exponent);
  return start.y + (end.y - start.y) * share;
}

// The bends of the two parts of a segment with `bend`, split at the share
// `share` of its width, so that the curve stays exactly as it was: the
// left part takes the exponent times `share`, the right part the rest.
export function splitBend(bend: number, share: number): [number, number] {
  const whole = bendExponent(bend);
  return [bendOfExponent(whole * share), bendOfExponent(whole * (1 - share))];
}

// The bend of the segment that two segments with the bends `left` and
// `right` become when the point between them goes: the sum of their
// exponents, the inverse of `splitBend()`, kept within `MAX_BEND`. A
// straight segment leaves the other bend exactly as it was.
export function mergeBends(left: number, right: number): number {
  if (left === 0) return right;
  if (right === 0) return left;
  return bendOfExponent(bendExponent(left) + bendExponent(right));
}

// Where a segment from `start` to `end` with `bend` runs through its
// middle by x: at the share `(1 + bend) / 2` of the way from `start` to
// `end` by y. The editor draws the segment's bend handle there.
export function bendMiddle(start: CurvePoint, end: CurvePoint, bend: number): CurvePoint {
  return { x: (start.x + end.x) / 2, y: start.y + ((end.y - start.y) * (1 + bend)) / 2 };
}

// The bend that makes a segment from `start` to `end` run through its
// middle by x at the height `y`, the inverse of `bendMiddle()`, kept within
// `MAX_BEND`. A flat segment runs straight.
export function bendThrough(start: CurvePoint, end: CurvePoint, y: number): number {
  const height = end.y - start.y;
  if (height === 0) return 0;
  const bend = (2 * (y - start.y)) / height - 1;
  return Math.min(MAX_BEND, Math.max(-MAX_BEND, bend));
}
