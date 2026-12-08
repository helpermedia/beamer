// Compile-time checks on the options of a control: that a component
// takes every one (none lands on its element unseen) and that the
// options compared by content (same-options.ts) are plain values.

/**
 * An object literal with every key of `T` and no other, each given or
 * undefined. The keys come from `Required<T>` so that each value keeps
 * its `undefined`, which a `-?` mapping would strip.
 */
export type EveryKeyOf<T> = { [K in keyof Required<T>]: T[K] | undefined };

/** Compiles only when `K` is never; the error names the keys that are left. */
export type NoKeyLeft<K extends never> = K;

/**
 * The keys of `T` whose value `sameOptions` cannot compare by content:
 * anything but a plain value or a list of plain values, such as a
 * function or an object. It counts as the same only when it is the very
 * same one, so one written in the markup would be a new one on every
 * render. The hook would keep it in its state on every render, which
 * React stops as too many renders.
 */
export type UncomparableKeys<T> = {
  [K in keyof T]-?: Exclude<T[K], Plain | readonly Plain[]> extends never ? never : K;
}[keyof T];

// A value `sameOptions` compares by content.
type Plain = string | number | boolean | bigint | null | undefined;
