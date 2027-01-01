// What the display is and has, as it tells the app when a session opens,
// and the limits of it and of a text size, which the display keeps to
// when it sends them and the app checks when it receives them.

import {
  type Capabilities as CapabilitiesMessage,
  Capabilities_HourCycle,
  Capabilities_ShortcutModifier,
  type FontMetrics as FontMetricsMessage,
  type TextSizeEvent as TextSizeMessage,
} from "../gen/viewwire/v1/viewwire_pb.js";

/** The names of the features a display can have; see
 * `Capabilities.has`. */
export const Feature = {
  /** The display sends key events while a layer has the keyboard
   * focus. */
  KEYS: "keys",
  /** The display places text with a `cellWidth` on a grid of cells. */
  FIXED_PITCH_TEXT: "fixed-pitch-text",
  /** The display reports the size of text that asks with
   * `reportSize`. */
  TEXT_SIZE_REPORTS: "text-size-reports",
  /** The display draws box drawing, block elements, and Braille in
   * fixed-pitch text as shapes that fill the cell, and honors
   * `cellHeight`. */
  BOX_DRAWING: "box-drawing",
  /** The display reports which button of a pointer went down or up, the
   * buttons held, and the modifiers, and honors `suppressContextMenu`. */
  POINTER_BUTTONS: "pointer-buttons",
  /** The display sends wheel events to layers that ask with
   * `wheelEvents`. */
  WHEEL_EVENTS: "wheel-events",
  /** The display edits layers that set `textField` with its platform's
   * own controls, and sends text field events. */
  TEXT_FIELDS: "text-fields",
  /** The display blurs what is beneath layers that set `backdropBlur`. */
  BACKDROP_BLUR: "backdrop-blur",
  /** The display fills the text of layers that set `textGradient` with
   * it. */
  TEXT_GRADIENTS: "text-gradients",
  /** The display opens the link of a layer that sets `link` when it is
   * tapped. */
  LINKS: "links",
} as const;

export const MAX_FEATURES = 64;
export const MAX_FEATURE_BYTES = 64;
export const MAX_FONTS = 16;
export const MAX_FAMILY_BYTES = 64;
export const MAX_SCREEN_PIXELS_PER_LOGICAL_PIXEL = 16;
export const MAX_PIXELS_PER_INCH = 10_000;
/** The largest metric of a font, in ems. */
export const MAX_EMS = 16;
/** The most bytes of a time zone's name and of a locale's tag. */
export const MAX_NAME_BYTES = 64;
/** The largest tap slop, in logical pixels: the Rust protocol crate's
 * `MAX_TAP_SLOP`. */
export const MAX_TAP_SLOP = 64;
/** The largest width, height, or baseline of a text size. */
export const MAX_TEXT_SIZE = 1e6;

/** The metrics of the font a display uses for a generic family, in ems
 * of it. */
export interface FontMetrics {
  /** The generic family, such as `"monospace"`. */
  readonly family: string;
  /** The advance of "0", which CSS calls `1ch`: a monospace font's
   * cell. */
  readonly zeroAdvance: number;
  readonly ascent: number;
  readonly descent: number;
  /** The line box, which the vertical alignment places, at least
   * `ascent + descent`. */
  readonly lineHeight: number;
}

/** The modifier that the platform's shortcuts are made with, such as the
 * one held with `+` to make text larger: `"meta"`, Command, on macOS,
 * iOS, and iPadOS, `"control"` elsewhere. A display that does not say
 * has `"control"`. */
export type ShortcutModifier = "control" | "meta";

/** Where the user is, as far as the display knows. */
export interface Region {
  /** The time zone of the display's clock, by its IANA name, such as
   * `"Europe/Paris"`. */
  readonly timeZone?: string;
  /** The user's locale, a BCP 47 tag such as `"zh-TW"`. */
  readonly locale?: string;
  /** The first day of the week, numbered as in ISO 8601: 1 is Monday,
   * 7 Sunday. */
  readonly firstDayOfWeek?: number;
  /** Whether the time of day is read on a clock of 12 hours or 24. */
  readonly hourCycle?: 12 | 24;
}

/** How far a pointer may move and still be a tap to the display, in
 * logical pixels, as far as it says. An app that needs the number reads
 * it here and falls back on `TAP_SLOP` or `TOUCH_TAP_SLOP`. */
export interface TapSlops {
  /** For any pointer: a press that moves no farther does not drag a
   * gesture value, and a scroll view's content keeps it. */
  readonly tapSlop?: number;
  /** For a finger or a pen, whose tap brings up the soft keyboard. An
   * app that does not want such a tap to act as a drag moves at least
   * this far before it drags; a pointer event does not say its kind. */
  readonly touchTapSlop?: number;
}

/** What the display is and has, validated. A display that sends none is
 * older than this message: `SceneProxy.capabilities` is then
 * `undefined`, and the app assumes no feature. */
export class Capabilities {
  constructor(
    /** The features of the protocol the display supports, by name, such
     * as those in `Feature`. Names the app does not know come from a
     * newer display. */
    readonly features: readonly string[],
    /** How many pixels of the screen a logical pixel covers along each
     * axis. */
    readonly screenPixelsPerLogicalPixel: number,
    /** The physical density of the screen, in its pixels per inch, if
     * the display knows it. A web display does not. */
    readonly screenPixelsPerInch: number | undefined,
    /** The metrics of the fonts the display uses for the generic
     * families. */
    readonly fonts: readonly FontMetrics[],
    /** The modifier that the platform's shortcuts are made with. */
    readonly shortcutModifier: ShortcutModifier = "control",
    /** Where the user is; what the display does not know is
     * undefined. */
    readonly region: Region = {},
    /** How far a pointer may move and still be a tap; what the display
     * does not say is undefined. */
    readonly tapSlops: TapSlops = {},
  ) {}

  /** Whether the display has the feature named `name`. */
  has(name: string): boolean {
    return this.features.includes(name);
  }

  /** The metrics of the font the display uses for `family`, such as
   * `"monospace"`, if it sent them. */
  font(family: string): FontMetrics | undefined {
    return this.fonts.find((font) => font.family === family);
  }

  /** Logical pixels per inch, if the display knows the screen's
   * physical density. */
  get logicalPixelsPerInch(): number | undefined {
    const ppi = this.screenPixelsPerInch;
    return ppi === undefined
      ? undefined
      : ppi / this.screenPixelsPerLogicalPixel;
  }

  /** Whether `other` says the same. */
  equals(other: Capabilities | undefined): boolean {
    return (
      other !== undefined && JSON.stringify(this) === JSON.stringify(other)
    );
  }

  /** From a validated message. */
  static fromMessage(message: CapabilitiesMessage): Capabilities {
    const fonts = message.fonts.map(
      ({ family, zeroAdvance, ascent, descent, lineHeight }) => ({
        family,
        zeroAdvance,
        ascent,
        descent,
        lineHeight,
      }),
    );
    return new Capabilities(
      [...message.features],
      message.screenPixelsPerLogicalPixel,
      message.screenPixelsPerInch,
      fonts,
      message.shortcutModifier === Capabilities_ShortcutModifier.META
        ? "meta"
        : "control",
      regionOf(message),
      {
        ...(message.tapSlop === undefined ? {} : { tapSlop: message.tapSlop }),
        ...(message.touchTapSlop === undefined
          ? {}
          : { touchTapSlop: message.touchTapSlop }),
      },
    );
  }
}

/** The region a validated message names, without what it leaves
 * unknown. */
function regionOf(message: CapabilitiesMessage): Region {
  const cycles = new Map<number, 12 | 24>([
    [Capabilities_HourCycle.HOUR_CYCLE_12, 12],
    [Capabilities_HourCycle.HOUR_CYCLE_24, 24],
  ]);
  const hourCycle = cycles.get(message.hourCycle);
  return {
    ...(message.timeZone === "" ? {} : { timeZone: message.timeZone }),
    ...(message.locale === "" ? {} : { locale: message.locale }),
    ...(message.firstDayOfWeek === 0
      ? {}
      : { firstDayOfWeek: message.firstDayOfWeek }),
    ...(hourCycle === undefined ? {} : { hourCycle }),
  };
}

const encoder = new TextEncoder();

/** In (0, `max`], written so that NaN is not. */
function within(value: number, max: number): boolean {
  return value > 0 && value <= max;
}

function isFeatureName(name: string): boolean {
  return (
    /^[a-z0-9-]+$/.test(name) &&
    encoder.encode(name).length <= MAX_FEATURE_BYTES
  );
}

function fontError(font: FontMetricsMessage): string | undefined {
  const { family } = font;
  if (family.length > MAX_FAMILY_BYTES || !/^[A-Za-z0-9 -]+$/.test(family)) {
    return "font metrics family";
  }
  const ems = [font.zeroAdvance, font.ascent, font.descent, font.lineHeight];
  if (!ems.every((em) => em >= 0 && em <= MAX_EMS)) {
    return "font metrics";
  }
  // With room for rounding in a display that adds the two.
  if (font.lineHeight + 1e-4 < font.ascent + font.descent) {
    return "font metrics line height";
  }
  return undefined;
}

/** What is wrong with `capabilities`, if they break a limit of the
 * protocol, or `undefined`. The answer names the field. */
export function capabilitiesError(
  capabilities: CapabilitiesMessage,
): string | undefined {
  const { features, fonts } = capabilities;
  if (
    features.length > MAX_FEATURES ||
    !features.every(isFeatureName) ||
    new Set(features).size !== features.length
  ) {
    return "capability features";
  }
  if (
    !within(
      capabilities.screenPixelsPerLogicalPixel,
      MAX_SCREEN_PIXELS_PER_LOGICAL_PIXEL,
    )
  ) {
    return "screen pixels per logical pixel";
  }
  const ppi = capabilities.screenPixelsPerInch;
  if (ppi !== undefined && !within(ppi, MAX_PIXELS_PER_INCH)) {
    return "screen pixels per inch";
  }
  const families = new Set(fonts.map((font) => font.family));
  if (fonts.length > MAX_FONTS || families.size !== fonts.length) {
    return "capability fonts";
  }
  const isName = (name: string, pattern: RegExp) =>
    name === "" ||
    (pattern.test(name) && encoder.encode(name).length <= MAX_NAME_BYTES);
  if (!isName(capabilities.timeZone, /^[A-Za-z0-9/_+-]+$/)) {
    return "capability time zone";
  }
  if (!isName(capabilities.locale, /^[A-Za-z0-9-]+$/)) {
    return "capability locale";
  }
  if (capabilities.firstDayOfWeek > 7) {
    return "capability first day of the week";
  }
  const { tapSlop, touchTapSlop } = capabilities;
  if (tapSlop !== undefined && !within(tapSlop, MAX_TAP_SLOP)) {
    return "capability tap slop";
  }
  if (touchTapSlop !== undefined && !within(touchTapSlop, MAX_TAP_SLOP)) {
    return "capability touch tap slop";
  }
  for (const font of fonts) {
    const error = fontError(font);
    if (error !== undefined) {
      return error;
    }
  }
  return undefined;
}

/** What is wrong with a text size, if it breaks a limit of the protocol,
 * or `undefined`. */
export function textSizeError(size: TextSizeMessage): string | undefined {
  const valid = (value: number) => value >= 0 && value <= MAX_TEXT_SIZE;
  if (size.layerId === 0) {
    return "text size without a layer";
  }
  if (!valid(size.width) || !valid(size.height)) {
    return "text size";
  }
  if (!valid(size.baseline) || size.baseline > size.height) {
    return "text baseline";
  }
  return undefined;
}
