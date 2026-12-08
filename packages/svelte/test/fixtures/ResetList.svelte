<!-- A dial whose list of reset gestures a test changes in place: `resetList.add`. -->
<script module lang="ts">
  import type { ResetGesture } from "@helpermedia/beamer-controls";

  export const resetList: { add: (gesture: ResetGesture) => void } = { add: () => {} };
</script>

<script lang="ts">
  import type { Parameter } from "@helpermedia/beamer-api";
  import { Dial } from "../../src/index";

  let { parameter }: { parameter: Parameter } = $props();
  const reset: ResetGesture[] = $state(["ctrl-click"]);
  resetList.add = (gesture) => reset.push(gesture);
</script>

<Dial {parameter} {reset} />
