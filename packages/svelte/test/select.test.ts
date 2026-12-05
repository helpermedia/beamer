import { GlobalRegistrator } from "@happy-dom/global-registrator";
import { afterAll, afterEach, beforeAll, expect, test } from "bun:test";
import { parameter } from "@helpermedia/beamer-api";
import type { Component } from "svelte";
import type { SelectState } from "../src/index";
import { installRuntime } from "../../controls/test/runtime";
import "./svelte";

// The lists shown as popovers. happy-dom has no Popover API, so the test
// stands in for it.
const shown = new Set<Element>();

beforeAll(() => {
  GlobalRegistrator.register();
  Object.assign(HTMLElement.prototype, {
    showPopover(this: HTMLElement) {
      shown.add(this);
    },
    hidePopover(this: HTMLElement) {
      shown.delete(this);
    },
  });
});
afterAll(() => GlobalRegistrator.unregister());

// Svelte reads the DOM globals when it loads, so it loads after happy-dom.
const { flushSync, mount, unmount } = await import("svelte");
const { default: SelectChoices } = await import("./fixtures/SelectChoices.svelte");
const { default: SelectShape } = await import("./fixtures/SelectShape.svelte");

let mounted: Array<Record<string, unknown>> = [];

function render<Props extends Record<string, unknown>>(component: Component<Props, any>, props: Props) {
  const target = document.createElement("div");
  document.body.append(target);
  const app = mount(component, { target, props });
  mounted.push(app);
  flushSync();
  return { target, app };
}

afterEach(() => {
  for (const app of mounted) unmount(app);
  mounted = [];
  flushSync();
  shown.clear();
});

function install(ready = true) {
  return installRuntime(
    [{ info: { stringId: "mode", name: "Mode", steps: 2, value: 0.5, valueTexts: ["A", "B", "C"] }, text: (v: number) => ["A", "B", "C"][Math.round(v * 2)] }],
    ready,
  );
}

// The button, the list and the options of the select in `target`.
function parts(target: HTMLElement) {
  const select = target.firstElementChild as HTMLElement;
  const [button, list] = [...select.children] as HTMLElement[];
  return { select, button, list, options: () => [...list.children] as HTMLElement[] };
}

const selectedOf = (options: HTMLElement[]) => options.map((option) => option.getAttribute("aria-selected"));

test("Select is a div whose button opens a list of the parameter's choices", () => {
  const host = install();
  const seen: SelectState[] = [];
  const { target } = render(SelectChoices, { parameter: parameter("mode"), record: (state: SelectState) => seen.push(state) });
  const { select, button, list, options } = parts(target);
  expect(select.tagName).toBe("DIV");
  expect(select.className).toBe("mode");
  expect(button.getAttribute("role")).toBe("combobox");
  expect(button.getAttribute("aria-label")).toBe("Mode");
  expect(button.textContent).toBe("B");
  expect(list.getAttribute("popover")).toBe("manual");
  expect(selectedOf(options())).toEqual(["false", "true", "false"]);
  expect(seen.at(-1)).toEqual({ choices: ["A", "B", "C"], selected: 1, open: false });

  button.click();
  flushSync();
  expect(shown.has(list)).toBe(true);
  expect(seen.at(-1)?.open).toBe(true);
  options()[2].click();
  flushSync();
  expect(host.calls).toEqual(["begin mode", "set mode 1", "end mode"]);
  expect(shown.has(list)).toBe(false);
  expect(seen.at(-1)).toEqual({ choices: ["A", "B", "C"], selected: 2, open: false });
  expect(button.textContent).toBe("C");
});

test("Select hands no choices and no selected option before ready", () => {
  const host = install(false);
  const seen: SelectState[] = [];
  const { target } = render(SelectChoices, { parameter: parameter("mode"), record: (state: SelectState) => seen.push(state) });
  expect(seen.at(-1)).toEqual({ choices: [], selected: -1, open: false });
  host.init();
  flushSync();
  expect(seen.at(-1)).toEqual({ choices: ["A", "B", "C"], selected: 1, open: false });
  // The options came later and count.
  const { button, list, options } = parts(target);
  return Promise.resolve().then(() => {
    expect(options().map((option) => option.getAttribute("role"))).toEqual(["option", "option", "option"]);
    button.click();
    expect(shown.has(list)).toBe(true);
  });
});

test("Select without a parameter binds the index of the selected option", () => {
  const host = install();
  const chosen: number[] = [];
  const { target, app } = render(SelectShape, { start: 1, chosen: (index: number) => chosen.push(index) });
  const { button, list, options } = parts(target);
  expect(button.getAttribute("aria-label")).toBe("Shape");
  expect(button.textContent).toBe("Monotone");
  expect(selectedOf(options())).toEqual(["false", "true", "false"]);

  button.click();
  flushSync();
  expect(button.hasAttribute("data-open")).toBe(true);
  options()[2].click();
  flushSync();
  expect(chosen).toEqual([2]);
  expect(button.textContent).toBe("Bend");
  expect(selectedOf(options())).toEqual(["false", "false", "true"]);
  expect(button.hasAttribute("data-open")).toBe(false);

  // A new index while the list is open leaves it open.
  button.click();
  (app as unknown as { setIndex: (index: number) => void }).setIndex(0);
  flushSync();
  expect(shown.has(list)).toBe(true);
  expect(selectedOf(options())).toEqual(["true", "false", "false"]);
  expect(button.textContent).toBe("Linear");
  options()[0].click();
  flushSync();
  expect(chosen).toEqual([2]);
  expect(host.calls).toEqual([]);
});

test("Select binds an index that is undefined, as a State field before ready", () => {
  install();
  const { target, app } = render(SelectShape, { start: undefined });
  const { button, options } = parts(target);
  expect(selectedOf(options())).toEqual(["false", "false", "false"]);
  (app as unknown as { setIndex: (index: number) => void }).setIndex(2);
  flushSync();
  expect(selectedOf(options())).toEqual(["false", "false", "true"]);
  expect(button.textContent).toBe("Bend");
});

test("unmounting a Select with its list open closes it", () => {
  install();
  const { target, app } = render(SelectShape, { start: 0 });
  const { button, list } = parts(target);
  button.click();
  expect(shown.has(list)).toBe(true);
  unmount(app);
  mounted = [];
  flushSync();
  expect(shown.has(list)).toBe(false);
});
