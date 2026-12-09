<!--
  The tuner's display: a needle on an arc from -50 to +50 cents, the note
  under it, the frequency and the cents beside the note, a strobe band and
  the input level. Blue when the note is in tune. When no pitch comes the
  last note stays dimmed for a moment, then the display rests and names
  the reference instead.

  Two layouts of the same parts: the desk one for the well of the wide
  editor, the upright one for a tall window such as a phone held upright,
  where the display takes the height it gets, with a larger note and the
  cents under it.
-->
<script lang="ts">
  import { noteName, parameter, senderValue } from "@helpermedia/beamer-api";
  import { fallingLevels } from "@helpermedia/beamer-controls";
  import { parameterView } from "@helpermedia/beamer-svelte";
  import { withMinus } from "../format";
  import { IN_TUNE_CENTS, Tuning } from "../tuning";
  import type { Shown } from "../tuning";

  // Where the parts of the display are, in SVG units.
  type Geometry = {
    width: number;
    height: number;
    // The arc: -50 to +50 cents over 100 degrees around a pivot below it.
    pivotY: number;
    radius: number;
    majorTick: number;
    minorTick: number;
    labelGap: number;
    labelSize: number;
    // How far the needle reaches inward from the arc.
    needleLength: number;
    needleWidth: number;
    note: { y: number; size: number; octaveSize: number };
    frequency: { x: number; y: number; anchor: "start" | "middle"; size: number };
    cents: { x: number; y: number; anchor: "end" | "middle"; size: number };
    rest: { y: number; size: number };
    strobe: { x: number; y: number; width: number; height: number; stripe: number; corner: number };
    level: { x: number; y: number; width: number; height: number };
  };

  const DEGREES_PER_CENT = 1;

  // The desk layout: the well's inside at the editor's own size.
  const DESK: Geometry = {
    width: 478,
    height: 202,
    pivotY: 252,
    radius: 222,
    majorTick: 16,
    minorTick: 9,
    labelGap: 12,
    labelSize: 11,
    needleLength: 78,
    needleWidth: 2.5,
    note: { y: 158, size: 46, octaveSize: 19 },
    frequency: { x: 24, y: 158, anchor: "start", size: 13 },
    cents: { x: 454, y: 158, anchor: "end", size: 13 },
    rest: { y: 158, size: 13 },
    strobe: { x: 16, y: 172, width: 446, height: 12, stripe: 14, corner: 3 },
    level: { x: 16, y: 192, width: 446, height: 3 },
  };

  // The upright layout is as wide as the window in its own units (see
  // index.css) and as high as the window leaves it.
  const UPRIGHT_WIDTH = 402;
  // Below this height the parts would run into each other.
  const UPRIGHT_MIN_HEIGHT = 520;

  // The upright layout for a display of `height` units: the arc on top, the
  // strobe and the level at the bottom, the note in the middle of what is
  // left with the cents and the frequency under it.
  function uprightGeometry(height: number): Geometry {
    const side = 20;
    const radius = (UPRIGHT_WIDTH - 80) / (2 * Math.sin((50 * DEGREES_PER_CENT * Math.PI) / 180));
    const bottom = height - 26;
    const middle = (230 + bottom - 36) / 2;
    const center = UPRIGHT_WIDTH / 2;
    return {
      width: UPRIGHT_WIDTH,
      height,
      pivotY: 58 + radius,
      radius,
      majorTick: 18,
      minorTick: 10,
      labelGap: 13,
      labelSize: 12,
      needleLength: 110,
      needleWidth: 3,
      note: { y: middle + 8, size: 148, octaveSize: 59 },
      frequency: { x: center, y: middle + 88, anchor: "middle", size: 15 },
      cents: { x: center, y: middle + 58, anchor: "middle", size: 24 },
      rest: { y: middle + 6, size: 21 },
      strobe: { x: side, y: bottom - 36, width: UPRIGHT_WIDTH - 2 * side, height: 18, stripe: 16, corner: 4 },
      level: { x: side, y: bottom - 8, width: UPRIGHT_WIDTH - 2 * side, height: 4 },
    };
  }

  let { upright = false }: { upright?: boolean } = $props();

  // The size of the display on the page, for the height of the upright
  // layout in its units.
  let boxWidth = $state(0);
  let boxHeight = $state(0);
  const geometry = $derived(
    upright
      ? uprightGeometry(Math.max(UPRIGHT_MIN_HEIGHT, boxWidth > 0 ? (UPRIGHT_WIDTH * boxHeight) / boxWidth : 0))
      : DESK,
  );

  // The level bar's range in dB; the processor's floor is lower.
  const LEVEL_FLOOR_DB = -60;

  const reference = parameter("reference");
  const referenceView = parameterView(reference);
  const pitch = senderValue("pitch");
  // The input level, which falls on its own when the host stops calling
  // the plugin.
  const level = fallingLevels("pitch", {
    read: (value) => Math.max(LEVEL_FLOOR_DB, value?.levelDb ?? LEVEL_FLOOR_DB),
    fallPerSecond: 40,
  });

  const tuning = new Tuning();
  // A new object every frame, so no deep reactivity.
  let shown: Shown = $state.raw({ phase: "rest", note: 69, cents: 0, frequencyHz: 0, strobe: 0 });

  // A frame for each screen refresh while something moves or fades; none
  // at rest.
  let frame = 0;
  const tick = (now: number) => {
    shown = tuning.frame(now, reference.plain());
    frame = shown.phase === "rest" ? 0 : requestAnimationFrame(tick);
  };
  $effect(() => {
    const unsubscribe = pitch.subscribe((value) => {
      // Only a pitch with a frequency moves something.
      if (value && tuning.arrive(value.frequencyHz, performance.now()) && frame === 0) {
        frame = requestAnimationFrame(tick);
      }
    });
    return () => {
      unsubscribe();
      cancelAnimationFrame(frame);
      frame = 0;
    };
  });

  // A point at `cents` on a circle of `radius` around the pivot.
  function at(g: Geometry, cents: number, radius: number): [number, number] {
    const radians = (cents * DEGREES_PER_CENT * Math.PI) / 180;
    return [g.width / 2 + radius * Math.sin(radians), g.pivotY - radius * Math.cos(radians)];
  }

  const signed = (value: number) => withMinus(value > 0 ? `+${value}` : `${value}`);

  const ticks = $derived(
    Array.from({ length: 21 }, (_, index) => {
      const g = geometry;
      const cents = index * 5 - 50;
      const major = cents % 25 === 0;
      const [x1, y1] = at(g, cents, g.radius);
      const [x2, y2] = at(g, cents, g.radius - (major ? g.majorTick : g.minorTick));
      const [labelX, labelY] = at(g, cents, g.radius + g.labelGap);
      return { cents, major, x1, y1, x2, y2, labelX, labelY: labelY + 4, label: cents === 0 ? "0" : signed(cents) };
    }),
  );

  // The in-tune zone on the arc.
  const zone = $derived.by(() => {
    const g = geometry;
    const inner = g.radius - g.majorTick;
    const [ax, ay] = at(g, -IN_TUNE_CENTS, g.radius);
    const [bx, by] = at(g, IN_TUNE_CENTS, g.radius);
    const [cx, cy] = at(g, IN_TUNE_CENTS, inner);
    const [dx, dy] = at(g, -IN_TUNE_CENTS, inner);
    return `M${ax} ${ay} A${g.radius} ${g.radius} 0 0 1 ${bx} ${by} L${cx} ${cy} A${inner} ${inner} 0 0 0 ${dx} ${dy} Z`;
  });

  const resting = $derived(shown.phase === "rest");
  const inTune = $derived(shown.phase === "live" && Math.abs(shown.cents) <= IN_TUNE_CENTS);
  const needleCents = $derived(Math.max(-50, Math.min(50, shown.cents)));
  const needle = $derived([
    ...at(geometry, needleCents, geometry.radius - geometry.needleLength),
    ...at(geometry, needleCents, geometry.radius + 2),
  ]);
  // The note's letter (with its sharp) and its octave, by `midi.middle_c`.
  const name = $derived(/^([A-G]#?)(-?\d+)$/.exec(noteName(shown.note)) ?? ["", "", ""]);
  const roundedCents = $derived(Math.round(shown.cents));
  const centsText = $derived(`${signed(roundedCents)} ${Math.abs(roundedCents) === 1 ? "cent" : "cents"}`);
  const summary = $derived(
    resting ? "No pitch" : `${name[1]}${name[2]}, ${centsText}${shown.phase === "held" ? ", held" : ""}`,
  );
  const levelWidth = $derived((geometry.level.width * ($level - LEVEL_FLOOR_DB)) / -LEVEL_FLOOR_DB);
</script>

{#snippet display(g: Geometry)}
  <svg viewBox="0 0 {g.width} {g.height}" class="size-full" role="img" aria-label={summary}>
    <defs>
      <pattern
        id="strobe"
        width={g.strobe.stripe}
        height={g.strobe.height}
        patternUnits="userSpaceOnUse"
        x={g.strobe.x + shown.strobe * g.strobe.stripe}
        y={g.strobe.y}
      >
        <rect width={g.strobe.stripe / 2} height={g.strobe.height} class={inTune ? "fill-brand-blue" : "fill-neutral-600"} />
      </pattern>
      <clipPath id="strobe-clip">
        <rect x={g.strobe.x} y={g.strobe.y} width={g.strobe.width} height={g.strobe.height} rx={g.strobe.corner} />
      </clipPath>
    </defs>

    <path d={zone} class="fill-brand-blue" opacity={inTune ? 0.35 : 0.18} />
    {#each ticks as tick (tick.cents)}
      <line
        x1={tick.x1}
        y1={tick.y1}
        x2={tick.x2}
        y2={tick.y2}
        class={tick.major ? "stroke-neutral-400" : "stroke-neutral-600"}
        stroke-width={tick.major ? 1.5 : 1}
        stroke-linecap="round"
      />
      {#if tick.major}
        <text x={tick.labelX} y={tick.labelY} text-anchor="middle" font-size={g.labelSize} class="fill-neutral-500 tabular-nums">
          {tick.label}
        </text>
      {/if}
    {/each}

    <line
      x1={needle[0]}
      y1={needle[1]}
      x2={needle[2]}
      y2={needle[3]}
      class={resting ? "stroke-neutral-700" : inTune ? "stroke-brand-blue" : "stroke-paper"}
      opacity={shown.phase === "held" ? 0.4 : 1}
      stroke-width={g.needleWidth}
      stroke-linecap="round"
    />

    {#if resting}
      <text x={g.width / 2} y={g.rest.y} text-anchor="middle" font-size={g.rest.size} class="fill-neutral-500 font-medium tabular-nums">
        {noteName(69)} = {withMinus(referenceView.text)}
      </text>
    {:else}
      <g opacity={shown.phase === "held" ? 0.4 : 1}>
        <text
          x={g.width / 2}
          y={g.note.y}
          text-anchor="middle"
          font-size={g.note.size}
          class="font-semibold {inTune ? 'fill-brand-blue' : 'fill-paper'}"
        >
          {name[1]}<tspan dx="2" font-size={g.note.octaveSize} class={inTune ? "fill-brand-blue" : "fill-neutral-400"}>{name[2]}</tspan>
        </text>
        <text
          x={g.frequency.x}
          y={g.frequency.y}
          text-anchor={g.frequency.anchor}
          font-size={g.frequency.size}
          class="fill-neutral-400 font-medium tabular-nums"
        >
          {shown.frequencyHz.toFixed(2)} Hz
        </text>
        <text
          x={g.cents.x}
          y={g.cents.y}
          text-anchor={g.cents.anchor}
          font-size={g.cents.size}
          class="font-medium tabular-nums {inTune ? 'fill-brand-blue' : 'fill-paper'}"
        >
          {centsText}
        </text>
      </g>
    {/if}

    <g clip-path="url(#strobe-clip)" opacity={shown.phase === "live" ? 1 : 0.4}>
      <rect x={g.strobe.x} y={g.strobe.y} width={g.strobe.width} height={g.strobe.height} class="fill-neutral-800" />
      <rect x={g.strobe.x} y={g.strobe.y} width={g.strobe.width} height={g.strobe.height} fill="url(#strobe)" />
    </g>

    <rect x={g.level.x} y={g.level.y} width={g.level.width} height={g.level.height} rx={g.level.height / 2} class="fill-neutral-800" />
    <rect x={g.level.x} y={g.level.y} width={levelWidth} height={g.level.height} rx={g.level.height / 2} class="fill-neutral-500" />
  </svg>
{/snippet}

<div class="size-full" bind:clientWidth={boxWidth} bind:clientHeight={boxHeight}>
  {@render display(geometry)}
</div>
