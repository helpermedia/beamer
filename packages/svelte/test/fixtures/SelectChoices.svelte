<!-- A select of one option per choice of the parameter. -->
<script lang="ts">
  import type { Parameter } from "@helpermedia/beamer-api";
  import { Select } from "../../src/index";
  import type { SelectState } from "../../src/index";

  let { parameter, record }: { parameter: Parameter; record?: (state: SelectState) => void } = $props();
</script>

<Select {parameter} class="mode">
  {#snippet children(state)}
    <!-- A text node, as the element children are the button and the list. -->
    {record?.(state) ?? ""}
    <button type="button">{state.choices[state.selected]}</button>
    <div>
      {#each state.choices as name (name)}
        <div>{name}</div>
      {/each}
    </div>
  {/snippet}
</Select>
