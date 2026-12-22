// SPDX-License-Identifier: Apache-2.0
// loose.py for the Vitest suite: an adapter that answers as loosely as the
// in-language contract allows, and in ways its types forbid. The step's action
// names the answer; `observe` returns what the last step asked for.
import { spawnSync } from "node:child_process";
import { writeSync } from "node:fs";

console.log("printed while the adapter is imported");

let created = 0;

export class Loose {
  failReset = false;
  observation: any = {};

  constructor() {
    created += 1;
  }

  reset(): void {
    if (this.failReset) {
      this.failReset = false;
      throw new RangeError("reset failed");
    }
    this.observation = { count: 0, mode: "Open" };
  }

  step(action: string, params: Record<string, any>): any {
    console.log(`printed by step ${action}`);
    switch (action) {
      case "returns_nothing": return;
      case "returns_null": return null;
      case "returns_true": return true;
      case "ok_with_extra": return { ok: true, kind: "requires_failed", note: "extra" };
      case "no_ok": return { kind: "requires_failed" };
      case "ok_is_zero": return { ok: 0 };
      case "reject": return { ok: false, kind: params.kind };
      case "reject_without_kind": return { ok: false };
      case "write_fd_1": writeSync(1, "written to file descriptor 1\n"); return;
      case "child_process":
        spawnSync(process.execPath, ["-e", "console.log('printed by a child process')"], {
          stdio: "inherit",
        });
        return;
      case "fail_next_reset": this.failReset = true; return;
      case "count_instances": this.observation = { count: created, mode: "Open" }; return;
      case "raise": throw new TypeError("B");
      case "raise_text": throw "not an Error";
      case "promise": return Promise.resolve({ ok: false });
      case "observe":
        this.observation = ({
          list: [],
          promise: Promise.resolve({}),
          nan: { count: NaN, mode: "Open" },
          undefined: { count: undefined, mode: "Open" },
          undefined_element: { count: [1, undefined], mode: "Open" },
          set: { count: new Set([1]), mode: "Open" },
          map: { count: { a: new Map() }, mode: "Open" },
          bigint: { count: 1n, mode: "Open" },
          missing: { count: 0 },
          extra: { count: 0, mode: "Open", at: "noon" },
          nested: { count: [{ a: [1, null] }], mode: "Open" },
        } as Record<string, unknown>)[params.as];
        return;
      default: throw new Error(`unknown action ${action}`);
    }
  }

  observe(): any {
    return this.observation;
  }
}
