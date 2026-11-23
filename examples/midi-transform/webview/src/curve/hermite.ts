// The shapes that run through every point with a slope at each: monotone,
// Catmull-Rom and natural, as hermite.rs in beamer-core's curve module.
// They share the cubic Hermite spline between two points and differ only
// in their slopes.

import type { CurvePoint } from "../model-types";

// The value at `t`, from 0 to 1 across the segment from `start` to `end`,
// of the cubic Hermite spline with `startSlope` and `endSlope` at the two
// points.
export function hermiteValue(start: CurvePoint, end: CurvePoint, startSlope: number, endSlope: number, t: number): number {
  const width = end.x - start.x;
  const t2 = t * t;
  const t3 = t2 * t;
  return (
    (2 * t3 - 3 * t2 + 1) * start.y +
    (t3 - 2 * t2 + t) * width * startSlope +
    (-2 * t3 + 3 * t2) * end.y +
    (t3 - t2) * width * endSlope
  );
}

// The slope at each point for the monotone shape: a monotone cubic after
// Fritsch and Carlson, as `monotone_slopes()` in hermite.rs.
export function monotoneSlopes(points: CurvePoint[]): number[] {
  const count = points.length;
  const widths: number[] = [];
  const secants: number[] = [];
  for (let index = 0; index < count - 1; index++) {
    const width = points[index + 1].x - points[index].x;
    widths.push(width);
    secants.push((points[index + 1].y - points[index].y) / width);
  }
  if (count === 2) return [secants[0], secants[0]];

  const slopes = new Array<number>(count).fill(0);
  for (let index = 1; index < count - 1; index++) {
    const before = secants[index - 1];
    const after = secants[index];
    if (before * after > 0) {
      const h0 = widths[index - 1];
      const h1 = widths[index];
      const w1 = 2 * h1 + h0;
      const w2 = h1 + 2 * h0;
      slopes[index] = (w1 + w2) / (w1 / before + w2 / after);
    }
  }
  slopes[0] = endSlope(widths[0], widths[1], secants[0], secants[1]);
  slopes[count - 1] = endSlope(widths[count - 2], widths[count - 3], secants[count - 2], secants[count - 3]);
  return slopes;
}

// The slope at an end point from the end segment and the one next to it.
function endSlope(h0: number, h1: number, d0: number, d1: number): number {
  const slope = ((2 * h0 + h1) * d0 - h0 * d1) / (h0 + h1);
  if (slope * d0 <= 0) return 0;
  if (d0 * d1 <= 0 && Math.abs(slope) > 3 * Math.abs(d0)) return 3 * d0;
  return slope;
}

// The slope at each point for the Catmull-Rom shape: the slope of the line
// through its two neighbors, at an end the slope of the end segment, as
// `catmull_rom_slopes()` in hermite.rs.
export function catmullRomSlopes(points: CurvePoint[]): number[] {
  const last = points.length - 1;
  return points.map((_, index) => {
    const left = Math.max(index - 1, 0);
    const right = Math.min(index + 1, last);
    return (points[right].y - points[left].y) / (points[right].x - points[left].x);
  });
}

// The slope at each point for the natural shape: a natural cubic spline,
// with no second derivative at the two ends, as `natural_slopes()` in
// hermite.rs. Solves the same tridiagonal system in the same order, so
// that both agree.
export function naturalSlopes(points: CurvePoint[]): number[] {
  const count = points.length;
  const widths: number[] = [];
  const secants: number[] = [];
  for (let index = 0; index < count - 1; index++) {
    const width = points[index + 1].x - points[index].x;
    widths.push(width);
    secants.push((points[index + 1].y - points[index].y) / width);
  }

  // Row `index` of the system as lower, diagonal, upper and right side.
  const row = (index: number): [number, number, number, number] => {
    if (index === 0) return [0, 2, 1, 3 * secants[0]];
    if (index === count - 1) return [1, 2, 0, 3 * secants[count - 2]];
    const h0 = widths[index - 1];
    const h1 = widths[index];
    return [h1, 2 * (h0 + h1), h0, 3 * (h1 * secants[index - 1] + h0 * secants[index])];
  };

  // Forward: each row loses its slope before it.
  const uppers = new Array<number>(count).fill(0);
  const rights = new Array<number>(count).fill(0);
  for (let index = 0; index < count; index++) {
    const [lower, diagonal, upper, right] = row(index);
    const upperBefore = index === 0 ? 0 : uppers[index - 1];
    const rightBefore = index === 0 ? 0 : rights[index - 1];
    const pivot = diagonal - lower * upperBefore;
    uppers[index] = upper / pivot;
    rights[index] = (right - lower * rightBefore) / pivot;
  }

  // Back: from the last slope to the first.
  const slopes = rights;
  for (let index = count - 2; index >= 0; index--) {
    slopes[index] -= uppers[index] * slopes[index + 1];
  }
  return slopes;
}
