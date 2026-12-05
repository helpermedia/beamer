<!-- A select without a parameter: the index is the page's own. -->
<script lang="ts">
  import { Select } from "../../src/index";

  const SHAPES = ["Linear", "Monotone", "Bend"];

  let { start, chosen }: { start: number | undefined; chosen?: (index: number) => void } = $props();
  // The prop is where the index starts; `setIndex` changes it later.
  // svelte-ignore state_referenced_locally
  let index = $state(start);

  export function setIndex(next: number) {
    index = next;
  }
</script>

<Select
  bind:selected={
    () => index,
    (next) => {
      // The select sets only indexes; undefined is what a parent may bind.
      if (next !== undefined) chosen?.(next);
      index = next;
    }
  }
>
  {#snippet children({ selected, open })}
    <button type="button" aria-label="Shape" data-open={open ? "" : undefined}>{SHAPES[selected]}</button>
    <div>
      {#each SHAPES as name (name)}
        <div>{name}</div>
      {/each}
    </div>
  {/snippet}
</Select>
