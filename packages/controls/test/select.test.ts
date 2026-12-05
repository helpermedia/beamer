import { GlobalRegistrator } from "@happy-dom/global-registrator";
import { afterAll, beforeAll, expect, test } from "bun:test";
import { parameter } from "@helpermedia/beamer-api";
import { KEYBOARD_FOCUS_ATTRIBUTE, attachSelect } from "../src/index";
import type { SelectedIndex } from "../src/index";
import { listPosition } from "../src/select-position";
import { installRuntime } from "./runtime";

// The lists shown as popovers. happy-dom has no Popover API, so the test
// stands in for it and notes what the control shows and hides.
const shown = new Set<Element>();

beforeAll(() => {
  GlobalRegistrator.register();
  Object.assign(HTMLElement.prototype, {
    showPopover(this: HTMLElement) {
      if (this.getAttribute("popover") === null) throw new Error("Not a popover");
      shown.add(this);
    },
    hidePopover(this: HTMLElement) {
      if (!this.isConnected) throw new Error("Not connected");
      shown.delete(this);
    },
  });
});
afterAll(() => GlobalRegistrator.unregister());

// A mode of three choices and a continuous gain.
function setup(ready = true) {
  shown.clear();
  return installRuntime(
    [
      { info: { stringId: "mode", name: "Mode", steps: 2, format: "enum", valueTexts: ["Peak", "RMS", "Hold"] }, text: (v) => ["Peak", "RMS", "Hold"][Math.round(v * 2)] },
      { info: { stringId: "gain", name: "Gain" } },
    ],
    ready,
  );
}

// A container with a button and a list of one option per name.
function select(names: string[]) {
  const container = document.createElement("div");
  const button = document.createElement("button");
  const list = document.createElement("div");
  container.append(button, list);
  document.body.append(container);
  addOptions(list, names);
  return { container, button, list, options: () => [...list.children] as HTMLElement[] };
}

function addOptions(list: HTMLElement, names: string[]) {
  for (const name of names) {
    const option = document.createElement("div");
    option.textContent = name;
    list.append(option);
  }
}

// A selected index of the page's own, with the indexes the control set.
function selectedIndex(start: number) {
  let value = start;
  const listeners = new Set<(index: number) => void>();
  const chosen: number[] = [];
  const store: SelectedIndex = {
    get: () => value,
    set: (index) => {
      chosen.push(index);
      push(index);
    },
    subscribe: (callback) => {
      listeners.add(callback);
      callback(value);
      return () => listeners.delete(callback);
    },
  };
  const push = (index: number) => {
    value = index;
    for (const listener of listeners) listener(index);
  };
  return { store, chosen, push };
}

// Dispatch a key and say whether the control took it.
function key(target: Element, name: string, init: KeyboardEventInit = {}): boolean {
  const event = new KeyboardEvent("keydown", { key: name, bubbles: true, cancelable: true, ...init });
  target.dispatchEvent(event);
  return event.defaultPrevented;
}

const active = (options: HTMLElement[]) => options.findIndex((option) => option.hasAttribute("data-active"));
const selectedOf = (options: HTMLElement[]) => options.map((option) => option.getAttribute("aria-selected"));

test("a select gives its button, list and options their roles", () => {
  setup();
  const { container, button, list, options } = select(["Peak", "RMS", "Hold"]);
  attachSelect(container, parameter("mode"));
  expect(button.getAttribute("role")).toBe("combobox");
  expect(button.getAttribute("aria-haspopup")).toBe("listbox");
  expect(button.getAttribute("aria-expanded")).toBe("false");
  expect(button.getAttribute("aria-label")).toBe("Mode");
  // Also on a button element, which WebKit leaves out of the tab order.
  expect(button.getAttribute("tabindex")).toBe("0");
  expect(button.hasAttribute("aria-activedescendant")).toBe(false);
  expect(list.getAttribute("role")).toBe("listbox");
  expect(list.getAttribute("popover")).toBe("manual");
  expect(list.id).not.toBe("");
  expect(button.getAttribute("aria-controls")).toBe(list.id);
  // The list is named as the button is.
  expect(list.getAttribute("aria-label")).toBe("Mode");
  expect(options().map((option) => option.getAttribute("role"))).toEqual(["option", "option", "option"]);
  expect(selectedOf(options())).toEqual(["true", "false", "false"]);
  expect(new Set(options().map((option) => option.id)).size).toBe(3);
  expect(container.hasAttribute("role")).toBe(false);
  expect(shown.has(list)).toBe(false);
});

test("a click opens the list at the selected option and a click on an option chooses it", () => {
  const runtime = setup();
  const { container, button, list, options } = select(["Peak", "RMS", "Hold"]);
  attachSelect(container, parameter("mode"));
  runtime.push("mode", 0.5);
  button.click();
  expect(shown.has(list)).toBe(true);
  expect(container.hasAttribute("data-open")).toBe(true);
  expect(button.getAttribute("aria-expanded")).toBe("true");
  expect(active(options())).toBe(1);
  expect(button.getAttribute("aria-activedescendant")).toBe(options()[1].id);
  expect(document.activeElement).toBe(button);
  expect(list.getAttribute("data-side")).toBe("bottom");

  options()[2].click();
  expect(runtime.calls).toEqual(["begin mode", "set mode 1", "end mode"]);
  expect(shown.has(list)).toBe(false);
  expect(container.hasAttribute("data-open")).toBe(false);
  expect(button.getAttribute("aria-expanded")).toBe("false");
  expect(button.hasAttribute("aria-activedescendant")).toBe(false);
  expect(active(options())).toBe(-1);
  expect(list.hasAttribute("data-side")).toBe(false);
  expect(list.hasAttribute("style")).toBe(false);
  expect(selectedOf(options())).toEqual(["false", "false", "true"]);
});

test("choosing the selected option sets nothing and a second click on the button closes", () => {
  const runtime = setup();
  const { container, button, list, options } = select(["Peak", "RMS", "Hold"]);
  attachSelect(container, parameter("mode"));
  button.click();
  options()[0].click();
  expect(shown.has(list)).toBe(false);
  button.click();
  button.click();
  expect(shown.has(list)).toBe(false);
  expect(runtime.calls).toEqual([]);
});

test("the keys open the list, move through it without wrapping and choose", () => {
  const runtime = setup();
  const { container, button, list, options } = select(["Peak", "RMS", "Hold"]);
  attachSelect(container, parameter("mode"));
  button.focus();
  expect(key(button, "ArrowDown")).toBe(true);
  expect(shown.has(list)).toBe(true);
  expect(active(options())).toBe(0);
  key(button, "ArrowUp");
  expect(active(options())).toBe(0);
  key(button, "ArrowDown");
  key(button, "ArrowDown");
  key(button, "ArrowDown");
  expect(active(options())).toBe(2);
  expect(button.getAttribute("aria-activedescendant")).toBe(options()[2].id);
  // Moving through the list sets nothing.
  expect(runtime.calls).toEqual([]);
  key(button, "Home");
  expect(active(options())).toBe(0);
  key(button, "End");
  expect(active(options())).toBe(2);
  key(button, "PageUp");
  expect(active(options())).toBe(0);
  key(button, "PageDown");
  expect(active(options())).toBe(2);
  key(button, "ArrowUp");
  expect(key(button, "Enter")).toBe(true);
  expect(runtime.calls).toEqual(["begin mode", "set mode 0.5", "end mode"]);
  expect(shown.has(list)).toBe(false);
  expect(button.hasAttribute(KEYBOARD_FOCUS_ATTRIBUTE)).toBe(true);
});

test("Enter, Space, Home and End open a closed list", () => {
  setup();
  const { container, button, list, options } = select(["Peak", "RMS", "Hold"]);
  attachSelect(container, parameter("mode"));
  for (const [name, at] of [["Enter", 0], [" ", 0], ["Home", 0], ["End", 2], ["ArrowUp", 0]] as const) {
    expect(key(button, name)).toBe(true);
    expect(shown.has(list)).toBe(true);
    expect(active(options())).toBe(at);
    key(button, "Escape");
    expect(shown.has(list)).toBe(false);
  }
});

test("Escape closes without a change, Space and Alt with the up arrow choose", () => {
  const runtime = setup();
  const { container, button, list } = select(["Peak", "RMS", "Hold"]);
  attachSelect(container, parameter("mode"));
  key(button, "ArrowDown", { altKey: true });
  expect(shown.has(list)).toBe(true);
  key(button, "ArrowDown");
  expect(key(button, "Escape")).toBe(true);
  expect(shown.has(list)).toBe(false);
  expect(runtime.calls).toEqual([]);

  key(button, "ArrowDown");
  key(button, "ArrowDown");
  key(button, " ");
  expect(runtime.calls).toEqual(["begin mode", "set mode 0.5", "end mode"]);

  key(button, "ArrowDown");
  key(button, "ArrowDown");
  key(button, "ArrowUp", { altKey: true });
  expect(runtime.calls.at(-2)).toBe("set mode 1");
  expect(shown.has(list)).toBe(false);
});

test("Tab chooses and leaves the key to the page, shortcuts are not taken", () => {
  const runtime = setup();
  const { container, button, list } = select(["Peak", "RMS", "Hold"]);
  attachSelect(container, parameter("mode"));
  expect(key(button, "ArrowDown", { metaKey: true })).toBe(false);
  expect(key(button, "p", { altKey: true })).toBe(false);
  expect(key(button, "Tab")).toBe(false);
  expect(shown.has(list)).toBe(false);

  key(button, "End");
  expect(key(button, "Tab")).toBe(false);
  expect(shown.has(list)).toBe(false);
  expect(runtime.calls).toEqual(["begin mode", "set mode 1", "end mode"]);
});

test("Enter and Space are taken with any modifier, as the button clicks itself on them", () => {
  const runtime = setup();
  const { container, button, list } = select(["Peak", "RMS", "Hold"]);
  attachSelect(container, parameter("mode"));
  expect(key(button, "Enter", { ctrlKey: true })).toBe(true);
  expect(shown.has(list)).toBe(true);
  key(button, "ArrowDown");
  expect(key(button, " ", { metaKey: true })).toBe(true);
  expect(shown.has(list)).toBe(false);
  expect(runtime.calls).toEqual(["begin mode", "set mode 0.5", "end mode"]);
});

test("Option with Space is taken: macOS reports it as a no-break space", () => {
  const runtime = setup();
  const { container, button, list } = select(["Peak", "RMS", "Hold"]);
  attachSelect(container, parameter("mode"));
  const space = (type: string) => {
    const event = new KeyboardEvent(type, { key: "\u00a0", code: "Space", altKey: true, bubbles: true, cancelable: true });
    button.dispatchEvent(event);
    return event.defaultPrevented;
  };
  expect(space("keydown")).toBe(true);
  // The button would click itself when the key comes up.
  expect(space("keyup")).toBe(true);
  expect(shown.has(list)).toBe(true);
  key(button, "ArrowDown");
  space("keydown");
  expect(shown.has(list)).toBe(false);
  expect(runtime.calls).toEqual(["begin mode", "set mode 0.5", "end mode"]);
});

test("Space coming up is taken on the button only", () => {
  setup();
  const { container, button, list } = select(["Peak", "RMS", "Hold"]);
  attachSelect(container, parameter("mode"));
  const up = (target: Element, name: string) => {
    const event = new KeyboardEvent("keyup", { key: name, bubbles: true, cancelable: true });
    target.dispatchEvent(event);
    return event.defaultPrevented;
  };
  expect(up(button, " ")).toBe(true);
  expect(up(button, "Enter")).toBe(false);
  expect(up(list, " ")).toBe(false);
});

test("a held Enter or Space acts once", () => {
  const runtime = setup();
  const { container, button, list } = select(["Peak", "RMS", "Hold"]);
  attachSelect(container, parameter("mode"));
  key(button, " ");
  expect(key(button, " ", { repeat: true })).toBe(true);
  expect(shown.has(list)).toBe(true);
  key(button, "ArrowDown");
  key(button, "Enter");
  expect(key(button, "Enter", { repeat: true })).toBe(true);
  expect(shown.has(list)).toBe(false);
  expect(runtime.calls).toEqual(["begin mode", "set mode 0.5", "end mode"]);
});

test("typed characters go to the option that starts with them", () => {
  const runtime = setup();
  const names = ["Linear", "Monotone", "Catmull-Rom", "Natural", "B-spline", "Bezier", "Bend"];
  const { container, button, list, options } = select(names);
  const { store, chosen } = selectedIndex(0);
  attachSelect(container, store);
  // A character opens the list.
  expect(key(button, "n")).toBe(true);
  expect(shown.has(list)).toBe(true);
  expect(active(options())).toBe(3);
  key(button, "Escape");

  // The same character again goes on to the next option with it.
  key(button, "b");
  expect(active(options())).toBe(4);
  key(button, "b");
  expect(active(options())).toBe(5);
  key(button, "b");
  expect(active(options())).toBe(6);
  key(button, "b");
  expect(active(options())).toBe(4);
  key(button, "Escape");

  // Characters typed in a row are one text, in either case.
  key(button, "B");
  key(button, "e");
  key(button, "n");
  expect(active(options())).toBe(6);
  // Nothing starts with what is typed now: the active option stays.
  key(button, "x");
  expect(active(options())).toBe(6);
  key(button, "Enter");
  expect(chosen).toEqual([6]);
  expect(runtime.calls).toEqual([]);
});

test("a press outside, the focus leaving and the window losing focus close without a change", () => {
  const runtime = setup();
  const { container, button, list, options } = select(["Peak", "RMS", "Hold"]);
  const outside = document.createElement("button");
  document.body.append(outside);
  attachSelect(container, parameter("mode"));

  button.click();
  key(button, "ArrowDown");
  options()[1].dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }));
  expect(shown.has(list)).toBe(true);
  outside.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }));
  expect(shown.has(list)).toBe(false);

  button.click();
  button.dispatchEvent(new FocusEvent("focusout", { bubbles: true, relatedTarget: outside }));
  expect(shown.has(list)).toBe(false);

  button.click();
  dispatchEvent(new Event("blur"));
  expect(shown.has(list)).toBe(false);
  expect(runtime.calls).toEqual([]);
});

test("a press in the list or on the button of an open list leaves the focus on the button", () => {
  setup();
  const { container, button, options } = select(["Peak", "RMS", "Hold"]);
  attachSelect(container, parameter("mode"));
  const pressOn = (target: Element) => {
    const press = new MouseEvent("mousedown", { bubbles: true, cancelable: true });
    target.dispatchEvent(press);
    return press.defaultPrevented;
  };
  // Closed, a press on the button focuses it as usual.
  expect(pressOn(button)).toBe(false);
  button.click();
  expect(pressOn(options()[1])).toBe(true);
  // A press that took the focus would close the list before the click,
  // which would open it again.
  expect(pressOn(button)).toBe(true);
});

test("the pointer makes an option active when it moves, not when the list moves under it", () => {
  setup();
  const { container, button, options } = select(["Peak", "RMS", "Hold"]);
  attachSelect(container, parameter("mode"));
  const move = (target: Element, x: number, y: number) =>
    target.dispatchEvent(new PointerEvent("pointermove", { bubbles: true, clientX: x, clientY: y }));
  button.click();
  // The first move only notes where the pointer is.
  move(options()[1], 10, 40);
  expect(active(options())).toBe(0);
  move(options()[2], 10, 64);
  expect(active(options())).toBe(2);
  expect(button.getAttribute("aria-activedescendant")).toBe(options()[2].id);
  // The keys move on; a report at the same place keeps what they chose.
  key(button, "ArrowUp");
  move(options()[2], 10, 64);
  expect(active(options())).toBe(1);
});

test("a change from the host while the list is open moves the selected option, not the active one", () => {
  const runtime = setup();
  const { container, button, list, options } = select(["Peak", "RMS", "Hold"]);
  attachSelect(container, parameter("mode"));
  button.click();
  key(button, "ArrowDown");
  runtime.push("mode", 1);
  expect(selectedOf(options())).toEqual(["false", "false", "true"]);
  expect(active(options())).toBe(1);
  expect(shown.has(list)).toBe(true);
});

test("a select follows a selected index of the page's own", () => {
  const runtime = setup();
  const { container, button, list, options } = select(["Linear", "Monotone", "Bend"]);
  button.setAttribute("aria-label", "Shape");
  const { store, chosen, push } = selectedIndex(1);
  attachSelect(container, store);
  expect(button.getAttribute("aria-label")).toBe("Shape");
  expect(selectedOf(options())).toEqual(["false", "true", "false"]);

  button.click();
  expect(active(options())).toBe(1);
  options()[1].click();
  expect(chosen).toEqual([]);
  button.click();
  options()[2].click();
  expect(chosen).toEqual([2]);
  expect(selectedOf(options())).toEqual(["false", "false", "true"]);
  expect(shown.has(list)).toBe(false);

  // Set by the page: no option for it, so none is selected.
  push(0);
  expect(selectedOf(options())).toEqual(["true", "false", "false"]);
  push(7);
  expect(selectedOf(options())).toEqual(["false", "false", "false"]);
  button.click();
  expect(active(options())).toBe(0);
  expect(runtime.calls).toEqual([]);
});

test("options rendered later count and a list does not open before it can choose", async () => {
  const runtime = setup(false);
  const { container, button, list, options } = select([]);
  const detach = attachSelect(container, parameter("mode"));
  button.click();
  expect(key(button, "ArrowDown")).toBe(false);
  expect(shown.has(list)).toBe(false);

  runtime.init();
  addOptions(list, ["Peak", "RMS", "Hold", "More"]);
  // The observer reports after the change.
  await Promise.resolve();
  expect(button.getAttribute("aria-label")).toBe("Mode");
  expect(options().map((option) => option.getAttribute("role"))).toEqual(["option", "option", "option", "option"]);

  // An option the parameter has no choice for cannot be reached or chosen.
  button.click();
  key(button, "End");
  expect(active(options())).toBe(2);
  options()[3].click();
  expect(runtime.calls).toEqual([]);
  expect(shown.has(list)).toBe(false);

  const gone = options()[1];
  gone.remove();
  await Promise.resolve();
  expect(gone.hasAttribute("role")).toBe(false);
  expect(gone.hasAttribute("aria-selected")).toBe(false);
  expect(gone.id).toBe("");
  detach();
});

test("a continuous parameter gives a select nothing to choose", () => {
  setup();
  const { container, button, list, options } = select(["A", "B"]);
  attachSelect(container, parameter("gain"));
  button.click();
  expect(shown.has(list)).toBe(false);
  expect(selectedOf(options())).toEqual(["false", "false"]);
});

test("a list that leaves the container closes", async () => {
  setup();
  const { container, button, list } = select(["Peak", "RMS", "Hold"]);
  const opened: boolean[] = [];
  attachSelect(container, parameter("mode"), { onOpenChange: (open) => opened.push(open) });
  button.click();
  list.remove();
  await Promise.resolve();
  expect(container.hasAttribute("data-open")).toBe(false);
  expect(button.getAttribute("aria-expanded")).toBe("false");
  expect(opened).toEqual([true, false]);
  expect(list.hasAttribute("popover")).toBe(false);
});

test("a select says when its list opens and closes", () => {
  setup();
  const { container, button } = select(["Peak", "RMS", "Hold"]);
  const opened: boolean[] = [];
  attachSelect(container, parameter("mode"), { onOpenChange: (open) => opened.push(open) });
  button.click();
  key(button, "Escape");
  key(button, "Escape");
  key(button, "Enter");
  key(button, "Enter");
  expect(opened).toEqual([true, false, true, false]);
});

test("a select keeps the author's attributes and detaching removes what it set", () => {
  const runtime = setup();
  const { container, button, list, options } = select(["Peak", "RMS", "Hold"]);
  button.setAttribute("aria-label", "Detector");
  list.id = "modes";
  options()[0].id = "peak";
  const detach = attachSelect(container, parameter("mode"));
  expect(button.getAttribute("aria-label")).toBe("Detector");
  expect(button.getAttribute("aria-controls")).toBe("modes");
  button.click();
  expect(button.getAttribute("aria-activedescendant")).toBe("peak");

  detach();
  expect(shown.has(list)).toBe(false);
  expect(button.getAttributeNames()).toEqual(["aria-label"]);
  expect(list.getAttributeNames()).toEqual(["id"]);
  expect(options().map((option) => option.getAttributeNames())).toEqual([["id"], [], []]);
  expect(container.getAttributeNames()).toEqual([]);
  button.click();
  key(button, "ArrowDown");
  expect(shown.has(list)).toBe(false);
  expect(runtime.calls).toEqual([]);
});

test("a list that is a manual popover in the markup stays one", () => {
  setup();
  const { container, button, list } = select(["Peak", "RMS", "Hold"]);
  list.setAttribute("popover", "manual");
  const detach = attachSelect(container, parameter("mode"));
  button.click();
  expect(shown.has(list)).toBe(true);
  detach();
  expect(shown.has(list)).toBe(false);
  expect(list.getAttribute("popover")).toBe("manual");

  // Another kind of popover would close by itself: the control makes it
  // manual while it is attached.
  const other = select(["Peak", "RMS", "Hold"]);
  other.list.setAttribute("popover", "auto");
  const detachOther = attachSelect(other.container, parameter("mode"));
  expect(other.list.getAttribute("popover")).toBe("manual");
  detachOther();
  expect(other.list.getAttribute("popover")).toBe("auto");
});

test("a button that is no button element gets a tab stop", () => {
  setup();
  const container = document.createElement("div");
  const button = document.createElement("div");
  const list = document.createElement("div");
  container.append(button, list);
  document.body.append(container);
  attachSelect(container, parameter("mode"));
  expect(button.getAttribute("tabindex")).toBe("0");
});

test("a typed text that fits the active option keeps it", () => {
  setup();
  const { container, button, options } = select(["Out 1", "Out 2", "Out 3", "Out 4"]);
  attachSelect(container, selectedIndex(0).store);
  key(button, "o");
  expect(active(options())).toBe(1);
  // "ou" and "out" still fit Out 2: the active option stays.
  key(button, "u");
  key(button, "t");
  expect(active(options())).toBe(1);
});

test("a press on the button of an open list closes it, also when the press takes the focus", () => {
  setup();
  const { container, button, list } = select(["Peak", "RMS", "Hold"]);
  attachSelect(container, parameter("mode"));
  button.click();
  // WebKit takes the focus from a focused button on a press on it, unless
  // the press is default-prevented or the button has a tabindex.
  const press = new MouseEvent("mousedown", { bubbles: true, cancelable: true });
  button.dispatchEvent(press);
  if (!press.defaultPrevented) button.dispatchEvent(new FocusEvent("focusout", { bubbles: true, relatedTarget: null }));
  button.click();
  expect(shown.has(list)).toBe(false);
});

test("an open list whose options went away closes", async () => {
  setup();
  const { container, button, list } = select(["Peak", "RMS", "Hold"]);
  const { store } = selectedIndex(0);
  attachSelect(container, store);
  button.click();
  list.replaceChildren();
  await Promise.resolve();
  expect(shown.has(list)).toBe(false);
  expect(button.getAttribute("aria-expanded")).toBe("false");
});

test("an undefined index selects nothing, as a State field before ready", () => {
  setup();
  const { container, button, options } = select(["Linear", "Bend"]);
  let index: number | undefined;
  const listeners = new Set<(value: number | undefined) => void>();
  attachSelect(container, {
    get: () => index,
    set: () => {},
    subscribe: (callback) => {
      listeners.add(callback);
      callback(index);
      return () => listeners.delete(callback);
    },
  });
  expect(selectedOf(options())).toEqual(["false", "false"]);
  index = 1;
  for (const listener of listeners) listener(index);
  expect(selectedOf(options())).toEqual(["false", "true"]);
  button.click();
  expect(active(options())).toBe(1);
});

test("the list takes the button's label", async () => {
  setup();
  const { container, button, list } = select(["Linear", "Bend"]);
  const { store } = selectedIndex(0);
  button.setAttribute("aria-labelledby", "shape-label");
  const detach = attachSelect(container, store);
  expect(list.getAttribute("aria-labelledby")).toBe("shape-label");
  expect(list.hasAttribute("aria-label")).toBe(false);
  button.removeAttribute("aria-labelledby");
  button.setAttribute("aria-label", "Shape");
  // The control reads the label again when its markup changes.
  list.append(document.createElement("div"));
  await Promise.resolve();
  expect(list.hasAttribute("aria-labelledby")).toBe(false);
  expect(list.getAttribute("aria-label")).toBe("Shape");
  detach();
  expect(list.hasAttribute("aria-label")).toBe(false);
});

test("a list with a label of its own keeps it", () => {
  setup();
  const { container, button, list } = select(["Linear", "Bend"]);
  button.setAttribute("aria-labelledby", "shape-label");
  list.setAttribute("aria-label", "Shapes");
  const detach = attachSelect(container, selectedIndex(0).store);
  expect(list.hasAttribute("aria-labelledby")).toBe(false);
  expect(list.getAttribute("aria-label")).toBe("Shapes");
  detach();
  expect(list.getAttribute("aria-label")).toBe("Shapes");
});

test("closing and detaching remove what listens to the window and the document", () => {
  setup();
  const { container, button, list } = select(["Peak", "RMS", "Hold"]);
  let placed = 0;
  button.getBoundingClientRect = () => {
    placed += 1;
    return rect(40, 100, 120, 24);
  };
  const detach = attachSelect(container, parameter("mode"));
  button.click();
  const opened = placed;
  dispatchEvent(new Event("resize"));
  document.dispatchEvent(new Event("scroll"));
  expect(placed).toBe(opened + 2);
  key(button, "Escape");
  dispatchEvent(new Event("resize"));
  document.dispatchEvent(new Event("scroll"));
  dispatchEvent(new Event("blur"));
  expect(placed).toBe(opened + 2);

  button.click();
  detach();
  const detached = placed;
  dispatchEvent(new Event("resize"));
  document.dispatchEvent(new Event("scroll"));
  document.body.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }));
  expect(placed).toBe(detached);
  expect(shown.has(list)).toBe(false);
});

test("a resize keeps the active option in view in the room it leaves", () => {
  setup();
  const names = Array.from({ length: 40 }, (_, index) => `Option ${index}`);
  const { container, button, list, options } = select(names);
  const height = innerHeight;
  // Options of 20 px; the list's box is as high as its max-height allows.
  options().forEach((option, index) => {
    Object.defineProperty(option, "offsetTop", { value: index * 20, configurable: true });
    Object.defineProperty(option, "offsetHeight", { value: 20, configurable: true });
  });
  Object.defineProperty(list, "scrollHeight", { value: 800, configurable: true });
  Object.defineProperty(list, "clientHeight", { get: () => parseFloat(list.style.maxHeight) || 800, configurable: true });
  button.getBoundingClientRect = () => rect(40, 0, 120, 24);
  list.getBoundingClientRect = () => rect(0, 0, 120, 800);
  Object.defineProperty(window, "innerHeight", { value: 424, configurable: true });
  attachSelect(container, selectedIndex(0).store);
  button.click();
  key(button, "PageDown");
  key(button, "PageDown");
  // Option 20 ends at 420: in view in 400 px of room.
  expect(list.scrollTop).toBe(20);
  Object.defineProperty(window, "innerHeight", { value: 224, configurable: true });
  dispatchEvent(new Event("resize"));
  // 200 px of room now: the list scrolls on so that option 20 shows whole.
  expect(list.scrollTop).toBe(220);
  Object.defineProperty(window, "innerHeight", { value: height, configurable: true });
});

test("a press inside the select closes nothing, also from a shadow tree", () => {
  setup();
  const host = document.createElement("div");
  document.body.append(host);
  const root = host.attachShadow({ mode: "open" });
  const container = document.createElement("div");
  const button = document.createElement("button");
  const list = document.createElement("div");
  container.append(button, list);
  root.append(container);
  addOptions(list, ["Linear", "Bend"]);
  attachSelect(container, selectedIndex(0).store);
  button.click();
  list.children[1].dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, composed: true }));
  expect(shown.has(list)).toBe(true);
  document.body.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }));
  expect(shown.has(list)).toBe(false);
});

test("the open list follows a scroll of the page but not one of its own", () => {
  setup();
  const { container, button, list } = select(["Peak", "RMS", "Hold"]);
  let top = 100;
  button.getBoundingClientRect = () => rect(40, top, 120, 24);
  list.getBoundingClientRect = () => rect(0, 0, 120, 80);
  attachSelect(container, parameter("mode"));
  button.click();
  expect(list.style.top).toBe("124px");
  top = 60;
  list.dispatchEvent(new Event("scroll"));
  expect(list.style.top).toBe("124px");
  document.dispatchEvent(new Event("scroll"));
  expect(list.style.top).toBe("84px");
  key(button, "Escape");
  top = 20;
  document.dispatchEvent(new Event("scroll"));
  expect(list.hasAttribute("style")).toBe(false);
});

test("a content-box list with a frame is capped to the room, frame included", () => {
  setup();
  const { container, button, list } = select(Array.from({ length: 40 }, (_, index) => `Option ${index}`));
  // The button near the top of a viewport 400 high and a list that wants
  // 826 px as a border box: 800 of content, 10 of padding and 3 of border
  // at each side.
  const height = innerHeight;
  Object.defineProperty(window, "innerHeight", { value: 400, configurable: true });
  button.getBoundingClientRect = () => rect(200, 20, 120, 24);
  list.getBoundingClientRect = () => rect(0, 0, 146, 826);
  list.style.padding = "10px";
  list.style.border = "3px solid black";
  list.style.boxSizing = "content-box";
  attachSelect(container, selectedIndex(0).store);
  button.click();
  // 356 px of room under the button for the border box, 330 for the
  // content box. The minimum width leaves the frame out too.
  expect(list.style.maxHeight).toBe("330px");
  expect(list.style.minWidth).toBe("94px");
  Object.defineProperty(window, "innerHeight", { value: height, configurable: true });
});

function rect(left: number, top: number, width: number, height: number): DOMRect {
  return { left, top, width, height, right: left + width, bottom: top + height, x: left, y: top, toJSON: () => ({}) } as DOMRect;
}

const viewport = { width: 760, height: 520 };
const noMargins = { marginTop: 0, marginBottom: 0, marginLeft: 0, marginRight: 0 };

test("the list goes under the button when it fits there", () => {
  const position = listPosition({ left: 40, top: 100, bottom: 124 }, { width: 120, height: 200, ...noMargins }, viewport);
  expect(position).toEqual({ side: "bottom", left: 40, top: 124, maxHeight: null });
});

test("the list goes above the button when it fits only there", () => {
  const position = listPosition({ left: 40, top: 400, bottom: 424 }, { width: 120, height: 200, ...noMargins }, viewport);
  expect(position).toEqual({ side: "top", left: 40, top: 200, maxHeight: null });
});

test("the list takes the side with more room and no more height than is there", () => {
  const below = listPosition({ left: 40, top: 200, bottom: 224 }, { width: 120, height: 400, ...noMargins }, viewport);
  expect(below).toEqual({ side: "bottom", left: 40, top: 224, maxHeight: 296 });
  const above = listPosition({ left: 40, top: 300, bottom: 324 }, { width: 120, height: 400, ...noMargins }, viewport);
  expect(above).toEqual({ side: "top", left: 40, top: 0, maxHeight: 300 });
});

test("the list's margins are the gap to the button and count as room", () => {
  const margins = { marginTop: 4, marginBottom: 4, marginLeft: 0, marginRight: 0 };
  // The margin box starts at the button's edge, so the border box 4 px on.
  const below = listPosition({ left: 40, top: 100, bottom: 124 }, { width: 120, height: 200, ...margins }, viewport);
  expect(below).toEqual({ side: "bottom", left: 40, top: 124, maxHeight: null });
  // 396 px under the button hold a list of 388 px with its margins, not 392.
  const fits = listPosition({ left: 40, top: 100, bottom: 124 }, { width: 120, height: 388, ...margins }, viewport);
  expect(fits.side).toBe("bottom");
  const flips = listPosition({ left: 40, top: 400, bottom: 424 }, { width: 120, height: 200, ...margins }, viewport);
  expect(flips).toEqual({ side: "top", left: 40, top: 192, maxHeight: null });
  const capped = listPosition({ left: 40, top: 100, bottom: 124 }, { width: 120, height: 392, ...margins }, viewport);
  expect(capped).toEqual({ side: "bottom", left: 40, top: 124, maxHeight: 388 });
});

test("a list wider than the room at its right moves left, not past the viewport's edge", () => {
  const moved = listPosition({ left: 700, top: 100, bottom: 124 }, { width: 120, height: 100, ...noMargins }, viewport);
  expect(moved.left).toBe(640);
  const wide = listPosition({ left: 700, top: 100, bottom: 124 }, { width: 900, height: 100, ...noMargins }, viewport);
  expect(wide.left).toBe(0);
});
