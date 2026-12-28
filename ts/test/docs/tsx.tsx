// The example of docs/sdk.md about TSX.

import { type App, Sizing, type View, hex } from "viewwire";
import { views } from "viewwire/jsx";

const BUTTON = {
  background: hex(0x2a3140),
  pressedBackground: hex(0x465066),
  text: hex(0xffffff),
};

// #region tsx
type Msg = { kind: "add" } | { kind: "clear" };

// The components, each taking only `Msg` where a message goes.
const { Button, Column, Label, Row } = views<Msg>();

export class Tally implements App<Msg> {
  count = 0;

  update(message: Msg): void {
    this.count = message.kind === "add" ? this.count + 1 : 0;
  }

  view(): View<Msg> {
    return (
      <Column gap={12} sizing={Sizing.FILL}>
        <Label>Count: {this.count}</Label>
        <Row gap={8}>
          <Button colors={BUTTON} onTap={{ kind: "add" }}>
            Add
          </Button>
          {this.count > 0 && (
            <Button colors={BUTTON} onTap={{ kind: "clear" }}>
              Clear
            </Button>
          )}
        </Row>
      </Column>
    );
  }
}
// #endregion
