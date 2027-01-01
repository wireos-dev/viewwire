// The checks the SDK makes before it sends a layer's properties write the
// display's limits again; from a fixed seed, they must pass exactly what
// the display's own scene takes.

import { expect, test } from "bun:test";
import { create } from "@bufbuild/protobuf";
import {
  LayerPropertiesSchema,
  type LayerProperties,
  TransactionSchema,
} from "../gen/viewwire/v1/viewwire_pb.js";
import { checkProps } from "../src/checks.ts";
import { Display } from "./display.ts";
import { encode } from "./helpers.ts";

/** Values at and around every limit the checks know, and some that no
 * limit takes. */
const NUMBERS = [
  Number.NaN,
  Number.POSITIVE_INFINITY,
  -1.1e6,
  -1,
  -0,
  0,
  0.5,
  0.9,
  0.95,
  1,
  1.5,
  10,
  10.5,
  16,
  16.5,
  100,
  100.5,
  1000,
  1000.5,
  1024,
  1025,
  1e6,
  1.1e6,
  4096,
];

const URLS = [
  "",
  "/a.png",
  "//host/a.png",
  "a.png",
  "/a\\b",
  "/é",
  "/ a",
  `/${"a".repeat(2047)}`,
  `/${"a".repeat(2048)}`,
];

const LINKS = [
  "",
  "https://github.com/wireos-dev/wireos",
  "https://example.com",
  "https://example.com/@me",
  "https://",
  "https:///a",
  "https://a@example.com",
  "https:\\\\example.com",
  "https://example.com/é",
  "https://example.com/ a",
  "http://example.com",
  "javascript:alert(1)",
  "HTTPS://example.com",
  `https://example.com/${"a".repeat(2048 - 20)}`,
  `https://example.com/${"a".repeat(2048 - 19)}`,
];

const FAMILIES = [
  "sans-serif",
  "Noto Sans",
  "a".repeat(64),
  "a".repeat(65),
  "a_b",
  "é",
];

/** SplitMix64's step in 32 bits, to pick from the lists above. */
function random(seed: number): (n: number) => number {
  let state = seed >>> 0;
  return (n) => {
    state = (state + 0x9e3779b9) >>> 0;
    let z = state;
    z = Math.imul(z ^ (z >>> 16), 0x85ebca6b) >>> 0;
    z = Math.imul(z ^ (z >>> 13), 0xc2b2ae35) >>> 0;
    return ((z ^ (z >>> 16)) >>> 0) % n;
  };
}

function pick<T>(below: (n: number) => number, list: readonly T[]): T {
  return list[below(list.length)] as T;
}

/** Properties with one group of values the checks look at, in which one
 * value is from the lists above and the others are valid, so that each
 * limit decides alone. */
function randomProps(below: (n: number) => number): LayerProperties {
  const n = () => pick(below, NUMBERS);
  // `v(i, valid)` is a value from NUMBERS for the one field picked of
  // `count`, and `valid` for the others.
  const vary = (count: number) => {
    const which = below(count);
    return (i: number, valid: number) => (i === which ? n() : valid);
  };
  const white = { red: 1, green: 1, blue: 1, alpha: 1 };
  switch (below(16)) {
    case 0: {
      const v = vary(2);
      return create(LayerPropertiesSchema, {
        frame: { x: v(0, 0), y: 0, width: v(1, 10), height: 1 },
      });
    }
    case 1:
      return create(LayerPropertiesSchema, { opacity: n() });
    case 2: {
      const v = vary(2);
      const color = { red: v(0, 1), green: 0.5, blue: 0.5, alpha: v(1, 1) };
      return create(LayerPropertiesSchema, { backgroundColor: color });
    }
    case 3: {
      const v = vary(3);
      return create(LayerPropertiesSchema, {
        transform: { translateZ: v(0, 0), scaleX: v(1, 1), anchorY: v(2, 0.5) },
      });
    }
    case 4:
      return create(LayerPropertiesSchema, { childPerspective: n() });
    case 5: {
      const v = vary(4);
      return create(LayerPropertiesSchema, {
        shadow: {
          offsetX: v(0, 0),
          radius: v(1, 4),
          color: { red: v(2, 0), green: 0, blue: 0, alpha: v(3, 1) },
        },
      });
    }
    case 6: {
      const v = vary(4);
      return create(LayerPropertiesSchema, {
        childLight: {
          directionZ: v(0, 1),
          diffuse: v(1, 1),
          shininess: v(2, 10),
          highlightBrightness: v(3, 1),
        },
      });
    }
    case 7:
      return create(LayerPropertiesSchema, { cornerRadius: n() });
    case 8: {
      const v = vary(4);
      return create(LayerPropertiesSchema, {
        backgroundGradient: {
          stops: [
            { position: v(0, 0), color: white },
            { position: v(1, 1), color: white },
          ],
          shape: {
            case: "radial",
            value: {
              centerX: v(2, 0.5),
              centerY: 0.5,
              radiusX: v(3, 0.5),
              radiusY: 0.5,
            },
          },
        },
      });
    }
    case 9: {
      const v = vary(2);
      return create(LayerPropertiesSchema, {
        subtreeEffect: {
          kind: {
            case: "lens",
            value: { strength: v(0, 0.5), radiusX: v(1, 0.5) },
          },
        },
      });
    }
    case 10:
      return create(LayerPropertiesSchema, { backdropBlur: n() });
    case 11: {
      const v = vary(2);
      return create(LayerPropertiesSchema, {
        text: { content: "Hi", cellWidth: v(0, 8), cellHeight: v(1, 16) },
      });
    }
    case 12: {
      const which = below(3);
      return create(LayerPropertiesSchema, {
        text: {
          content: "Hi",
          font: {
            family: which === 0 ? pick(below, FAMILIES) : "sans-serif",
            size: which === 1 ? n() : 16,
            weight: which === 2 ? pick(below, [0, 400, 1000, 1001]) : 400,
          },
        },
      });
    }
    case 13:
      return create(LayerPropertiesSchema, {
        backgroundImage: { url: pick(below, URLS) },
      });
    case 14:
      return create(LayerPropertiesSchema, { link: pick(below, LINKS) });
    default:
      return create(LayerPropertiesSchema, {
        text: { content: "x".repeat(pick(below, [4096, 4097])) },
      });
  }
}

function passes(props: LayerProperties): boolean {
  try {
    checkProps(props);
    return true;
  } catch {
    return false;
  }
}

function taken(props: LayerProperties): boolean {
  const transaction = create(TransactionSchema, {
    operations: [
      {
        kind: {
          case: "setLayer",
          value: { id: 1, properties: props },
        },
      },
    ],
  });
  try {
    new Display().apply(encode(transaction), 0);
    return true;
  } catch {
    return false;
  }
}

test("the checks pass exactly what the display takes", () => {
  // Picked: every group many times, in well under a second.
  const cases = 3_000;
  const below = random(0xc0ffee);
  for (let i = 0; i < cases; i += 1) {
    const props = randomProps(below);
    const why = `case ${i}: ${JSON.stringify(props, (_, value) =>
      typeof value === "bigint" ? String(value) : value,
    ).slice(0, 300)}`;
    expect(passes(props), why).toBe(taken(props));
  }
});
