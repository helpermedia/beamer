/** The button of a select on screen, in CSS pixels from the viewport's corner. */
export interface ButtonBox {
  left: number;
  top: number;
  bottom: number;
}

/** The list of a select as it would be with all the height it wants. */
export interface ListBox {
  /** The width and height of its border box. */
  width: number;
  height: number;
  /** Its margins: the gap to the button above and below, a shift at the sides. */
  marginTop: number;
  marginBottom: number;
  marginLeft: number;
  marginRight: number;
}

/** Where the list of a select goes. */
export interface ListPosition {
  /** The side of the button it opens on. */
  side: "bottom" | "top";
  /** Its `left` and `top` as a fixed box: the corner of its margin box. */
  left: number;
  top: number;
  /** The height it gets when the room is too small for all of it, else null. */
  maxHeight: number | null;
}

/**
 * Where to put the list of a select: under the button, their left edges in
 * line. Above it when the list does not fit below and there is more room
 * above. On either side it gets no more height than the room there is and
 * it moves left as far as it must to stay in the viewport.
 */
export function listPosition(button: ButtonBox, list: ListBox, viewport: { width: number; height: number }): ListPosition {
  const gaps = list.marginTop + list.marginBottom;
  const below = viewport.height - button.bottom;
  const above = button.top;
  const side = list.height + gaps <= below || below >= above ? "bottom" : "top";
  const room = Math.max(0, (side === "bottom" ? below : above) - gaps);
  const height = Math.min(list.height, room);
  const outerWidth = list.width + list.marginLeft + list.marginRight;
  return {
    side,
    left: Math.max(0, Math.min(button.left, viewport.width - outerWidth)),
    top: side === "bottom" ? button.bottom : button.top - height - gaps,
    maxHeight: height < list.height ? height : null,
  };
}
