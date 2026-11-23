import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { FocusEvent, KeyboardEvent, PointerEvent } from "react";
import { addedText, addRefusedText, removedText, REMOVE_REFUSED_TEXT } from "../announcements";
import {
  bendMiddle,
  bendThrough,
  effectiveHandles,
  sampleCurve,
  withHandleMoved,
  withHandleReset,
  withPointAdded,
  withPointAddedNextTo,
  withPointMoved,
  withPointRemoved,
  withSegmentBend,
} from "../curve";
import type { HandleSide, PointAdded } from "../curve";
import type { Curve, CurvePoint } from "../model-types";
import type { Note } from "../transformed";

// The editor in SVG units: rem-sized pixels at the editor's own size, as
// the CC curve.
const SIZE = 436;
// The square of the velocities, 0 to 127 both ways, with a band for the
// axis names on the left and below.
const LEFT = 24;
const TOP = 8;
const SIDE = SIZE - LEFT - 8;
const BOTTOM = TOP + SIDE;
// The axis names, centered in their bands on the height of their capitals
// (Inter's cap height), as the CC curve's.
const LABEL_SIZE = 11;
const LABEL_CAP_HEIGHT = LABEL_SIZE * 0.727;
const LABEL_BAND = LEFT;
// A point as it shows and the circle around it that takes the pointer. A
// handle takes the pointer within the same circle.
const POINT_RADIUS = 5;
const HIT_RADIUS = 12;
// A Bezier handle's knob and half the diagonal of a bend handle's diamond.
const KNOB_RADIUS = 3.5;
const DIAMOND_RADIUS = 5;
// A segment narrower or flatter than this shows no bend handle: a drag
// would have no travel there.
const BEND_HANDLE_MIN_SIZE = 3 * HIT_RADIUS;
// How far an arrow key moves a point or a handle: one velocity step, ten
// with Shift.
const STEP = 1 / 127;
// How many steps the curve is drawn in, besides its points.
const DRAWN_STEPS = 200;
// Two presses within this many milliseconds are a double click: on one
// point or handle, when the first one neither added nor moved it, or on
// empty space, when the second one lands within `DOUBLE_CLICK_SLOP` of the
// first.
const DOUBLE_CLICK_MS = 500;
// How far in pixels a press may move and still count as a click.
const CLICK_SLOP = 3;
// How far in pixels apart two presses on empty space may land and still
// make a double click.
const DOUBLE_CLICK_SLOP = 6;

// On macOS a click with Control held opens the context menu. The shortcut
// key of a reset click is Command there, elsewhere Control.
const APPLE = typeof navigator !== "undefined" && /Mac|iPhone|iPad|iPod/.test(navigator.platform);

function x(value: number): number {
  return LEFT + value * SIDE;
}

function y(value: number): number {
  return BOTTOM - value * SIDE;
}

// A value from 0 to 1 as a velocity from 0 to 127.
export function velocity(value: number): number {
  return Math.round(value * 127);
}

const clamp01 = (value: number) => Math.min(1, Math.max(0, value));

interface VelocityCurveProps {
  curve: Curve;
  onChange: (curve: Curve) => void;
  // Called with the index of the point being dragged or focused, whose
  // values the panel shows, or null. A point stays active while one of its
  // Bezier handles is dragged or focused.
  onActive: (index: number | null) => void;
  // The last note that passed, null before the first.
  last: Note | null;
  // False while the plugin is bypassed.
  lit: boolean;
  // False while the curve is off and does nothing.
  used: boolean;
}

// What a press or the focus is on, by the id of a point: the point, one of
// its Bezier handles or the bend handle of the segment that starts at it.
type Target = { kind: "point"; id: number } | { kind: "handle"; id: number; side: HandleSide } | { kind: "bend"; id: number };

// A target as a string, the same for the same target.
function targetKey(target: Target): string {
  return target.kind === "handle" ? `handle:${target.id}:${target.side}` : `${target.kind}:${target.id}`;
}

function sameTarget(a: Target | null, b: Target | null): boolean {
  return a !== null && b !== null && targetKey(a) === targetKey(b);
}

// The point whose Bezier handles a target shows: the point itself or the
// point of a handle. A bend handle belongs to a segment and shows none.
function ownerOf(target: Target | null): number | null {
  return target === null || target.kind === "bend" ? null : target.id;
}

// A press: on what (null on empty space), when and where, whether the
// press added a point, whether it moved since and whether its release
// resets what it is on: removes a point, makes a Bezier handle automatic
// or straightens a bend. Tells a double click from a drag.
interface Press {
  target: Target | null;
  time: number;
  clientX: number;
  clientY: number;
  added: boolean;
  moved: boolean;
  resets: boolean;
}

// What the live region says, with a count that changes with every message,
// so that the same words are spoken again.
interface Announcement {
  text: string;
  count: number;
}

// A target where it shows, in curve values.
interface PlacedTarget {
  target: Target;
  at: CurvePoint;
}

// The velocity curve, in to out, with its points to drag. A double click
// on empty space adds a point, whose second press carries on as a drag. A
// double click, an Option (Alt) click or a Command (Control) click on a
// point removes it on release, as these reset a control, unless the press
// moved and became a drag. A press focuses its point, which then moves
// with the arrow keys and goes with Delete; Option (Alt) with N or the
// plus key adds a point beside it. A polite live region speaks what was
// added or removed and why nothing was.
//
// The Bezier shape shows the handles of the active point, the one dragged
// or focused or whose handle is. Dragging a handle turns the other one
// along while the two are aligned; an Option (Alt) drag moves it alone and
// breaks the alignment. The bend shape shows a handle on the curve in the
// middle of each segment that is wide and steep enough, which bows the
// segment as it is dragged up or down. A double click, an Option (Alt)
// click or a Command (Control) click on a handle resets it on release:
// automatic again or straight. A press takes the nearest point or handle,
// so that a click nearer to a handle goes to the handle and a point stays
// in reach beside a short handle. The second press of a double click keeps
// the target of the first while it is still in reach. A press on empty
// space ends the active point. In the tab order each point's handles follow it, both ways;
// their arrow keys move them and Delete resets them.
//
// The last note shows as a dot at its velocity in and out. A B-spline
// draws its control polygon, the faint line through its points, which the
// curve does not run through.
//
// Each point has an id for as long as the editor shows it, so that the
// focus and the point in hand stay with the point when another one is
// added or removed before it. The ids are the editor's own and are not
// saved.
function VelocityCurve({ curve, onChange, onActive, last, lit, used }: VelocityCurveProps) {
  const svg = useRef<SVGSVGElement>(null);
  // The elements that take the focus, by the keys of their targets.
  const elements = useRef(new Map<string, SVGGElement>());
  const ids = useRef<number[]>([]);
  const nextId = useRef(0);
  // A curve that came from elsewhere with another number of points (a
  // reset, a loaded project) gets new ids.
  if (ids.current.length !== curve.points.length) {
    ids.current = curve.points.map(() => nextId.current++);
  }

  // What the pointer drags, with the offset between the pointer and the
  // target's center where it was grabbed, in curve values.
  const drag = useRef<{ target: Target; pointerId: number; dx: number; dy: number } | null>(null);
  const [dragged, setDragged] = useState<Target | null>(null);
  const [focused, setFocused] = useState<Target | null>(null);
  // Whether the focus came from the keyboard, which shows its ring. A
  // press focuses its target from script, which shows none.
  const [keyboardFocus, setKeyboardFocus] = useState(false);
  const pressing = useRef(false);
  const [announcement, setAnnouncement] = useState<Announcement>({ text: "", count: 0 });
  const lastPress = useRef<Press | null>(null);
  // A target to focus once it is drawn, by its key: a point a press or a
  // key added, the one that took the place of a point removed or the last
  // handle of a point that Shift+Tab reached. `quiet` when a release
  // removed the point, as a focus from the pointer shows no ring.
  const focusNext = useRef<{ key: string; quiet: boolean } | null>(null);
  // Whether the focus is on its way back from one of the editor's targets
  // by Shift+Tab.
  const tabbingBack = useRef(false);
  const quarters = [0.25, 0.5, 0.75];

  const activeId = ownerOf(dragged) ?? ownerOf(focused);
  const activeIndex = activeId === null ? -1 : ids.current.indexOf(activeId);
  useEffect(() => {
    onActive(activeIndex < 0 ? null : activeIndex);
  }, [activeIndex, onActive]);

  useLayoutEffect(() => {
    const next = focusNext.current;
    if (next === null) return;
    const wasPressing = pressing.current;
    if (next.quiet) pressing.current = true;
    elements.current.get(next.key)?.focus({ preventScroll: true });
    pressing.current = wasPressing;
    focusNext.current = null;
  });

  const points = curve.points;
  // The Bezier handles the curve plays with, where the active point shows
  // them.
  const handles = curve.shape === "bezier" ? effectiveHandles(points) : null;
  const sides: HandleSide[] = ["before", "after"];

  // Where a handle of the active point shows, or null where the point has
  // no segment on that side.
  function knobOf(index: number, side: HandleSide): CurvePoint | null {
    const handle = handles?.[index][side];
    if (!handle) return null;
    return { x: points[index].x + handle.dx, y: points[index].y + handle.dy };
  }

  // Where the bend handle of the segment after point `index` shows, or
  // null where the segment is too narrow or too flat for one.
  function bendHandleOf(index: number): CurvePoint | null {
    if (curve.shape !== "bend" || index >= points.length - 1) return null;
    const start = points[index];
    const end = points[index + 1];
    if ((end.x - start.x) * SIDE < BEND_HANDLE_MIN_SIZE || Math.abs(end.y - start.y) * SIDE < BEND_HANDLE_MIN_SIZE) {
      return null;
    }
    return bendMiddle(start, end, start.bend ?? 0);
  }

  // The handles that show.
  const shownHandles: PlacedTarget[] = [];
  if (activeIndex >= 0) {
    for (const side of sides) {
      const knob = knobOf(activeIndex, side);
      if (knob) shownHandles.push({ target: { kind: "handle", id: ids.current[activeIndex], side }, at: knob });
    }
  }
  points.forEach((_, index) => {
    const middle = bendHandleOf(index);
    if (middle) shownHandles.push({ target: { kind: "bend", id: ids.current[index] }, at: middle });
  });

  // Where a target shows, in curve values, or null when it does not.
  function placeOf(target: Target): CurvePoint | null {
    const index = ids.current.indexOf(target.id);
    if (index < 0) return null;
    if (target.kind === "point") return points[index];
    if (target.kind === "handle") return knobOf(index, target.side);
    return bendHandleOf(index);
  }

  // Where a pointer event is in the values of the curve, from 0 to 1
  // inside the square.
  function position(event: PointerEvent): { x: number; y: number } {
    const rect = svg.current!.getBoundingClientRect();
    const unitX = ((event.clientX - rect.left) / rect.width) * SIZE;
    const unitY = ((event.clientY - rect.top) / rect.height) * SIZE;
    return { x: (unitX - LEFT) / SIDE, y: (BOTTOM - unitY) / SIDE };
  }

  // What a press at `at` lands on: the point or handle nearest to it
  // within `HIT_RADIUS`, else nothing. A handle wins only when it is nearer
  // than every point, so that a press nearer to a handle goes to the handle
  // while each point stays in reach beside a short handle. A knob exactly
  // on a point leaves the press to the point; Tab still reaches it.
  function targetAt(at: { x: number; y: number }): Target | null {
    const placedPoints = points.map((point, index): PlacedTarget => ({ target: { kind: "point", id: ids.current[index] }, at: point }));
    let found: Target | null = null;
    let distance = Infinity;
    // Points first: a handle as near as a point leaves the press to it.
    for (const candidate of [...placedPoints, ...shownHandles]) {
      const away = Math.hypot(candidate.at.x - at.x, candidate.at.y - at.y) * SIDE;
      if (away <= HIT_RADIUS && away < distance) {
        found = candidate.target;
        distance = away;
      }
    }
    return found;
  }

  function announce(text: string) {
    setAnnouncement((previous) => ({ text, count: previous.count + 1 }));
  }

  // Remove a point and return the id of the one that takes its place, or
  // null when the curve keeps its two points.
  function remove(id: number): number | null {
    const index = ids.current.indexOf(id);
    if (index < 0) return null;
    if (points.length <= 2) {
      announce(REMOVE_REFUSED_TEXT);
      return null;
    }
    ids.current = ids.current.filter((other) => other !== id);
    onChange(withPointRemoved(curve, index));
    announce(removedText(index, ids.current.length));
    return ids.current[Math.min(index, ids.current.length - 1)];
  }

  // Reset a handle: a Bezier handle becomes automatic again, a bend
  // straight.
  function resetHandle(target: Target) {
    const index = ids.current.indexOf(target.id);
    if (index < 0) return;
    if (target.kind === "handle") onChange(withHandleReset(curve, index, target.side));
    else if (target.kind === "bend") onChange(withSegmentBend(curve, index, 0));
  }

  // Take a point that was added: give it an id, pass the curve on and
  // focus the point once it is drawn. Returns the id.
  function take({ curve: changed, index }: PointAdded): number {
    const id = nextId.current++;
    ids.current = [...ids.current.slice(0, index), id, ...ids.current.slice(index)];
    onChange(changed);
    focusNext.current = { key: targetKey({ kind: "point", id }), quiet: false };
    announce(addedText(changed.points[index], index, changed.points.length));
    return id;
  }

  // The curve with `target` moved toward `goal`, in curve values: a point
  // as close as it may go, a Bezier handle's knob there (the other handle
  // turning along unless `alone`), a bend handle there by y only.
  function moved(target: Target, goal: { x: number; y: number }, alone: boolean): Curve {
    const index = ids.current.indexOf(target.id);
    if (target.kind === "point") return withPointMoved(curve, index, goal.x, goal.y);
    const point = points[index];
    if (target.kind === "handle") {
      return withHandleMoved(curve, index, target.side, clamp01(goal.x) - point.x, clamp01(goal.y) - point.y, alone);
    }
    return withSegmentBend(curve, index, bendThrough(point, points[index + 1], goal.y));
  }

  function onPointerDown(event: PointerEvent<SVGSVGElement>) {
    // The primary button only, without Control on macOS: that click opens
    // the context menu, which takes the release.
    if (event.button !== 0 || drag.current !== null || (APPLE && event.ctrlKey)) return;
    // No text selection. That also keeps the press from focusing, so the
    // target is focused here.
    event.preventDefault();
    setKeyboardFocus(false);
    const at = position(event);
    let target = targetAt(at);
    const previous = lastPress.current;
    const soon = previous !== null && event.timeStamp - previous.time < DOUBLE_CLICK_MS;
    // The second press of a double click keeps the target of the first while
    // it is still in reach: a handle that the first press showed beside its
    // point must not take the second.
    if (soon && previous.target !== null && !previous.moved) {
      const kept = placeOf(previous.target);
      if (kept !== null && Math.hypot(kept.x - at.x, kept.y - at.y) * SIDE <= HIT_RADIUS) target = previous.target;
    }
    const press: Press = {
      target,
      time: event.timeStamp,
      clientX: event.clientX,
      clientY: event.clientY,
      added: false,
      moved: false,
      resets: false,
    };

    let dx = 0;
    let dy = 0;
    if (target === null) {
      // A press on empty space ends the active point: its handles go.
      const active = document.activeElement;
      if (active instanceof SVGElement && svg.current!.contains(active)) active.blur();
      if (at.x < 0 || at.x > 1 || at.y < 0 || at.y > 1) {
        lastPress.current = null;
        return;
      }
      // The first press on empty space only waits for a second one.
      const secondClick =
        soon &&
        previous.target === null &&
        Math.hypot(event.clientX - previous.clientX, event.clientY - previous.clientY) <= DOUBLE_CLICK_SLOP;
      if (!secondClick) {
        lastPress.current = press;
        return;
      }
      const result = withPointAdded(curve, at.x, at.y);
      if (typeof result === "string") {
        lastPress.current = null;
        announce(addRefusedText(result));
        return;
      }
      target = { kind: "point", id: take(result) };
      press.target = target;
      press.added = true;
    } else {
      // An Option (Alt) or Command (Control) click resets the target, as
      // does the second press of a double click on a target that the first
      // press neither added nor moved. Either acts on the release, unless
      // the press moves in between and becomes a drag.
      press.resets =
        event.altKey ||
        (APPLE ? event.metaKey : event.ctrlKey) ||
        (soon && sameTarget(previous.target, target) && !previous.added && !previous.moved);
      // Grabbed where it is pressed, so the target does not jump to the
      // pointer.
      const place = placeOf(target)!;
      dx = at.x - place.x;
      dy = at.y - place.y;
      // The focus comes from a press, which shows no ring.
      pressing.current = true;
      elements.current.get(targetKey(target))?.focus({ preventScroll: true });
    }

    // Also for a point just added, focused once it is drawn.
    pressing.current = true;
    lastPress.current = press;
    drag.current = { target, pointerId: event.pointerId, dx, dy };
    setDragged(target);
    svg.current!.setPointerCapture(event.pointerId);
  }

  function onPointerMove(event: PointerEvent<SVGSVGElement>) {
    const current = drag.current;
    if (current === null || event.pointerId !== current.pointerId) return;
    const press = lastPress.current;
    if (press && !press.moved) {
      if (Math.hypot(event.clientX - press.clientX, event.clientY - press.clientY) <= CLICK_SLOP) return;
      press.moved = true;
    }
    if (ids.current.indexOf(current.target.id) < 0) return;
    const at = position(event);
    // Option (Alt) moves a Bezier handle alone, which breaks the alignment
    // of the two.
    onChange(moved(current.target, { x: at.x - current.dx, y: at.y - current.dy }, event.altKey));
  }

  // The end of a drag: the release, a cancel, the capture lost halfway or
  // the context menu, which takes the release.
  function onPointerEnd() {
    pressing.current = false;
    if (drag.current === null) return;
    drag.current = null;
    setDragged(null);
  }

  // The release of a press, which resets what it is on when the press was
  // meant to and did not move. The focus of a point removed goes to the
  // point that takes its place, as with Delete.
  function onPointerUp(event: PointerEvent<SVGSVGElement>) {
    if (drag.current === null || event.pointerId !== drag.current.pointerId) return;
    const press = lastPress.current;
    onPointerEnd();
    if (press && press.target !== null && press.resets && !press.moved) {
      lastPress.current = null;
      if (press.target.kind === "point") {
        const next = remove(press.target.id);
        if (next !== null) focusNext.current = { key: targetKey({ kind: "point", id: next }), quiet: true };
      } else {
        resetHandle(press.target);
      }
    }
  }

  // The focus reaches a point from a later target, by Shift+Tab: in the
  // Bezier shape it goes on to the point's last handle once that is drawn,
  // so that the tab order runs the same both ways. A focus from a press, a
  // key that added or removed a point or one of the point's own handles
  // stays. Shift+Tab from one of the editor's targets is noted at the key,
  // as that target may be gone by the time the focus arrives (the handles
  // of the point it belonged to are no longer drawn); from elsewhere on the
  // page the element the focus came from follows the point.
  function handOnBackward(event: FocusEvent<SVGGElement>, id: number) {
    const tabbedBack = tabbingBack.current;
    tabbingBack.current = false;
    if (curve.shape !== "bezier" || pressing.current || focusNext.current !== null) return;
    const from = event.relatedTarget;
    if (!(from instanceof Element) || from.getAttribute("data-owner") === String(id)) return;
    const fromLater =
      from.isConnected &&
      !svg.current!.contains(from) &&
      (event.currentTarget.compareDocumentPosition(from) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;
    if (!tabbedBack && !fromLater) return;
    const index = ids.current.indexOf(id);
    const lastSide = sides.filter((side) => knobOf(index, side) !== null).pop();
    if (lastSide !== undefined) focusNext.current = { key: targetKey({ kind: "handle", id, side: lastSide }), quiet: false };
  }

  // The focus leaves a target. The point stays active when the focus goes
  // to another target of the same point, so that its handles stay drawn
  // while the focus moves to them.
  function onBlur(event: FocusEvent, target: Target) {
    const to = event.relatedTarget instanceof Element ? event.relatedTarget : null;
    // A Shift+Tab that leaves the editor is no longer on its way to a point.
    if (to === null || !svg.current?.contains(to)) tabbingBack.current = false;
    const next = to?.getAttribute("data-owner") ?? null;
    if (target.kind !== "bend" && next === String(target.id)) return;
    setFocused((current) => (sameTarget(current, target) ? null : current));
  }

  // Option (Alt) with N adds a point beside the focused one, as does the
  // plus key; on a handle beside the point the handle belongs to. N is
  // matched by its place on the keyboard: with Option on a Mac it is a dead
  // key whose `key` is no N. Other shortcuts with Command, Control or Alt
  // belong to the page. The arrows move the target (a bend handle up and
  // down only); Delete removes a point and resets a handle.
  function onKeyDown(event: KeyboardEvent, target: Target) {
    tabbingBack.current = event.key === "Tab" && event.shiftKey;
    const index = ids.current.indexOf(target.id);
    if (index < 0) return;
    const adds =
      !event.metaKey &&
      !event.ctrlKey &&
      ((event.altKey && event.code === "KeyN") || (!event.altKey && event.key === "+"));
    if (adds) {
      event.preventDefault();
      setKeyboardFocus(true);
      const result = withPointAddedNextTo(curve, index);
      if (typeof result === "string") announce(addRefusedText(result));
      else take(result);
      return;
    }
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    const step = event.shiftKey ? 10 * STEP : STEP;
    const moves: Record<string, [number, number]> = {
      ArrowUp: [0, step],
      ArrowDown: [0, -step],
      ArrowRight: [step, 0],
      ArrowLeft: [-step, 0],
    };
    const place = placeOf(target);
    if (event.key in moves && place !== null) {
      const [dx, dy] = moves[event.key];
      if (target.kind === "bend" && dy === 0) return;
      onChange(moved(target, { x: place.x + dx, y: place.y + dy }, false));
    } else if (event.key === "Delete" || event.key === "Backspace") {
      if (target.kind === "point") {
        const next = remove(target.id);
        if (next !== null) focusNext.current = { key: targetKey({ kind: "point", id: next }), quiet: false };
      } else {
        resetHandle(target);
      }
    } else {
      return;
    }
    event.preventDefault();
    setKeyboardFocus(true);
  }

  // Whether `target` is in hand or focused, which fills it.
  const held = (target: Target) => sameTarget(dragged, target) || sameTarget(focused, target);
  // Whether `target` shows the ring of the keyboard focus.
  const ringed = (target: Target) => keyboardFocus && sameTarget(focused, target);

  // The props of an element that takes the focus for `target`, a slider
  // in the tab order, with a circle that takes the pointer.
  function focusTarget(target: Target, center: CurvePoint, label: string, values: [number, number, number], text: string) {
    const key = targetKey(target);
    return (
      <g
        key={key}
        ref={(element) => {
          if (element) elements.current.set(key, element);
          else elements.current.delete(key);
        }}
        data-owner={target.kind === "bend" ? undefined : target.id}
        className="outline-none"
        tabIndex={0}
        role="slider"
        aria-label={label}
        aria-valuemin={values[0]}
        aria-valuemax={values[1]}
        aria-valuenow={values[2]}
        aria-valuetext={text}
        onFocus={(event) => {
          setFocused(target);
          if (!pressing.current) setKeyboardFocus(true);
          if (target.kind === "point") handOnBackward(event, target.id);
        }}
        onBlur={(event) => onBlur(event, target)}
        onKeyDown={(event) => onKeyDown(event, target)}
      >
        <circle cx={x(center.x)} cy={y(center.y)} r={HIT_RADIUS} className="fill-transparent" />
      </g>
    );
  }

  // The focus targets in the tab order: each point, then its Bezier
  // handles where they show, then the bend handle of the segment after it.
  const focusTargets = points.flatMap((point, index) => {
    const id = ids.current[index];
    const number = index + 1;
    const targets = [
      focusTarget(
        { kind: "point", id },
        point,
        `Point ${number}`,
        [0, 127, velocity(point.y)],
        `In ${velocity(point.x)}, out ${velocity(point.y)}`,
      ),
    ];
    if (index === activeIndex) {
      for (const side of sides) {
        const knob = knobOf(index, side);
        if (!knob) continue;
        const automatic = point[side] == null ? ", automatic" : "";
        targets.push(
          focusTarget(
            { kind: "handle", id, side },
            knob,
            `Handle ${side} point ${number}`,
            [0, 127, velocity(knob.y)],
            `In ${velocity(knob.x)}, out ${velocity(knob.y)}${automatic}`,
          ),
        );
      }
    }
    const middle = bendHandleOf(index);
    if (middle) {
      const end = points[index + 1];
      const straight = (point.bend ?? 0) === 0 ? ", straight" : "";
      targets.push(
        focusTarget(
          { kind: "bend", id },
          middle,
          `Bend between points ${number} and ${number + 1}`,
          [velocity(Math.min(point.y, end.y)), velocity(Math.max(point.y, end.y)), velocity(middle.y)],
          `Middle in ${velocity(middle.x)}, out ${velocity(middle.y)}${straight}`,
        ),
      );
    }
    return targets;
  });

  const drawn = sampleCurve(curve, DRAWN_STEPS)
    .map((point) => `${x(point.x)},${y(point.y)}`)
    .join(" ");
  const controlPolygon =
    curve.shape === "b_spline" ? points.map((point) => `${x(point.x)},${y(point.y)}`).join(" ") : null;
  const activePoint = activeIndex >= 0 ? points[activeIndex] : null;

  return (
    <>
      <svg
        ref={svg}
        viewBox={`0 0 ${SIZE} ${SIZE}`}
        aria-label="Velocity curve, velocity in to out"
        className="display control size-[27.25rem] shrink-0 touch-none rounded-lg bg-well ring-1 ring-neutral-800 ring-inset"
        data-unlit={lit ? undefined : ""}
        data-unused={used ? undefined : ""}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerEnd}
        onLostPointerCapture={onPointerEnd}
        onContextMenu={onPointerEnd}
      >
        {quarters.map((part) => (
          <g key={part} className="stroke-neutral-800" strokeWidth={1}>
            <line x1={x(part)} y1={y(0)} x2={x(part)} y2={y(1)} />
            <line x1={x(0)} y1={y(part)} x2={x(1)} y2={y(part)} />
          </g>
        ))}
        <rect x={LEFT} y={TOP} width={SIDE} height={SIDE} className="fill-none stroke-neutral-800" strokeWidth={1} />

        {/* Unchanged velocities. */}
        <line x1={x(0)} y1={y(0)} x2={x(1)} y2={y(1)} className="stroke-neutral-700" strokeWidth={1} strokeDasharray="3 3" />
        {controlPolygon && (
          <polyline points={controlPolygon} className="fill-none stroke-neutral-500" strokeWidth={1} strokeLinejoin="round" />
        )}
        <polyline points={drawn} className="fill-none stroke-brand-blue" strokeWidth={2} strokeLinejoin="round" />

        {last && <circle cx={x(last.velocity)} cy={y(last.outVelocity)} r={3.5} className="fill-signal" />}

        {/* The arms of the active point's Bezier handles, dashed while a
            handle is automatic. */}
        {activePoint &&
          sides.map((side) => {
            const knob = knobOf(activeIndex, side);
            if (!knob) return null;
            return (
              <line
                key={side}
                x1={x(activePoint.x)}
                y1={y(activePoint.y)}
                x2={x(knob.x)}
                y2={y(knob.y)}
                className="stroke-neutral-400"
                strokeWidth={1}
                strokeDasharray={activePoint[side] == null ? "2 2" : undefined}
              />
            );
          })}

        {points.map((point, index) => {
          const target: Target = { kind: "point", id: ids.current[index] };
          return (
            <g key={targetKey(target)}>
              {ringed(target) && (
                <circle cx={x(point.x)} cy={y(point.y)} r={POINT_RADIUS + 4} className="fill-none stroke-paper" strokeWidth={1.5} />
              )}
              <circle
                cx={x(point.x)}
                cy={y(point.y)}
                r={POINT_RADIUS}
                className={activeIndex === index ? "fill-brand-blue stroke-brand-blue" : "fill-well stroke-brand-blue"}
                strokeWidth={2}
              />
            </g>
          );
        })}

        {/* The handles above the points. */}
        {shownHandles.map(({ target, at }) => (
          <g key={targetKey(target)}>
            {ringed(target) && (
              <circle
                cx={x(at.x)}
                cy={y(at.y)}
                r={(target.kind === "bend" ? DIAMOND_RADIUS : KNOB_RADIUS) + 4}
                className="fill-none stroke-paper"
                strokeWidth={1.5}
              />
            )}
            {target.kind === "bend" ? (
              <rect
                x={-DIAMOND_RADIUS / Math.SQRT2}
                y={-DIAMOND_RADIUS / Math.SQRT2}
                width={DIAMOND_RADIUS * Math.SQRT2}
                height={DIAMOND_RADIUS * Math.SQRT2}
                transform={`translate(${x(at.x)} ${y(at.y)}) rotate(45)`}
                className={held(target) ? "fill-brand-blue stroke-brand-blue" : "fill-well stroke-brand-blue"}
                strokeWidth={1.5}
              />
            ) : (
              <circle
                cx={x(at.x)}
                cy={y(at.y)}
                r={KNOB_RADIUS}
                className={held(target) ? "fill-paper stroke-paper" : "fill-well stroke-paper"}
                strokeWidth={1.5}
              />
            )}
          </g>
        ))}

        {focusTargets}

        <text
          x={LEFT + SIDE / 2}
          y={BOTTOM + LABEL_BAND / 2 + LABEL_CAP_HEIGHT / 2}
          textAnchor="middle"
          fontSize={LABEL_SIZE}
          className="fill-neutral-500"
        >
          In
        </text>
        <text
          x={0}
          y={0}
          transform={`translate(${LABEL_BAND / 2 + LABEL_CAP_HEIGHT / 2} ${TOP + SIDE / 2}) rotate(-90)`}
          textAnchor="middle"
          fontSize={LABEL_SIZE}
          className="fill-neutral-500"
        >
          Out
        </text>
      </svg>
      {/* Spoken, not shown. A new element per message, so that the same
          words are spoken again. */}
      <div role="status" className="sr-only">
        <span key={announcement.count}>{announcement.text}</span>
      </div>
    </>
  );
}

export default VelocityCurve;
