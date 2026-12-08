// Options compared by what they hold, so that a new object or list with
// the same options does not attach a control again.

/**
 * Whether two option objects hold the same options: each value the same
 * by `Object.is` (so `Infinity` and `NaN` are kept as they are), a list
 * element by element. A missing option and one given as `undefined` are
 * the same. Any other object counts as the same only when it is the very
 * same object.
 */
export function sameOptions(a: object, b: object): boolean {
  const left = a as Record<string, unknown>;
  const right = b as Record<string, unknown>;
  const keys = new Set([...Object.keys(left), ...Object.keys(right)]);
  for (const key of keys) {
    if (!sameValue(left[key], right[key])) return false;
  }
  return true;
}

/**
 * A copy of `options` with a copy of each list, so that a list the caller
 * changes in place later is not changed in the copy.
 */
export function copyOptions<T extends object>(options: T): T {
  const entries = Object.entries(options).map(([key, value]) => [key, Array.isArray(value) ? [...value] : value]);
  return Object.fromEntries(entries) as T;
}

function sameValue(a: unknown, b: unknown): boolean {
  if (Array.isArray(a) && Array.isArray(b)) {
    return a.length === b.length && a.every((item, index) => Object.is(item, b[index]));
  }
  return Object.is(a, b);
}

/**
 * A function that returns a copy of the options it is given
 * (`copyOptions`), the same copy as last time while the options are the
 * same. A `$derived` of it changes only when an option does. The copy
 * reads every element of a list, so the `$derived` also runs again when
 * a list of `$state` changes in place.
 */
export function keepSameOptions<T extends object>(): (options: T) => T {
  let kept: T | undefined;
  return (options) => {
    const copy = copyOptions(options);
    if (kept === undefined || !sameOptions(kept, copy)) kept = copy;
    return kept;
  };
}
