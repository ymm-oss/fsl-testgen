import { Refused, StampCards } from "../src/cards";

const NAMES = ["red", "blue"]; // Card 0, 1

function name(card: unknown): string {
  const found = NAMES[card as number];
  if (found === undefined) throw new Error(`not a Card: ${String(card)}`);
  return found;
}

export function makeStampsAdapter() {
  let cards = new StampCards(NAMES);
  return {
    reset() {
      cards = new StampCards(NAMES);
    },
    step(action: string, params: Record<string, unknown>) {
      try {
        switch (action) {
          case "buy": cards.buy(name(params.c)); break;
          case "redeem": cards.redeem(name(params.c)); break;
          case "merge": cards.merge(name(params.src), name(params.dst)); break;
          default: throw new Error(`unknown action ${action}`);
        }
      } catch (error) {
        if (error instanceof Refused) return { ok: false, kind: "requires_failed" };
        throw error;
      }
      return { ok: true };
    },
    observe() {
      return { stamps: { "0": cards.count("red"), "1": cards.count("blue") } };
    },
  };
}
