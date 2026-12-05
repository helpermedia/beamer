// Type tests of the props of Select. Checked by svelte-check, never run.

import { parameter } from "@helpermedia/beamer-api";
import { Select } from "@helpermedia/beamer-svelte";
import type { ComponentProps } from "svelte";

type SelectProps = ComponentProps<typeof Select>;

const mode = parameter("mode");

export const props: SelectProps[] = [
  { parameter: mode },
  { selected: 0 },
  // An index that is undefined, as a State field before ready.
  { selected: undefined },
  // @ts-expect-error A parameter and an index at once.
  { parameter: mode, selected: 0 },
  // @ts-expect-error Neither a parameter nor an index.
  {},
];
