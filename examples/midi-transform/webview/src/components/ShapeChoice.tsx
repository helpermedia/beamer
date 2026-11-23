import { useRef } from "react";
import type { KeyboardEvent } from "react";
import { sampleCurve } from "../curve";
import type { Curve, CurvePoint, CurveShape } from "../model-types";

const SHAPES: { id: CurveShape; label: string }[] = [
  { id: "linear", label: "Linear" },
  { id: "monotone", label: "Monotone" },
  { id: "catmull_rom", label: "Catmull-Rom" },
  { id: "natural", label: "Natural" },
  { id: "b_spline", label: "B-spline" },
  { id: "bezier", label: "Bezier" },
  { id: "bend", label: "Bend" },
];

// The points every icon draws, each in its own shape: a rise, a sharp fall
// and a flat end, which sets the shapes apart where they overshoot or
// smooth the corners. The bend and the handles are read only by the bend
// and the Bezier shape, as in a curve that changes its shape.
const ICON_POINTS: CurvePoint[] = [
  { x: 0, y: 0.15, bend: 0.6 },
  { x: 0.4, y: 0.85 },
  { x: 0.55, y: 0.3, before: { dx: -0.05, dy: -0.1 }, after: { dx: 0.15, dy: 0.3 } },
  { x: 1, y: 0.35 },
];

// An icon in units: the curve fills it from 0 to 1 both ways, inside a
// margin that keeps the stroke whole.
const ICON_WIDTH = 20;
const ICON_HEIGHT = 14;
const ICON_MARGIN = 1.5;
const ICON_STEPS = 40;

// The curve of `shape` through `ICON_POINTS` as the points of an SVG
// polyline in the units of an icon.
function iconLine(shape: CurveShape): string {
  const curve: Curve = { shape, points: ICON_POINTS };
  return sampleCurve(curve, ICON_STEPS)
    .map((point) => {
      const x = ICON_MARGIN + point.x * (ICON_WIDTH - 2 * ICON_MARGIN);
      const y = ICON_HEIGHT - ICON_MARGIN - point.y * (ICON_HEIGHT - 2 * ICON_MARGIN);
      return `${x.toFixed(2)},${y.toFixed(2)}`;
    })
    .join(" ");
}

// Computed once: the icons do not change.
const ICON_LINES = new Map(SHAPES.map(({ id }) => [id, iconLine(id)]));

interface ShapeChoiceProps {
  shape: CurveShape;
  onChange: (shape: CurveShape) => void;
}

// The shape of the velocity curve as seven choices in two columns, each
// with an icon of its curve, with the look of the RadioGroup of the
// parameters. The first column is as wide as its longest name, the second
// takes the rest. One tab stop; the arrow keys choose the shape before or
// after, around at the ends, as in a group of radio buttons. Home and End
// choose the first and the last.
function ShapeChoice({ shape, onChange }: ShapeChoiceProps) {
  const buttons = useRef<(HTMLButtonElement | null)[]>([]);

  // Shortcuts with Command, Control or Alt belong to the page.
  function onKeyDown(event: KeyboardEvent, index: number) {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    const last = SHAPES.length - 1;
    const next =
      event.key === "ArrowRight" || event.key === "ArrowDown"
        ? (index + 1) % SHAPES.length
        : event.key === "ArrowLeft" || event.key === "ArrowUp"
          ? (index + last) % SHAPES.length
          : event.key === "Home"
            ? 0
            : event.key === "End"
              ? last
              : -1;
    if (next < 0) return;
    event.preventDefault();
    onChange(SHAPES[next].id);
    buttons.current[next]?.focus();
  }

  return (
    <div role="radiogroup" aria-label="Shape" className="grid grid-cols-[auto_1fr] gap-0.5 rounded-lg bg-well p-0.5 ring-1 ring-neutral-800 ring-inset">
      {SHAPES.map(({ id, label }, index) => (
        <button
          key={id}
          ref={(element) => {
            buttons.current[index] = element;
          }}
          type="button"
          role="radio"
          aria-checked={shape === id}
          tabIndex={shape === id ? 0 : -1}
          className="flex items-center gap-1.5 rounded-md px-1.5 py-1.5 text-xs font-medium whitespace-nowrap text-neutral-400 outline-none hover:text-paper focus-visible:outline-2 focus-visible:outline-solid focus-visible:outline-brand-blue aria-checked:bg-brand-blue aria-checked:text-white"
          onClick={() => onChange(id)}
          onKeyDown={(event) => onKeyDown(event, index)}
        >
          <svg
            viewBox={`0 0 ${ICON_WIDTH} ${ICON_HEIGHT}`}
            aria-hidden="true"
            className="h-3.5 w-5 shrink-0 fill-none stroke-current"
            strokeWidth={1.25}
            strokeLinejoin="round"
            strokeLinecap="round"
          >
            <polyline points={ICON_LINES.get(id)} />
          </svg>
          {label}
        </button>
      ))}
    </div>
  );
}

export default ShapeChoice;
