import { useImperativeHandle, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";
import type { ComponentPropsWithoutRef, ReactNode, Ref } from "react";
import type { Parameter } from "@helpermedia/beamer-api";
import { dialAngle, thumbPosition } from "@helpermedia/beamer-controls";
import type { DialOptions, SelectedIndex, SelectOptions, SliderOptions, TextFieldOptions } from "@helpermedia/beamer-controls";
import { useDialControl, useRadioGroupControl, useSelectControl, useSliderControl, useSwitchControl, useTextFieldControl } from "./hooks.js";
import type { EveryKeyOf, NoKeyLeft } from "./option-keys.js";

// Unstyled components: each renders one element of its own, with the role,
// the ARIA attributes and the input of a control of beamer-controls. It
// hands the values to draw with to its children. The look stays with the
// caller: its class names, its markup inside, its SVG.

/** Children as they are, or a function of what the control shows. */
type Children<State> = ReactNode | ((state: State) => ReactNode);

function render<State>(children: Children<State>, state: State): ReactNode {
  return typeof children === "function" ? children(state) : children;
}

// The value, the text with its unit and what the runtime knows of
// `parameter`. The component renders again when one of them changes: the
// text can change while the value stays (the plugin answers an edit), the
// info arrives with `ready`.
function useShown(parameter: Parameter) {
  const value = useSyncExternalStore(parameter.subscribe, parameter.get);
  const text = useSyncExternalStore(parameter.subscribe, () => parameter.text());
  const info = useSyncExternalStore(parameter.subscribe, () => parameter.info);
  return { value, text, info };
}

// The component's own element, also in the caller's `ref`. The control
// hook reads it from this ref in its effect: the component renders its one
// element for as long as it is mounted, so the control attaches in the
// commit that mounts it, before the effects of a parent run.
function useElement<E extends Element>(ref: Ref<E> | undefined) {
  const element = useRef<E>(null);
  useImperativeHandle(ref, () => element.current as E, []);
  return element;
}

/** What a dial hands to its children. */
export interface DialState {
  /** The normalized value (0 to 1). */
  value: number;
  /**
   * Where the dial points, in degrees clockwise on screen from the right of
   * its center (`dialAngle` of beamer-controls, with the dial's arc).
   */
  angle: number;
  /** The value with its unit, as a host shows it. */
  text: string;
}

export type DialProps = DialOptions &
  Omit<ComponentPropsWithoutRef<"div">, "children"> & {
    parameter: Parameter;
    /** The drawing of the dial, or a function of the values to draw it with. */
    children?: Children<DialState>;
    ref?: Ref<HTMLDivElement>;
  };

/**
 * A dial for `parameter`: a `<div>` with the input of `attachDial` (drag,
 * wheel, keys, reset) and ARIA's slider role. Draw the dial inside it,
 * filling it: the drag measures the `<div>`. The dial's options are props;
 * other props go to the `<div>`. The newest `drag`, a fixed one or a
 * function, is read for each press, so it may be a new one on every
 * render.
 */
export function Dial({
  parameter,
  children,
  ref,
  drag,
  arcStart,
  arcSweep,
  arcDeadZone,
  dragStep,
  fineFactor,
  keyStep,
  pageStep,
  wheelCap,
  wheelRestMs,
  reset,
  ...rest
}: DialProps) {
  // Every option is taken above, none goes to the `<div>`.
  type _OptionsTaken = NoKeyLeft<Extract<keyof typeof rest, keyof DialOptions>>;
  const element = useElement(ref);
  useDialControl(element, parameter, {
    drag,
    arcStart,
    arcSweep,
    arcDeadZone,
    dragStep,
    fineFactor,
    keyStep,
    pageStep,
    wheelCap,
    wheelRestMs,
    reset,
  } satisfies EveryKeyOf<DialOptions>);
  const { value, text } = useShown(parameter);
  return (
    <div {...rest} ref={element}>
      {render(children, { value, angle: dialAngle(value, arcStart, arcSweep), text })}
    </div>
  );
}

/** What a slider hands to its children. */
export interface SliderState {
  /** The normalized value (0 to 1). */
  value: number;
  /**
   * Where the thumb's center goes, as a part of the slider's length from its
   * low end (`thumbPosition` of beamer-controls, with the slider's
   * `thumbLength`).
   */
  position: number;
  /** The value with its unit, as a host shows it. */
  text: string;
}

export type SliderProps = SliderOptions &
  Omit<ComponentPropsWithoutRef<"div">, "children"> & {
    parameter: Parameter;
    /** The drawing of the slider, or a function of the values to draw it with. */
    children?: Children<SliderState>;
    ref?: Ref<HTMLDivElement>;
  };

/**
 * A slider for `parameter`: a `<div>` with the input of `attachSlider` (the
 * thumb follows the pointer along it, wheel, keys, reset) and ARIA's slider
 * role. The `<div>` is the track: draw the slider inside it, filling it,
 * with the thumb's center at `position` of its length. The slider's options
 * are props; other props go to the `<div>`.
 */
export function Slider({
  parameter,
  children,
  ref,
  orientation,
  thumbLength,
  dragStep,
  fineFactor,
  keyStep,
  pageStep,
  wheelCap,
  wheelRestMs,
  reset,
  ...rest
}: SliderProps) {
  // Every option is taken above, none goes to the `<div>`.
  type _OptionsTaken = NoKeyLeft<Extract<keyof typeof rest, keyof SliderOptions>>;
  const element = useElement(ref);
  useSliderControl(element, parameter, {
    orientation,
    thumbLength,
    dragStep,
    fineFactor,
    keyStep,
    pageStep,
    wheelCap,
    wheelRestMs,
    reset,
  } satisfies EveryKeyOf<SliderOptions>);
  const { value, text } = useShown(parameter);
  return (
    <div {...rest} ref={element}>
      {render(children, { value, position: thumbPosition(value, thumbLength), text })}
    </div>
  );
}

/** What a switch hands to its children. */
export interface SwitchState {
  /** Whether the switch is on: from the middle of the range up. */
  checked: boolean;
}

export type SwitchProps = Omit<ComponentPropsWithoutRef<"button">, "children" | "type"> & {
  parameter: Parameter;
  /** The switch's name and look, or a function of whether it is on. */
  children?: Children<SwitchState>;
  ref?: Ref<HTMLButtonElement>;
};

/**
 * A switch for the on and off `parameter`: a `<button>` with `attachSwitch`
 * (`role="switch"`, `aria-checked` for the style of the on state, each
 * click one undo step). Its text is its name. Other props go to the
 * `<button>`.
 */
export function Switch({ parameter, children, ref, ...rest }: SwitchProps) {
  const element = useElement(ref);
  useSwitchControl(element, parameter);
  const { value } = useShown(parameter);
  return (
    <button {...rest} type="button" ref={element}>
      {render(children, { checked: value >= 0.5 })}
    </button>
  );
}

/** What a radio group hands to its children. */
export interface RadioGroupState {
  /** The display text of each choice, from the lowest value up. */
  choices: string[];
  /** The index of the checked choice, -1 before `ready` or for a continuous parameter. */
  checked: number;
}

export type RadioGroupProps = Omit<ComponentPropsWithoutRef<"div">, "children"> & {
  parameter: Parameter;
  /**
   * One button per choice, the first for the lowest value: names of the
   * parameter's choices or names of one's own.
   */
  children?: Children<RadioGroupState>;
  ref?: Ref<HTMLDivElement>;
};

/**
 * A radio group for the discrete `parameter`: a `<div>` with
 * `attachRadioGroup`. Its children become its radios, one per choice in
 * order (`aria-checked` on the checked one, arrow keys, one tab stop).
 * Other props go to the `<div>`.
 */
export function RadioGroup({ parameter, children, ref, ...rest }: RadioGroupProps) {
  const element = useElement(ref);
  useRadioGroupControl(element, parameter);
  const { info } = useShown(parameter);
  const discrete = (info?.steps ?? 0) > 0;
  return (
    <div {...rest} ref={element}>
      {render(children, {
        choices: parameter.choices(),
        checked: discrete ? parameter.choice() : -1,
      })}
    </div>
  );
}

/** What a select hands to its children. */
export interface SelectState {
  /** The display text of each choice of the parameter, from the lowest value up. Empty without a parameter. */
  choices: string[];
  /**
   * The index of the selected option: for a parameter -1 before `ready` or
   * for a continuous one, without a parameter the `selected` it was given,
   * -1 for undefined.
   */
  selected: number;
  /** Whether the list is open. */
  open: boolean;
}

type SelectElementProps = Omit<ComponentPropsWithoutRef<"div">, "children" | "onChange"> & {
  /** The button and the list of options, or a function of what the select shows. */
  children?: Children<SelectState>;
  ref?: Ref<HTMLDivElement>;
};

export type SelectProps = SelectElementProps &
  (
    | {
        /** The discrete parameter the select sets. */
        parameter: Parameter;
        selected?: undefined;
        onChange?: undefined;
      }
    | {
        parameter?: undefined;
        /**
         * The index of the selected option, -1 or undefined for none, for a
         * select without a parameter: a `State` field of an index fits
         * before `ready` too.
         */
        selected: number | undefined;
        /** Called with the index of the option the user chose. */
        onChange: (index: number) => void;
      }
  );

// A select without a parameter has no choices to name.
const NO_CHOICES: string[] = [];

// The `selected` and `onChange` of a select without a parameter as the
// object `attachSelect` takes. It stays the same one for as long as the
// component is mounted, so the control stays attached and an open list
// stays open when the props change.
function useSelectedIndex(selected: number | undefined, onChange: (index: number) => void): SelectedIndex {
  const [held] = useState(() => {
    let index = selected;
    let changed = onChange;
    const listeners = new Set<(index: number | undefined) => void>();
    const store: SelectedIndex = {
      get: () => index,
      set: (chosen) => changed(chosen),
      subscribe: (callback) => {
        listeners.add(callback);
        callback(index);
        return () => listeners.delete(callback);
      },
    };
    const update = (nextIndex: number | undefined, nextChanged: (index: number) => void) => {
      changed = nextChanged;
      if (nextIndex === index) return;
      index = nextIndex;
      for (const listener of listeners) listener(index);
    };
    return { store, update };
  });
  useLayoutEffect(() => held.update(selected, onChange));
  return held.store;
}

// The `<div>` of a select for `target`, with what its children get.
function SelectElement({
  target,
  choices,
  selected,
  children,
  ref,
  ...rest
}: SelectElementProps & { target: Parameter | SelectedIndex; choices: string[]; selected: number }) {
  const element = useElement(ref);
  const [open, setOpen] = useState(false);
  useSelectControl(element, target, { onOpenChange: setOpen } satisfies EveryKeyOf<SelectOptions>);
  return (
    <div {...rest} ref={element}>
      {render(children, { choices, selected, open })}
    </div>
  );
}

function ParameterSelect({ parameter, ...rest }: SelectElementProps & { parameter: Parameter }) {
  const { info } = useShown(parameter);
  const discrete = (info?.steps ?? 0) > 0;
  return <SelectElement {...rest} target={parameter} choices={parameter.choices()} selected={discrete ? parameter.choice() : -1} />;
}

function IndexSelect({ selected, onChange, ...rest }: SelectElementProps & { selected: number | undefined; onChange: (index: number) => void }) {
  const target = useSelectedIndex(selected, onChange);
  return <SelectElement {...rest} target={target} choices={NO_CHOICES} selected={selected ?? -1} />;
}

/**
 * A select, a button that opens a list to choose one option from: a `<div>`
 * with `attachSelect`. Its first child is the button, its second the list
 * and the list's children are the options in order. For the discrete
 * `parameter`, or for a choice of the page's own with `selected` (the
 * index) and `onChange`. The control shows the list in the top layer and
 * places it at the button; the look of all three is the caller's, as is
 * what the button shows. Other props go to the `<div>`.
 */
export function Select(props: SelectProps) {
  if (props.parameter) {
    const { parameter, selected: _selected, onChange: _onChange, ...rest } = props;
    return <ParameterSelect {...rest} parameter={parameter} />;
  }
  const { parameter: _parameter, selected, onChange, ...rest } = props;
  return <IndexSelect {...rest} selected={selected} onChange={onChange} />;
}

export type TextFieldProps = TextFieldOptions &
  Omit<ComponentPropsWithoutRef<"input">, "children" | "value" | "defaultValue" | "type" | "readOnly"> & {
    parameter: Parameter;
    ref?: Ref<HTMLInputElement>;
  };

/**
 * The text field of `parameter`: an `<input>` with `attachTextField`.
 * Closed it shows the value (`text`, the value with its unit by default), a
 * click (or a double click, with `open: "double-click"`) opens it to type
 * one. The field owns its text and whether it is read-only. A `text`
 * function may be a new one on every render. Other props go to the
 * `<input>`; its `ref` can open it with `openTextField`.
 */
export function TextField({ parameter, ref, text, open, ...rest }: TextFieldProps) {
  // Every option is taken above, none goes to the `<input>`.
  type _OptionsTaken = NoKeyLeft<Extract<keyof typeof rest, keyof TextFieldOptions>>;
  const element = useElement(ref);
  useTextFieldControl(element, parameter, { text, open } satisfies EveryKeyOf<TextFieldOptions>);
  return <input {...rest} type="text" ref={element} />;
}
