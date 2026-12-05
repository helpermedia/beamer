// Type tests of the props of Select. Checked by tsc, never run.

import { parameter } from "@helpermedia/beamer-api";
import { Select } from "@helpermedia/beamer-react";

export function Selects() {
  const mode = parameter("mode");
  return (
    <>
      <Select parameter={mode} />
      <Select selected={0} onChange={(index: number) => index} />
      {/* An index that is undefined, as a State field before ready. */}
      <Select selected={undefined} onChange={() => {}} />
      {/* @ts-expect-error A parameter and an index at once. */}
      <Select parameter={mode} selected={0} onChange={() => {}} />
      {/* @ts-expect-error An index without the function that hears a choice. */}
      <Select selected={0} />
      {/* @ts-expect-error Neither a parameter nor an index. */}
      <Select />
      {/* @ts-expect-error An onChange of the div's events, which the select does not take. */}
      <Select parameter={mode} onChange={(event: Event) => event} />
    </>
  );
}
