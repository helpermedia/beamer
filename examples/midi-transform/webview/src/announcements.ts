// What the velocity curve's live region says when a point is added or
// removed, or when an add or a remove is refused. Moves are not spoken
// here: each point's slider says its values itself.

import { MAX_POINTS } from "./curve";
import type { AddRefusal } from "./curve";
import type { CurvePoint } from "./model-types";

// A value from 0 to 1 as a velocity from 0 to 127.
const velocity = (value: number) => Math.round(value * 127);

// A point added at `index` of `count`, with its values in and out.
export function addedText(point: CurvePoint, index: number, count: number): string {
  return `Added point ${index + 1} of ${count}, in ${velocity(point.x)}, out ${velocity(point.y)}`;
}

// Point `index` removed, with the count of points left.
export function removedText(index: number, left: number): string {
  return `Removed point ${index + 1}, ${left} points left`;
}

// Why no point was added.
export function addRefusedText(refusal: AddRefusal): string {
  return refusal === "full" ? `No more than ${MAX_POINTS} points` : "No room for a point here";
}

// Why no point was removed: the curve has only its two left.
export const REMOVE_REFUSED_TEXT = "The curve keeps at least two points";
