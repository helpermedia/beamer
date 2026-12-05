import type { Parameter, Readable } from "@helpermedia/beamer-api";
import { Attributes } from "./attributes.js";
import { trackKeyboardFocus } from "./focus.js";
import { listPosition } from "./select-position.js";

/**
 * The selected option of a select that is not bound to a parameter: the
 * index to read and follow and the function that sets it. An index that is
 * undefined or has no option selects none. A `State` field that holds an
 * index has this shape.
 */
export interface SelectedIndex extends Readable<number | undefined> {
  /** Called once with the index of the option the user chose. */
  readonly set: (index: number) => void;
}

/** What a select takes besides its target. */
export interface SelectOptions {
  /** Called with true when the list opens and with false when it closes. */
  onOpenChange?: (open: boolean) => void;
}

// The option the keys or the pointer are at, while the list is open.
const ACTIVE_ATTRIBUTE = "data-active";
// On the container while the list is open.
const OPEN_ATTRIBUTE = "data-open";
// On the open list: the side of the button it opened on.
const SIDE_ATTRIBUTE = "data-side";
// How long typed characters count as one text.
const TYPE_AHEAD_MS = 500;
// The options a page key moves by.
const PAGE_OPTIONS = 10;
// What the control sets on the list's style to place it.
const PLACED_PROPERTIES = ["right", "bottom", "left", "top", "max-height", "min-width"];

// The ids given to lists and options that have none.
let ids = 0;

function isParameter(target: Parameter | SelectedIndex): target is Parameter {
  return "choose" in target;
}

function isSpace(event: KeyboardEvent): boolean {
  return event.key === " " || event.code === "Space";
}

function pixels(length: string): number {
  return parseFloat(length) || 0;
}

/**
 * Make `container` a select, a button that opens a list to choose one
 * option from: for the discrete parameter `target`, or for a selected index
 * of the page's own. The container's first element child is the button, its
 * second the list and the list's element children the options in order, the
 * first for index 0 or the parameter's lowest value. An option holds any
 * markup. It draws nothing; the look stays with the caller, as does what
 * the button shows.
 *
 * The button gets `role="combobox"` and a tabindex unless it has its own,
 * `aria-expanded`, `aria-controls` and, for a parameter, `aria-label` from
 * its name unless it has an `aria-label` or `aria-labelledby`. The list
 * gets `role="listbox"` and the button's label, each option `role="option"`
 * unless they have their own, `aria-selected` on the selected option.
 * Children added later count too.
 *
 * The list is a popover: closed it is not shown, open it lies in the top
 * layer, above the page and outside every box that clips. It is a manual
 * popover while the control is attached; with `popover="manual"` in the
 * markup it is hidden before that too. The control places it under the
 * button, or above it when it does not fit below and there is more room
 * above, no higher than the room there is and at least as wide as the
 * button. It follows the button when the window resizes or the page
 * scrolls. Its vertical margins are the gap to the button. `data-side` on
 * the list says which side it opened on, `data-open` on the container that
 * it is open and `data-active` on an option that the keys or the pointer
 * are at. The focus stays on the button, whose `aria-activedescendant`
 * names the active option.
 *
 * A click on the button, the arrow keys, Enter or Space open the list.
 * Arrows, Home, End, Page Up, Page Down and typed characters move through
 * it. A click on an option, Enter, Space or Tab choose: for a parameter as
 * one undo step in the host. Choosing the selected option sets nothing.
 * Escape, a press outside or the focus leaving close the list without a
 * change. While the button has focus from the keyboard it has the
 * `data-keyboard-focus` attribute.
 *
 * Returns the function that detaches it and removes what it set.
 */
export function attachSelect(container: HTMLElement, target: Parameter, options?: SelectOptions): () => void;
export function attachSelect(container: HTMLElement, target: SelectedIndex, options?: SelectOptions): () => void;
export function attachSelect(container: HTMLElement, target: Parameter | SelectedIndex, options?: SelectOptions): () => void;
export function attachSelect(container: HTMLElement, target: Parameter | SelectedIndex, options: SelectOptions = {}): () => void {
  const attributes = new Attributes();
  const parameter = isParameter(target) ? target : null;

  const buttonOf = () => container.children[0] as HTMLElement | undefined;
  const listOf = () => container.children[1] as HTMLElement | undefined;
  const optionsOf = () => [...(listOf()?.children ?? [])] as HTMLElement[];
  // The options to choose from: for a parameter no more than it has
  // choices, none for a continuous one or before `ready`.
  const count = () => {
    const total = optionsOf().length;
    if (!parameter) return total;
    const steps = parameter.info?.steps ?? 0;
    return steps > 0 ? Math.min(total, steps + 1) : 0;
  };
  // The index of the selected option, -1 while none is.
  const selected = () => {
    const total = count();
    if (total === 0) return -1;
    const index = isParameter(target) ? target.choice() : target.get();
    return index !== undefined && Number.isInteger(index) && index >= 0 && index < total ? index : -1;
  };

  // The list while it is open and the option the keys or the pointer are at.
  let openList: HTMLElement | null = null;
  let active = -1;
  // What the user typed to find an option and the timer that forgets it.
  let typed = "";
  let typedTimer: ReturnType<typeof setTimeout> | undefined;
  // Where the pointer was at its last move over the open list.
  let pointerAt: { x: number; y: number } | null = null;
  // The `popover` attribute each list had before the control made it a
  // manual one: null for none.
  const popoverBefore = new Map<Element, string | null>();

  const identify = (element: Element) => {
    if (!element.id) attributes.own(element, "id", `beamer-select-${++ids}`);
  };
  // A list that is a manual popover in the markup stays as it is.
  const makePopover = (list: Element) => {
    const current = list.getAttribute("popover");
    if (current === "manual") return;
    if (!popoverBefore.has(list)) popoverBefore.set(list, current);
    list.setAttribute("popover", "manual");
  };
  const restorePopover = (list: Element) => {
    if (!popoverBefore.has(list)) return;
    const before = popoverBefore.get(list) ?? null;
    popoverBefore.delete(list);
    if (list.getAttribute("popover") !== "manual") return;
    if (before === null) list.removeAttribute("popover");
    else list.setAttribute("popover", before);
  };
  const forget = (element: Element) => {
    attributes.forget(element);
    element.removeAttribute(ACTIVE_ATTRIBUTE);
    restorePopover(element);
  };

  // The elements this control has seen, so that removed ones lose what it
  // set.
  let seen: Element[] = [];
  const show = () => {
    const button = buttonOf();
    const list = listOf();
    // The open list left the container or lost its options.
    if (openList && (openList !== list || count() === 0)) close();
    const current = optionsOf();
    const present: Element[] = [...current];
    if (button) present.push(button);
    if (list) present.push(list);
    for (const gone of seen) {
      if (!present.includes(gone)) forget(gone);
    }
    seen = present;

    if (openList) active = Math.min(active, count() - 1);
    const chosen = selected();
    current.forEach((option, index) => {
      attributes.fallback(option, "role", "option");
      identify(option);
      attributes.own(option, "aria-selected", String(index === chosen));
      option.toggleAttribute(ACTIVE_ATTRIBUTE, openList !== null && index === active);
    });
    if (button) {
      attributes.fallback(button, "role", "combobox");
      // Also on a button element: without a tabindex WebKit leaves a
      // button out of the tab order and takes the focus from it on a press.
      attributes.fallback(button, "tabindex", "0");
      attributes.own(button, "aria-haspopup", "listbox");
      attributes.own(button, "aria-expanded", String(openList !== null));
      const name = parameter?.info?.name;
      if (name && !button.hasAttribute("aria-labelledby")) attributes.fallback(button, "aria-label", name);
      const activeOption = openList ? current[active] : undefined;
      if (activeOption) attributes.own(button, "aria-activedescendant", activeOption.id);
      else attributes.drop(button, "aria-activedescendant");
    }
    if (list) {
      attributes.fallback(list, "role", "listbox");
      identify(list);
      makePopover(list);
      if (button) attributes.own(button, "aria-controls", list.id);
      // The list is named as the button is, unless it has a label of the
      // author's own.
      const authorLabelled = ["aria-label", "aria-labelledby"].some((name) => list.hasAttribute(name) && !attributes.owns(list, name));
      const labelledBy = authorLabelled ? null : button?.getAttribute("aria-labelledby");
      const label = authorLabelled || labelledBy ? null : button?.getAttribute("aria-label");
      if (labelledBy) attributes.fallback(list, "aria-labelledby", labelledBy);
      else attributes.drop(list, "aria-labelledby");
      if (label) attributes.fallback(list, "aria-label", label);
      else attributes.drop(list, "aria-label");
    }
    container.toggleAttribute(OPEN_ATTRIBUTE, openList !== null);
  };

  // Put the open list under or above the button, as a fixed box in the top
  // layer. Its margins are read with `left` and `top` set, which makes the
  // automatic margins of a popover zero. Measuring needs the list at its
  // full height, which loses how far it was scrolled: that is put back.
  const place = () => {
    const button = buttonOf();
    const list = openList;
    if (!button || !list) return;
    const scrolled = list.scrollTop;
    const style = list.style;
    style.right = "auto";
    style.bottom = "auto";
    style.left = "0px";
    style.top = "0px";
    style.maxHeight = "";
    const box = button.getBoundingClientRect();
    const computed = getComputedStyle(list);
    // The padding and the border a width or a height leaves out, unless
    // the list's box sizing counts them in.
    const outside = (...lengths: string[]) => (computed.boxSizing === "border-box" ? 0 : lengths.reduce((sum, length) => sum + pixels(length), 0));
    const frameWidth = outside(computed.paddingLeft, computed.paddingRight, computed.borderLeftWidth, computed.borderRightWidth);
    const frameHeight = outside(computed.paddingTop, computed.paddingBottom, computed.borderTopWidth, computed.borderBottomWidth);
    style.minWidth = `${Math.max(0, box.width - frameWidth)}px`;
    const size = list.getBoundingClientRect();
    const position = listPosition(
      box,
      {
        width: size.width,
        height: size.height,
        marginTop: pixels(computed.marginTop),
        marginBottom: pixels(computed.marginBottom),
        marginLeft: pixels(computed.marginLeft),
        marginRight: pixels(computed.marginRight),
      },
      { width: innerWidth, height: innerHeight },
    );
    style.left = `${position.left}px`;
    style.top = `${position.top}px`;
    style.maxHeight = position.maxHeight === null ? "" : `${Math.max(0, position.maxHeight - frameHeight)}px`;
    list.setAttribute(SIDE_ATTRIBUTE, position.side);
    list.scrollTop = scrolled;
  };
  const unplace = (list: HTMLElement) => {
    for (const property of PLACED_PROPERTIES) list.style.removeProperty(property);
    if (list.getAttribute("style") === "") list.removeAttribute("style");
    list.removeAttribute(SIDE_ATTRIBUTE);
  };
  // The window resized, the page or a box around the button scrolled: the
  // list follows and the active option stays in view in the room it has
  // now.
  const follow = () => {
    place();
    reveal();
  };
  // A scroll of the list itself moves nothing.
  const onScroll = (event: Event) => {
    if (event.target instanceof Node && openList?.contains(event.target)) return;
    follow();
  };

  // Scroll the list as far as the active option needs to show whole. The
  // first and the last option show with the list's padding beside them.
  const reveal = () => {
    const list = openList;
    const current = optionsOf();
    const option = current[active];
    if (!list || !option) return;
    const top = active === 0 ? 0 : option.offsetTop;
    const bottom = active === current.length - 1 ? list.scrollHeight : option.offsetTop + option.offsetHeight;
    if (top < list.scrollTop) list.scrollTop = top;
    else if (bottom > list.scrollTop + list.clientHeight) list.scrollTop = bottom - list.clientHeight;
  };

  const forgetTyped = () => {
    clearTimeout(typedTimer);
    typed = "";
  };

  // By the event's path: a press inside a shadow tree reaches the document
  // with the tree's host as its target.
  const onOutsidePress = (event: Event) => {
    if (!event.composedPath().includes(container)) close();
  };

  function open(index: number) {
    const list = listOf();
    if (openList || !buttonOf() || !list || count() === 0) return;
    list.showPopover();
    openList = list;
    active = index;
    pointerAt = null;
    place();
    show();
    reveal();
    addEventListener("resize", follow);
    addEventListener("blur", close);
    document.addEventListener("scroll", onScroll, true);
    document.addEventListener("pointerdown", onOutsidePress, true);
    options.onOpenChange?.(true);
  }

  function close() {
    const list = openList;
    if (!list) return;
    openList = null;
    active = -1;
    forgetTyped();
    removeEventListener("resize", follow);
    removeEventListener("blur", close);
    document.removeEventListener("scroll", onScroll, true);
    document.removeEventListener("pointerdown", onOutsidePress, true);
    try {
      list.hidePopover();
    } catch {
      // The list left the page or other code hid it: it is closed already.
    }
    unplace(list);
    show();
    options.onOpenChange?.(false);
  }

  const setActive = (index: number, scroll = true) => {
    const next = Math.max(0, Math.min(count() - 1, index));
    if (next === active) return;
    active = next;
    show();
    if (scroll) reveal();
  };

  // Close after setting the option at `index`, unless it is the selected one.
  const choose = (index: number) => {
    if (index >= 0 && index < count() && index !== selected()) {
      if (isParameter(target)) target.choose(index);
      else target.set(index);
    }
    close();
  };

  // Go to the next option whose text starts with what was typed. The same
  // character typed again goes on to the next option that starts with it.
  const typeAhead = (character: string) => {
    typed += character.toLowerCase();
    clearTimeout(typedTimer);
    typedTimer = setTimeout(forgetTyped, TYPE_AHEAD_MS);
    const names = optionsOf()
      .slice(0, count())
      .map((option) => (option.textContent ?? "").trim().toLowerCase());
    // A text that goes on from what was typed may still fit the active
    // option, so the search starts there; a first or repeated character
    // goes on to the next option.
    const repeated = [...typed].every((one) => one === typed[0]);
    const start = repeated ? active + 1 : active;
    const order = names.map((_, index) => (start + index) % names.length);
    let match = order.find((index) => names[index].startsWith(typed));
    if (match === undefined && repeated) {
      match = order.find((index) => names[index].startsWith(typed[0]));
    }
    if (match !== undefined) setActive(match);
  };

  const inButton = (node: EventTarget | null) => node instanceof Node && (buttonOf()?.contains(node) ?? false);
  const inList = (node: EventTarget | null) => node instanceof Node && (listOf()?.contains(node) ?? false);
  // The option `node` belongs to, or -1.
  const optionAt = (node: EventTarget | null) => optionsOf().findIndex((option) => node instanceof Node && option.contains(node));

  const onKeyDown = (event: KeyboardEvent) => {
    if (!inButton(event.target)) return;
    const { key } = event;
    const arrow = key === "ArrowDown" || key === "ArrowUp";
    // Enter and Space press a button whatever is held with them, so they
    // are taken with every modifier: the button's own click would open or
    // close the list otherwise. Space is told by its code: with Option on
    // a Mac it types a no-break space.
    const press = key === "Enter" || isSpace(event);
    // Other shortcuts with Command, Control or Alt belong to the page. Alt
    // with an arrow opens and closes the list.
    if (!press && (event.metaKey || event.ctrlKey || (event.altKey && !arrow))) return;
    const total = count();
    if (total === 0) return;
    const character = key.length === 1 && !press;
    // A held Enter or Space acts once: its repeats would close and open the
    // list again.
    if (press && event.repeat) {
      event.preventDefault();
      return;
    }

    if (!openList) {
      const chosen = Math.max(0, selected());
      if (press || arrow) open(chosen);
      else if (key === "Home") open(0);
      else if (key === "End") open(total - 1);
      else if (character) {
        open(chosen);
        typeAhead(key);
      } else return;
      event.preventDefault();
      return;
    }

    // Tab chooses and moves the focus on.
    if (key === "Tab") {
      choose(active);
      return;
    }
    if (key === "Escape") close();
    else if (press || (key === "ArrowUp" && event.altKey)) choose(active);
    else if (key === "ArrowDown") setActive(event.altKey ? active : active + 1);
    else if (key === "ArrowUp") setActive(active - 1);
    else if (key === "Home") setActive(0);
    else if (key === "End") setActive(total - 1);
    else if (key === "PageDown") setActive(active + PAGE_OPTIONS);
    else if (key === "PageUp") setActive(active - PAGE_OPTIONS);
    else if (character) typeAhead(key);
    else return;
    event.preventDefault();
  };
  // A button clicks itself when Space comes up; the key opened or chose
  // already.
  const onKeyUp = (event: KeyboardEvent) => {
    if (isSpace(event) && inButton(event.target)) event.preventDefault();
  };
  const onClick = (event: MouseEvent) => {
    if (inButton(event.target)) {
      if (openList) {
        close();
        return;
      }
      open(Math.max(0, selected()));
      // For the keys, where a press does not focus the button by itself.
      buttonOf()?.focus();
      return;
    }
    const index = optionAt(event.target);
    if (openList && index >= 0) choose(index);
  };
  // A press in the list leaves the focus on the button. So does a press on
  // the button while the list is open: a press that took the focus away
  // would close the list before the click, which would open it again.
  const onMouseDown = (event: MouseEvent) => {
    if (inList(event.target) || (openList && inButton(event.target))) event.preventDefault();
  };
  // The pointer makes an option active without scrolling the list under
  // it. Only a move to another place counts: a browser also reports a move
  // when the list scrolls under a pointer at rest, which must not take the
  // active option back from the keys.
  const onPointerMove = (event: PointerEvent) => {
    if (!openList) return;
    const before = pointerAt;
    pointerAt = { x: event.clientX, y: event.clientY };
    if (!before || (before.x === pointerAt.x && before.y === pointerAt.y)) return;
    const index = optionAt(event.target);
    if (index >= 0 && index < count()) setActive(index, false);
  };
  const onFocusOut = (event: FocusEvent) => {
    if (!(event.relatedTarget instanceof Node) || !container.contains(event.relatedTarget)) close();
  };

  const unsubscribe = target.subscribe(show);
  const observer = new MutationObserver(show);
  observer.observe(container, { childList: true, subtree: true });
  const stopFocus = trackKeyboardFocus(container);
  container.addEventListener("keydown", onKeyDown);
  container.addEventListener("keyup", onKeyUp);
  container.addEventListener("click", onClick);
  container.addEventListener("mousedown", onMouseDown);
  container.addEventListener("pointermove", onPointerMove);
  container.addEventListener("focusout", onFocusOut);
  show();

  return () => {
    close();
    container.removeEventListener("keydown", onKeyDown);
    container.removeEventListener("keyup", onKeyUp);
    container.removeEventListener("click", onClick);
    container.removeEventListener("mousedown", onMouseDown);
    container.removeEventListener("pointermove", onPointerMove);
    container.removeEventListener("focusout", onFocusOut);
    stopFocus();
    observer.disconnect();
    unsubscribe();
    for (const element of seen) forget(element);
    container.removeAttribute(OPEN_ATTRIBUTE);
    attributes.clear();
  };
}
