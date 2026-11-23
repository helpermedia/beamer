// Generated from the plugin's model. Do not edit: `cargo test` fails
// while this file differs from the model. `cargo xtask bundle` writes
// it, or on its own:
//
//   cargo xtask model-types midi-transform

/**
 * The tab the editor shows: notes and CCs, or the velocity curve. A
 * setting of the editor, not a parameter: a host does not automate it. It
 * is saved with the project, so the editor opens on the tab it was left
 * on.
 */
export type Tab = "notes_and_ccs" | "velocity";

/**
 * A note or a CC as it came in and as it went out, sent to the editor,
 * which lights up the notes that sound and shows the last CC. As JSON an
 * object with its `type` ("noteOn", "noteOff", "cc" or "reset") and the
 * fields in camelCase.
 */
export type Transformed =
  /**
   * A note started: its pitch in and out, `None` when it was filtered
   * out. Velocities from 0.0 to 1.0.
   */
  | {
      type: "noteOn";
      channel: number;
      pitch: number;
      outPitch: number | null;
      velocity: number;
      outVelocity: number;
    }
  /** The note on `pitch` ended, by its incoming pitch. */
  | { type: "noteOff"; channel: number; pitch: number }
  /** A CC in and out. Values from 0.0 to 1.0. */
  | {
      type: "cc";
      channel: number;
      controller: number;
      value: number;
      outController: number;
      outValue: number;
    }
  /** The host reset the plugin: no note sounds any more. */
  | { type: "reset" };

/**
 * A curve through points, from 0.0 to 1.0 in and out.
 * At least two points, sorted by x and none at the same x.
 */
export interface Curve {
  shape: CurveShape;
  points: CurvePoint[];
}

/** How a `Curve` runs between its points. */
export type CurveShape =
  /** Straight lines from point to point. */
  | "linear"
  /** Smooth through every point without overshooting them: a monotone cubic. */
  | "monotone"
  /**
   * Smooth through every point with the slope of its two neighbors: a
   * Catmull-Rom spline. Can overshoot and turn between two points.
   */
  | "catmull_rom"
  /**
   * Smooth through every point with no bend at the two ends: a natural
   * cubic spline. Can overshoot and turn between two points.
   */
  | "natural"
  /**
   * Through the first and the last point, drawn toward the others as
   * control points: a clamped uniform B-spline.
   */
  | "b_spline"
  /** Through every point with the Bezier handles of the points. */
  | "bezier"
  /** An exponential bow per segment, as the bend of its first point says. */
  | "bend";

/** A point of a `Curve`, both coordinates from 0.0 to 1.0. */
export interface CurvePoint {
  /** The value that goes in. */
  x: number;
  /** The value that comes out. */
  y: number;
  /**
   * The bend of the segment after the point, from -0.98 to 0.98. 0.0
   * runs straight, a positive bend starts fast. The last point has no
   * segment after it and ignores it.
   */
  bend?: number;
  /** The Bezier handle before the point, null for an automatic handle. */
  before?: CurveHandle | null;
  /** The Bezier handle after the point, null for an automatic handle. */
  after?: CurveHandle | null;
  /**
   * Whether the two handles keep opposite directions when one of them
   * moves. True when left out.
   */
  aligned?: boolean;
}

/** A Bezier handle of a `CurvePoint`, as an offset from the point. */
export interface CurveHandle {
  /** The offset by x. */
  dx: number;
  /** The offset by y. */
  dy: number;
}

declare module "@helpermedia/beamer-api" {
  interface ModelTypes {
    parameters:
      | "bypass"
      | "note/enabled"
      | "note/mode"
      | "note/transpose"
      | "note/input"
      | "note/output"
      | "velocity/enabled"
      | "cc/enabled"
      | "cc/mode"
      | "cc/input"
      | "cc/output"
      | "cc/scale";
    state: {
      tab: Tab;
      "velocity/curve": Curve;
    };
    values: {
      pressed: number;
    };
    streams: {
      transformed: Transformed;
    };
    events: {};
  }
}
