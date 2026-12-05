<!--
  The output a drum plays through, as a dropdown on its output parameter:
  Output 1 (the main output) to Output 4, as a channel strip routes its
  output. The button and the list show short names ("Out 1") after the
  strip's "Output" caption, the same for the eye and for a screen reader.
  The look over beamer-svelte's Select, which names the button after the
  parameter ("Kick Output"). The list is a popover that the
  control places at the button, under it or above it near the bottom of
  the window, so it carries the colors of its own: a popover does not
  inherit the page's.
-->
<script lang="ts">
  import type { Parameter } from "@helpermedia/beamer-api";
  import { Select } from "@helpermedia/beamer-svelte";

  let { parameter }: { parameter: Parameter } = $props();

  // The short name of the output at `index`, as the strip shows it.
  const shortName = (index: number) => `Out ${index + 1}`;
</script>

<Select {parameter} class="group/select w-full">
  {#snippet children({ choices, selected })}
    <button
      type="button"
      class="flex h-6 w-full items-center rounded-md bg-panel pr-1 pl-2 text-[0.6875rem] font-medium tabular-nums text-paper ring-1 ring-neutral-800 ring-inset outline-none hover:bg-neutral-800 group-data-[open]/select:bg-neutral-800 data-[keyboard-focus]:outline-2 data-[keyboard-focus]:outline-solid data-[keyboard-focus]:outline-brand-blue"
    >
      {selected >= 0 ? shortName(selected) : ""}
      <!-- An arrow down: the button opens a list. -->
      <svg
        viewBox="0 0 16 16"
        aria-hidden="true"
        class="ml-auto size-3 fill-none stroke-neutral-500"
        stroke-width="1.75"
        stroke-linecap="round"
        stroke-linejoin="round"
      >
        <path d="M4.5 6.5 8 10l3.5-3.5" />
      </svg>
    </button>
    <div class="my-1 rounded-md bg-panel p-0.5 text-neutral-400 shadow-lg ring-1 shadow-black/60 ring-neutral-700 ring-inset">
      {#each choices as name, index (name)}
        <div
          class="group/option flex h-6 items-center rounded pr-1 pl-1.5 text-[0.6875rem] font-medium whitespace-nowrap tabular-nums aria-selected:text-paper data-[active]:bg-neutral-800 data-[active]:text-paper"
        >
          {shortName(index)}
          <!-- A check mark on the output in use. -->
          <svg
            viewBox="0 0 16 16"
            aria-hidden="true"
            class="invisible ml-auto size-3 fill-none stroke-brand-blue group-aria-selected/option:visible"
            stroke-width="1.75"
            stroke-linecap="round"
            stroke-linejoin="round"
          >
            <path d="m3.5 8.5 3 3 6-7" />
          </svg>
        </div>
      {/each}
    </div>
  {/snippet}
</Select>
