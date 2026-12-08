import { useEffect, useEffectEvent, useLayoutEffect, useState, useSyncExternalStore } from "react";
import type { RefObject } from "react";
import { parameter, ready, runtime, senderValue, stateField } from "@helpermedia/beamer-api";
import type {
  BeamerParameterInfo,
  Parameter,
  ParameterId,
  PluginEventData,
  PluginEventName,
  Readable,
  SenderValue,
  StatePath,
  StateValue,
  ValueSenderName,
} from "@helpermedia/beamer-api";
import { attachDial, attachRadioGroup, attachSelect, attachSlider, attachSwitch, attachTextField } from "@helpermedia/beamer-controls";
import type { DialDrag, DialOptions, SelectOptions, SelectedIndex, SliderOptions, TextFieldOptions } from "@helpermedia/beamer-controls";
import type { UncomparableKeys, NoKeyLeft } from "./option-keys.js";
import { copyOptions, sameOptions } from "./same-options.js";

/** A parameter as a component shows it, for one render. */
export interface ParameterView {
  /** The handle, for changes: `parameter.edit()`, `parameter.reset()`, `parameter.typeValue()`. */
  readonly parameter: Parameter;
  /** The normalized value (0 to 1). */
  readonly value: number;
  /** The value as the parameter formats it, without the unit. */
  readonly displayText: string;
  /** The value with its unit, as a host shows it. */
  readonly text: string;
  /** What the runtime knows of it, undefined before `ready`. */
  readonly info: BeamerParameterInfo | undefined;
}

/**
 * The parameter with the string id `id`. The component renders again when
 * the value or its text changes, also when the host automates it.
 */
export function useParameter(id: ParameterId): ParameterView {
  const handle = parameter(id);
  const value = useSyncExternalStore(handle.subscribe, handle.get);
  // The text can change while the normalized value stays, when the plugin
  // answers an edit, so it has a snapshot of its own.
  const displayText = useSyncExternalStore(handle.subscribe, () => handle.displayText());
  const info = useSyncExternalStore(handle.subscribe, () => handle.info);
  return { parameter: handle, value, displayText, text: handle.text(), info };
}

/**
 * The `State` field at `path` and the function that sets it, like
 * `useState`. The value is undefined before `ready`.
 */
export function useStateField<P extends StatePath>(path: P): [StateValue<P> | undefined, (value: StateValue<P>) => void] {
  const field = stateField(path);
  const value = useSyncExternalStore(field.subscribe, field.get);
  return [value, field.set];
}

/**
 * The newest value of the value sender `name`, which the plugin sends from
 * the audio thread. Undefined before the first one.
 */
export function useSenderValue<N extends ValueSenderName>(name: N): SenderValue<N> | undefined {
  const value = senderValue(name);
  return useSyncExternalStore(value.subscribe, value.get);
}

/**
 * Call `handler` with each event `name`: what the plugin emits and the
 * arrays of its stream senders. Events that come before the component
 * mounts are not kept.
 */
export function usePluginEvent<N extends PluginEventName>(name: N, handler: (data: PluginEventData<N>) => void): void {
  // The newest handler, so that a handler defined in the component's body
  // does not subscribe again on every render.
  const onEvent = useEffectEvent(handler);
  useEffect(() => runtime().on(name, (data) => onEvent(data)), [name]);
}

/** Whether the plugin's parameters and State fields have arrived. */
export function useReady(): boolean {
  const [isReady, setReady] = useState(false);
  useEffect(() => {
    let mounted = true;
    ready().then(() => {
      if (mounted) setReady(true);
    });
    return () => {
      mounted = false;
    };
  }, []);
  return isReady;
}

/**
 * The newest value of `readable`, such as the levels of beamer-controls'
 * `fallingLevels`. The component renders again when it changes.
 */
export function useReadable<T>(readable: Readable<T>): T {
  return useSyncExternalStore(readable.subscribe, readable.get);
}

// The hooks below attach a control to an element, each in an effect of its
// own. The caller holds the element in state and hands it over as it is,
// null while there is none:
//
//     const [dial, setDial] = useState<SVGSVGElement | null>(null);
//     useDial(dial, parameter);
//     return <svg ref={setDial} />;
//
// The element is a dependency of the effect, so the control follows it: it
// attaches when the element appears, detaches when it goes and moves when
// another one takes its place, also while the component stays mounted. A
// dial, a select and a text field need the effect: a function that may be
// a new one on every render is an Effect Event, which only the effect of
// its own hook may call. The others have the same shape.
//
// Each hook is a thin layer over an inner one (`useDialControl` under
// `useDial`), which also takes the ref that holds the element. That is for
// the components alone: each renders its one element for as long as it is
// mounted, so its ref holds the element whenever the effect runs. The
// control then attaches in the commit that mounts the element, before the
// effects of a parent run. With the element in state it would attach one
// render later, after them.

/**
 * Where an inner control hook finds its element: the element itself, null
 * while there is none, or the ref that holds it.
 */
export type ElementSource<E extends Element> = E | null | RefObject<E | null>;

// A ref object is told by what it lacks. An element can have a `current`
// of its own: a form has one for a control of that name.
function isRef<E extends Element>(source: E | RefObject<E | null>): source is RefObject<E | null> {
  return !("nodeType" in source);
}

// The element of `source` now. Read in an effect, never while rendering.
function elementOf<E extends Element>(source: ElementSource<E>): E | null {
  if (source === null) return null;
  return isRef(source) ? source.current : source;
}

// A copy of `options` (`copyOptions`), the copy of an earlier render while
// the options are the same (`sameOptions`), so that an effect that depends
// on it runs again only when an option changes. A change is kept in state
// during the render, so React renders again at once with it.
function useSameOptions<T extends object>(options: T): T {
  const [kept, keep] = useState(() => copyOptions(options));
  if (sameOptions(kept, options)) return kept;
  const copy = copyOptions(options);
  keep(copy);
  return copy;
}

/** `useDial` for an element or, in the Dial component, the ref that holds it. */
export function useDialControl(
  source: ElementSource<HTMLElement | SVGElement>,
  target: Parameter,
  options: DialOptions,
): void {
  const { drag, ...rest } = options;
  // The other options are plain values, so their content tells a change
  // from a new object with the same options.
  type _OthersPlain = NoKeyLeft<UncomparableKeys<typeof rest>>;
  const others = useSameOptions(rest);
  // The drag of the newest options, picked for each press.
  const pickDrag = useEffectEvent((event: PointerEvent): DialDrag => {
    return typeof drag === "function" ? drag(event) : (drag ?? "vertical");
  });
  useEffect(() => {
    const element = elementOf(source);
    if (!element) return;
    return attachDial(element, target, { ...others, drag: (event) => pickDrag(event) });
  }, [source, target, others]);
}

/**
 * Make `element` a dial for `target` while it is there: `attachDial` of
 * beamer-controls. Hold the element in state (`ref={setElement}`), null
 * while there is none. It attaches again when the element, the parameter
 * or an option other than `drag` changes. The newest `drag`, a fixed one
 * or a function, is read for each press, so a new one does not end a
 * running drag.
 */
export function useDial(
  element: HTMLElement | SVGElement | null,
  target: Parameter,
  options: DialOptions = {},
): void {
  useDialControl(element, target, options);
}

/** `useSlider` for an element or, in the Slider component, the ref that holds it. */
export function useSliderControl(
  source: ElementSource<HTMLElement | SVGElement>,
  target: Parameter,
  options: SliderOptions,
): void {
  // The options are plain values, so their content tells a change from a
  // new object with the same options.
  type _OptionsPlain = NoKeyLeft<UncomparableKeys<typeof options>>;
  const kept = useSameOptions(options);
  useEffect(() => {
    const element = elementOf(source);
    if (!element) return;
    return attachSlider(element, target, kept);
  }, [source, target, kept]);
}

/**
 * Make `element` a slider for `target` while it is there: `attachSlider`
 * of beamer-controls. Hold the element in state (`ref={setElement}`), null
 * while there is none. It attaches again when the element, the parameter
 * or an option changes.
 */
export function useSlider(
  element: HTMLElement | SVGElement | null,
  target: Parameter,
  options: SliderOptions = {},
): void {
  useSliderControl(element, target, options);
}

/** `useSwitch` for a button or, in the Switch component, the ref that holds it. */
export function useSwitchControl(source: ElementSource<HTMLButtonElement>, target: Parameter): void {
  useEffect(() => {
    const button = elementOf(source);
    if (!button) return;
    return attachSwitch(button, target);
  }, [source, target]);
}

/**
 * Make `button` a switch for `target` while it is there: `attachSwitch` of
 * beamer-controls. Hold the button in state (`ref={setButton}`), null
 * while there is none. It attaches again when the button or the parameter
 * changes.
 */
export function useSwitch(button: HTMLButtonElement | null, target: Parameter): void {
  useSwitchControl(button, target);
}

/** `useRadioGroup` for a container or, in the RadioGroup component, the ref that holds it. */
export function useRadioGroupControl(source: ElementSource<HTMLElement>, target: Parameter): void {
  useEffect(() => {
    const container = elementOf(source);
    if (!container) return;
    return attachRadioGroup(container, target);
  }, [source, target]);
}

/**
 * Make `container` a radio group for `target` while it is there, one
 * choice per child: `attachRadioGroup` of beamer-controls. Hold the
 * container in state (`ref={setContainer}`), null while there is none. It
 * attaches again when the container or the parameter changes. Children
 * rendered later, once the choices are known, count too.
 */
export function useRadioGroup(container: HTMLElement | null, target: Parameter): void {
  useRadioGroupControl(container, target);
}

/** `useSelect` for a container or, in the Select component, the ref that holds it. */
export function useSelectControl(
  source: ElementSource<HTMLElement>,
  target: Parameter | SelectedIndex,
  options: SelectOptions,
): void {
  const { onOpenChange, ...others } = options;
  // Every option is taken above: a new one needs a place in the effect.
  type _OptionsTaken = NoKeyLeft<keyof typeof others>;
  // The function of the newest options.
  const openChanged = useEffectEvent((open: boolean) => onOpenChange?.(open));
  // A layout effect, unlike the other controls: the list is hidden once
  // the control made it a popover, which has to happen before the first
  // paint.
  useLayoutEffect(() => {
    const container = elementOf(source);
    if (!container) return;
    return attachSelect(container, target, { onOpenChange: (open) => openChanged(open) });
  }, [source, target]);
}

/**
 * Make `container` a select for `target` while it is there, its first
 * child the button and its second the list of options: `attachSelect` of
 * beamer-controls. `target` is a discrete parameter or a `SelectedIndex`
 * of the page's own; hold such an object in state or a memo, since another
 * one attaches the control again, which closes an open list. Hold the
 * container in state (`ref={setContainer}`), null while there is none. An
 * `onOpenChange` function may be a new one on every render.
 */
export function useSelect(
  container: HTMLElement | null,
  target: Parameter | SelectedIndex,
  options: SelectOptions = {},
): void {
  useSelectControl(container, target, options);
}

/** `useTextField` for an input or, in the TextField component, the ref that holds it. */
export function useTextFieldControl(
  source: ElementSource<HTMLInputElement>,
  target: Parameter,
  options: TextFieldOptions,
): void {
  const { text, ...rest } = options;
  // The other options are plain values, so their content tells a change
  // from a new object with the same options.
  type _OthersPlain = NoKeyLeft<UncomparableKeys<typeof rest>>;
  const others = useSameOptions(rest);
  // The text of the newest options.
  const shownText = useEffectEvent((shown: Parameter): string => text?.(shown) ?? shown.text());
  useEffect(() => {
    const input = elementOf(source);
    if (!input) return;
    return attachTextField(input, target, { ...others, text: (shown) => shownText(shown) });
  }, [source, target, others]);
}

/**
 * Make `input` the text field of `target` while it is there:
 * `attachTextField` of beamer-controls. Hold the input in state
 * (`ref={setInput}`), null while there is none. It attaches again when the
 * input, the parameter or an option other than `text` changes. The field
 * owns its text, so give the input no `value`. A `text` function may be a
 * new one on every render: the newest is called when the value changes.
 */
export function useTextField(
  input: HTMLInputElement | null,
  target: Parameter,
  options: TextFieldOptions = {},
): void {
  useTextFieldControl(input, target, options);
}
