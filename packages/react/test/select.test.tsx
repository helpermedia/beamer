import { GlobalRegistrator } from "@happy-dom/global-registrator";
import { afterAll, beforeAll, beforeEach, expect, test } from "bun:test";
import { parameter } from "@helpermedia/beamer-api";
import type { SelectedIndex } from "@helpermedia/beamer-controls";
import type { SelectState } from "../src/index";
import { calls, install, push } from "./runtime";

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

// React reads the DOM globals when it loads, so it loads after happy-dom.
const { act, createRef, useMemo, useState } = await import("react");
const { createRoot } = await import("react-dom/client");
const { Select, useSelect } = await import("../src/index");

// React warns outside its test environment unless told it is one.
(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function mount() {
  const container = document.createElement("div");
  document.body.append(container);
  const root = createRoot(container);
  return {
    container,
    render: (element: React.ReactNode) => act(() => root.render(element)),
    unmount: () => act(() => root.unmount()),
  };
}

// The button, the list and the options of the select in `container`.
function parts(container: HTMLElement) {
  const select = container.firstElementChild as HTMLElement;
  const [button, list] = [...select.children] as HTMLElement[];
  return { select, button, list, options: [...list.children] as HTMLElement[] };
}

const SHAPES = ["Linear", "Monotone", "Bend"];

beforeEach(() => {
  shown.clear();
  install();
});

test("Select is a div whose button opens a list of the parameter's choices", () => {
  const seen: SelectState[] = [];
  const ref = createRef<HTMLDivElement>();
  const { container, render, unmount } = mount();
  render(
    <Select parameter={parameter("mode")} ref={ref} className="mode">
      {(state) => {
        seen.push(state);
        return (
          <>
            <button type="button">{state.choices[state.selected]}</button>
            <div>
              {state.choices.map((name) => (
                <div key={name}>{name}</div>
              ))}
            </div>
          </>
        );
      }}
    </Select>,
  );
  const { select, button, list, options } = parts(container);
  expect(ref.current).toBe(select as HTMLDivElement);
  expect(select.tagName).toBe("DIV");
  expect(select.className).toBe("mode");
  expect(button.getAttribute("role")).toBe("combobox");
  expect(button.getAttribute("aria-label")).toBe("Mode");
  expect(button.textContent).toBe("B");
  expect(list.getAttribute("popover")).toBe("manual");
  expect(options.map((option) => option.getAttribute("aria-selected"))).toEqual(["false", "true", "false"]);
  expect(seen.at(-1)).toEqual({ choices: ["A", "B", "C"], selected: 1, open: false });

  act(() => button.click());
  expect(shown.has(list)).toBe(true);
  expect(seen.at(-1)?.open).toBe(true);
  act(() => options[2].click());
  expect(calls).toEqual(["begin", "set mode 1", "end"]);
  expect(shown.has(list)).toBe(false);
  expect(seen.at(-1)).toEqual({ choices: ["A", "B", "C"], selected: 2, open: false });
  expect(button.textContent).toBe("C");
  unmount();
});

test("Select hands no choices and no selected option before ready", () => {
  install(false);
  const seen: SelectState[] = [];
  const { render, unmount } = mount();
  render(
    <Select parameter={parameter("mode")}>
      {(state) => {
        seen.push(state);
        return null;
      }}
    </Select>,
  );
  expect(seen.at(-1)).toEqual({ choices: [], selected: -1, open: false });
  act(() => push.init());
  expect(seen.at(-1)).toEqual({ choices: ["A", "B", "C"], selected: 1, open: false });
  unmount();
});

test("Select without a parameter follows selected and calls the newest onChange", () => {
  // The choice with the index of the render whose `onChange` heard it.
  const chosen: string[] = [];
  let setIndex: (index: number) => void = () => {};
  function Shape() {
    const [index, set] = useState(1);
    setIndex = set;
    // A new function on every render.
    return (
      <Select selected={index} onChange={(next) => chosen.push(`${next} at ${index}`)}>
        <button type="button" aria-label="Shape">
          {SHAPES[index]}
        </button>
        <div>
          {SHAPES.map((name) => (
            <div key={name}>{name}</div>
          ))}
        </div>
      </Select>
    );
  }
  const { container, render, unmount } = mount();
  render(<Shape />);
  const { select, button, list, options } = parts(container);
  expect(select.hasAttribute("selected")).toBe(false);
  expect(button.getAttribute("aria-label")).toBe("Shape");
  expect(options.map((option) => option.getAttribute("aria-selected"))).toEqual(["false", "true", "false"]);

  // The page keeps the index: the select shows what it is given.
  act(() => button.click());
  act(() => options[2].click());
  expect(chosen).toEqual(["2 at 1"]);
  expect(options.map((option) => option.getAttribute("aria-selected"))).toEqual(["false", "true", "false"]);

  // A new index while the list is open leaves it open.
  act(() => button.click());
  act(() => setIndex(0));
  expect(shown.has(list)).toBe(true);
  expect(options.map((option) => option.getAttribute("aria-selected"))).toEqual(["true", "false", "false"]);
  expect(button.textContent).toBe("Linear");
  act(() => options[0].click());
  expect(chosen).toEqual(["2 at 1"]);
  act(() => button.click());
  act(() => options[2].click());
  expect(chosen).toEqual(["2 at 1", "2 at 0"]);
  expect(calls).toEqual([]);
  unmount();
});

test("Select without a parameter takes an undefined index, as a State field before ready", () => {
  const seen: SelectState[] = [];
  const { container, render, unmount } = mount();
  const shape = (selected: number | undefined) => (
    <Select selected={selected} onChange={() => {}}>
      {(state) => {
        seen.push(state);
        return (
          <>
            <button type="button" aria-label="Shape" />
            <div>
              {SHAPES.map((name) => (
                <div key={name}>{name}</div>
              ))}
            </div>
          </>
        );
      }}
    </Select>
  );
  render(shape(undefined));
  const { options } = parts(container);
  expect(seen.at(-1)?.selected).toBe(-1);
  expect(options.map((option) => option.getAttribute("aria-selected"))).toEqual(["false", "false", "false"]);
  render(shape(2));
  expect(seen.at(-1)?.selected).toBe(2);
  expect(options.map((option) => option.getAttribute("aria-selected"))).toEqual(["false", "false", "true"]);
  unmount();
});

test("unmounting a Select with its list open closes it", () => {
  const { container, render, unmount } = mount();
  render(
    <Select selected={0} onChange={() => {}}>
      <button type="button" />
      <div>
        <div>One</div>
      </div>
    </Select>,
  );
  const { button, list } = parts(container);
  act(() => button.click());
  expect(shown.has(list)).toBe(true);
  unmount();
  expect(shown.has(list)).toBe(false);
});

test("useSelect makes the caller's markup a select and tells when the list opens", () => {
  // Each change with the count of changes the render that heard it knew.
  const opened: string[] = [];
  const chosen: number[] = [];
  function Shape() {
    const [container, setContainer] = useState<HTMLDivElement | null>(null);
    const [index, setIndex] = useState(0);
    const [changes, setChanges] = useState(0);
    const [listeners] = useState(() => new Set<(index: number) => void>());
    const target = useMemo<SelectedIndex>(
      () => ({
        get: () => 0,
        set: (next) => {
          chosen.push(next);
          setIndex(next);
        },
        subscribe: (callback) => {
          listeners.add(callback);
          callback(0);
          return () => listeners.delete(callback);
        },
      }),
      [listeners],
    );
    // A new function on every render, with a render for every change.
    useSelect(container, target, {
      onOpenChange: (open) => {
        opened.push(`${open} at ${changes}`);
        setChanges(changes + 1);
      },
    });
    return (
      <div ref={setContainer} data-index={index}>
        <button type="button" />
        <div>
          {SHAPES.map((name) => (
            <div key={name}>{name}</div>
          ))}
        </div>
      </div>
    );
  }
  const { container, render, unmount } = mount();
  render(<Shape />);
  const { select, button, list, options } = parts(container);
  expect(button.getAttribute("role")).toBe("combobox");
  act(() => button.click());
  // The component rendered again with another `onOpenChange`: still open.
  expect(shown.has(list)).toBe(true);
  act(() => options[1].click());
  expect(chosen).toEqual([1]);
  expect(select.getAttribute("data-index")).toBe("1");
  expect(opened).toEqual(["true at 0", "false at 1"]);
  expect(shown.has(list)).toBe(false);
  unmount();
  expect(button.hasAttribute("role")).toBe(false);
});
