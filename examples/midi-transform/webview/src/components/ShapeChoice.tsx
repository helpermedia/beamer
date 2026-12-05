import { useId } from "react";
import { Select } from "@helpermedia/beamer-react";
import { sampleCurve } from "../curve";
import type { Curve, CurvePoint, CurveShape } from "../model-types";

// The shapes in the order of the list, each with the points its icon
// draws: ones that show what sets the shape apart.
const SHAPES: { id: CurveShape; label: string; points: CurvePoint[] }[] = [
  // Corners.
  {
    id: "linear",
    label: "Linear",
    points: [
      { x: 0, y: 0.1 },
      { x: 0.34, y: 0.72 },
      { x: 0.62, y: 0.38 },
      { x: 1, y: 0.92 },
    ],
  },
  // A step that stays between its points: flat, a steep rise, flat again.
  {
    id: "monotone",
    label: "Monotone",
    points: [
      { x: 0, y: 0.18 },
      { x: 0.44, y: 0.18 },
      { x: 0.56, y: 0.82 },
      { x: 1, y: 0.82 },
    ],
  },
  // A hill that rises above its two top points.
  {
    id: "catmull_rom",
    label: "Catmull-Rom",
    points: [
      { x: 0, y: 0.1 },
      { x: 0.3, y: 0.7 },
      { x: 0.7, y: 0.7 },
      { x: 1, y: 0.1 },
    ],
  },
  // A wave that swings on past its points.
  {
    id: "natural",
    label: "Natural",
    points: [
      { x: 0, y: 0.5 },
      { x: 0.3, y: 0.2 },
      { x: 0.62, y: 0.82 },
      { x: 1, y: 0.5 },
    ],
  },
  // Points that pull the curve without lying on it.
  {
    id: "b_spline",
    label: "B-spline",
    points: [
      { x: 0, y: 0.1 },
      { x: 0.3, y: 0.95 },
      { x: 0.7, y: 0.05 },
      { x: 1, y: 0.9 },
    ],
  },
  // Two points with a handle each.
  {
    id: "bezier",
    label: "Bezier",
    points: [
      { x: 0, y: 0.1, after: { dx: 0.55, dy: 0 } },
      { x: 1, y: 0.9, before: { dx: -0.55, dy: 0 } },
    ],
  },
  // One bowed segment.
  {
    id: "bend",
    label: "Bend",
    points: [
      { x: 0, y: 0.1, bend: 0.75 },
      { x: 1, y: 0.9 },
    ],
  },
];

// An icon in units: the curve fills it from 0 to 1 both ways, inside a
// margin that keeps the strokes and the dots whole.
const ICON_WIDTH = 24;
const ICON_HEIGHT = 16;
const ICON_MARGIN = 2;
const ICON_STEPS = 48;
const POINT_RADIUS = 1.1;
const HANDLE_RADIUS = 0.9;

const iconX = (x: number) => ICON_MARGIN + x * (ICON_WIDTH - 2 * ICON_MARGIN);
const iconY = (y: number) => ICON_HEIGHT - ICON_MARGIN - y * (ICON_HEIGHT - 2 * ICON_MARGIN);
// Points as the points of an SVG polyline in the units of an icon.
const iconLine = (points: { x: number; y: number }[]) => points.map((point) => `${iconX(point.x).toFixed(2)},${iconY(point.y).toFixed(2)}`).join(" ");

// What an icon draws: the curve of the shape through its points, drawn
// with the real curve maths, the points as dots and what the shape adds.
interface Icon {
  curve: string;
  points: { x: number; y: number }[];
  // The faint lines: the control polygon of a B-spline, the handles of a
  // Bezier curve.
  guides: string[];
  // The ends of the Bezier handles.
  handles: { x: number; y: number }[];
}

function icon(shape: CurveShape, points: CurvePoint[]): Icon {
  const curve: Curve = { shape, points };
  const drawn: Icon = { curve: iconLine(sampleCurve(curve, ICON_STEPS)), points, guides: [], handles: [] };
  if (shape === "b_spline") drawn.guides.push(iconLine(points));
  if (shape === "bezier") {
    for (const point of points) {
      for (const handle of [point.before, point.after]) {
        if (!handle) continue;
        const end = { x: point.x + handle.dx, y: point.y + handle.dy };
        drawn.guides.push(iconLine([point, end]));
        drawn.handles.push(end);
      }
    }
  }
  return drawn;
}

// Computed once: the icons do not change.
const ICONS = new Map(SHAPES.map(({ id, points }) => [id, icon(id, points)]));

function ShapeIcon({ shape }: { shape: CurveShape }) {
  const drawn = ICONS.get(shape);
  if (!drawn) return null;
  return (
    <svg
      viewBox={`0 0 ${ICON_WIDTH} ${ICON_HEIGHT}`}
      aria-hidden="true"
      className="h-4 w-6 shrink-0 fill-none stroke-current"
      strokeWidth={1.25}
      strokeLinejoin="round"
      strokeLinecap="round"
    >
      {drawn.guides.map((guide) => (
        <polyline key={guide} points={guide} strokeWidth={0.75} opacity={0.45} />
      ))}
      <polyline points={drawn.curve} />
      {drawn.handles.map((handle) => (
        <circle key={`${handle.x} ${handle.y}`} cx={iconX(handle.x)} cy={iconY(handle.y)} r={HANDLE_RADIUS} className="fill-current stroke-none" />
      ))}
      {drawn.points.map((point) => (
        <circle key={`${point.x} ${point.y}`} cx={iconX(point.x)} cy={iconY(point.y)} r={POINT_RADIUS} className="fill-current stroke-none" />
      ))}
    </svg>
  );
}

interface ShapeChoiceProps {
  shape: CurveShape;
  onChange: (shape: CurveShape) => void;
}

// The shape of the velocity curve as a dropdown: the look over
// beamer-react's Select, which is given the index of the shape, as the
// shape is no parameter. The button shows the shape in use, the list every
// shape with an icon of its curve. The list is a popover that the control
// places at the button, so it carries the colors of its own: a popover
// does not inherit the page's.
function ShapeChoice({ shape, onChange }: ShapeChoiceProps) {
  const labelId = useId();
  const selected = SHAPES.findIndex(({ id }) => id === shape);

  return (
    <div className="flex items-center gap-2.5">
      <span id={labelId} className="text-[0.6875rem] text-neutral-500">
        Shape
      </span>
      <Select selected={selected} onChange={(index) => onChange(SHAPES[index].id)} className="group/select">
        <button
          type="button"
          aria-labelledby={labelId}
          className="flex h-7 w-44 items-center gap-2 rounded-lg bg-well pr-1.5 pl-2 text-xs font-medium text-paper ring-1 ring-neutral-800 ring-inset outline-none hover:bg-neutral-800 group-data-[open]/select:bg-neutral-800 data-[keyboard-focus]:outline-2 data-[keyboard-focus]:outline-offset-2 data-[keyboard-focus]:outline-solid data-[keyboard-focus]:outline-brand-blue"
        >
          <ShapeIcon shape={shape} />
          {SHAPES[selected]?.label}
          {/* An arrow down: the list opens under the button. */}
          <svg viewBox="0 0 16 16" aria-hidden="true" className="ml-auto size-3.5 fill-none stroke-neutral-500" strokeWidth={1.75} strokeLinecap="round" strokeLinejoin="round">
            <path d="M4.5 6.5 8 10l3.5-3.5" />
          </svg>
        </button>
        <div className="my-1 rounded-lg bg-well p-0.5 text-neutral-400 shadow-lg ring-1 shadow-black/60 ring-neutral-700 ring-inset">
          {SHAPES.map(({ id, label }) => (
            <div
              key={id}
              className="group/option flex h-7 items-center gap-2 rounded-md pr-1.5 pl-1.5 text-xs font-medium whitespace-nowrap aria-selected:text-paper data-[active]:bg-neutral-800 data-[active]:text-paper"
            >
              <ShapeIcon shape={id} />
              {label}
              {/* A check mark on the shape in use. */}
              <svg
                viewBox="0 0 16 16"
                aria-hidden="true"
                className="invisible ml-auto size-3.5 fill-none stroke-brand-blue group-aria-selected/option:visible"
                strokeWidth={1.75}
                strokeLinecap="round"
                strokeLinejoin="round"
              >
                <path d="m3.5 8.5 3 3 6-7" />
              </svg>
            </div>
          ))}
        </div>
      </Select>
    </div>
  );
}

export default ShapeChoice;
