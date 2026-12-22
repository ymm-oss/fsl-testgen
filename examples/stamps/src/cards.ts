export class Refused extends Error {}

const FULL = 4;

/** The stamp cards of one customer, by name. */
export class StampCards {
  private stamps = new Map<string, number>();

  constructor(names: string[]) {
    for (const name of names) this.stamps.set(name, 0);
  }

  count(name: string): number {
    const count = this.stamps.get(name);
    if (count === undefined) throw new RangeError(`no card ${name}`);
    return count;
  }

  buy(name: string): void {
    if (this.count(name) >= FULL) throw new Refused("the card is full");
    this.stamps.set(name, this.count(name) + 1);
  }

  redeem(name: string): void {
    if (this.count(name) < FULL) throw new Refused("the card is not full");
    this.stamps.set(name, 0);
  }

  merge(from: string, onto: string): void {
    if (from === onto || this.count(from) === 0) throw new Refused("nothing to merge");
    if (this.count(onto) >= FULL) throw new Refused("the card is full");
    this.stamps.set(onto, Math.min(this.count(from) + this.count(onto), FULL));
    this.stamps.set(from, 0);
  }
}
