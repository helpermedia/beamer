<!--
  A select, a button that opens a list to choose one option from: a `<div>`
  with `attachSelect`. Its first child is the button, its second the list
  and the list's children are the options in order. For the discrete
  `parameter`, or for a choice of the page's own with `bind:selected` (the
  index). The control shows the list in the top layer and places it at the
  button; the look of all three is the caller's, as is what the button
  shows. The `children` snippet gets the names of the parameter's choices,
  the index of the selected option and whether the list is open. Other
  props go to the `<div>`, `bind:ref` gives it.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import type { Snippet } from "svelte";
  import type { HTMLAttributes } from "svelte/elements";
  import type { Parameter } from "@helpermedia/beamer-api";
  import type { SelectedIndex, SelectOptions } from "@helpermedia/beamer-controls";
  import { select } from "./attachments.js";
  import type { EveryKeyOf } from "./option-keys.js";
  import { parameterView } from "./parameter-view.js";
  import type { SelectState } from "./types.js";

  type Props = Omit<HTMLAttributes<HTMLDivElement>, "children"> & {
    /** The button and the list of options. */
    children?: Snippet<[SelectState]>;
    /** The `<div>`, for `bind:ref`. */
    ref?: HTMLDivElement | null;
  } & (
      | {
          /** The discrete parameter the select sets. */
          parameter: Parameter;
          selected?: undefined;
        }
      | {
          parameter?: undefined;
          /**
           * The index of the selected option, -1 or undefined for none, for
           * a select without a parameter. Bind it: the select sets it when
           * the user chooses. Given without `bind:`, the parent would not
           * hear the choice and the select would show another option than
           * the parent holds.
           */
          selected: number | undefined;
        }
    );

  // No fallback for `selected`: a bound value that is undefined (a `State`
  // field before `ready`) is allowed and selects nothing.
  let { parameter, selected = $bindable(), children, ref = $bindable(null), ...rest }: Props = $props();

  let open = $state(false);
  const view = $derived(parameter ? parameterView(parameter) : undefined);

  // The bound index as the object `attachSelect` takes. It is the same one
  // for as long as the component is mounted, so the control stays attached
  // and an open list stays open when the index changes.
  const listeners = new Set<(index: number) => void>();
  const bound: SelectedIndex = {
    get: () => selected ?? -1,
    set: (index) => (selected = index),
    subscribe: (callback) => {
      listeners.add(callback);
      callback(selected ?? -1);
      return () => listeners.delete(callback);
    },
  };
  $effect(() => {
    const index = selected ?? -1;
    untrack(() => {
      for (const listener of listeners) listener(index);
    });
  });

  const attach = $derived(select(parameter ?? bound, { onOpenChange: (now) => (open = now) } satisfies EveryKeyOf<SelectOptions>));
  // The choices and the selected one (`parameter.choice()` from the value),
  // none before `ready` or for a continuous parameter.
  const shown: SelectState = $derived.by(() => {
    if (!parameter || !view) return { choices: [], selected: selected ?? -1, open };
    const steps = view.info?.steps ?? 0;
    return {
      choices: parameter.choices(),
      selected: steps > 0 ? Math.round(view.value * steps) : -1,
      open,
    };
  });
</script>

<div {...rest} bind:this={ref} {@attach attach}>
  {@render children?.(shown)}
</div>
