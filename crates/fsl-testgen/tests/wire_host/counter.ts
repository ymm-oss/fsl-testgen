// SPDX-License-Identifier: Apache-2.0
// The five variants of counter.py for the Vitest suite. As there, an ordinary
// step returns nothing; only a rejection returns an object.

class RuntimeError extends Error {
  name = "RuntimeError"; // reported as counter_adapter.py's is
}

export class Correct {
  variant = "correct";
  count = 0;
  mode = "Open";

  reset(): void {
    this.count = 0;
    this.mode = "Open";
  }

  step(action: string, params: Record<string, unknown>): { ok: boolean; kind?: string } | void {
    if (action === "add") {
      const n = params.n as number;
      if (this.mode !== "Open" || this.count + n > 3) return { ok: false, kind: "requires_failed" };
      if (!(this.variant === "missing_update" && n === 2)) this.count += n;
    } else if (action === "close") {
      if (this.mode !== "Open" && this.variant !== "missing_guard") {
        return { ok: false, kind: "requires_failed" };
      }
      this.mode = "Closed";
    } else if (action === "reopen") {
      if (this.mode !== "Closed") return { ok: false };
      if (this.variant === "exception") throw new RuntimeError("reopen is not implemented");
      this.count = this.variant === "out_of_range" ? -1 : 0;
      this.mode = "Open";
    } else {
      throw new Error(`unknown action ${action}`);
    }
  }

  observe(): Record<string, unknown> {
    return { count: this.count, mode: this.mode };
  }
}

export class MissingGuard extends Correct { variant = "missing_guard"; }
export class MissingUpdate extends Correct { variant = "missing_update"; }
export class Raising extends Correct { variant = "exception"; }
export class OutOfRange extends Correct { variant = "out_of_range"; }
