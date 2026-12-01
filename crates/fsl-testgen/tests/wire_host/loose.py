# SPDX-License-Identifier: Apache-2.0
"""An Adapter that answers as loosely as the in-language contract allows.

`tests/wire_host.rs` puts it behind the generated host and checks, one request
at a time, what the host makes of each answer. The step's action names the
answer; `observe` returns what the last step asked for.
"""

import math

print("printed while the adapter is imported")


class Loose:
    created = 0

    def __init__(self):
        Loose.created += 1
        self.observation = {"count": 0, "mode": "Open"}

    def reset(self):
        self.observation = {"count": 0, "mode": "Open"}

    def step(self, action, params):
        print(f"printed by step {action}")
        if action == "returns_none":
            return None
        if action == "returns_true":
            return True
        if action == "ok_with_extra":
            return {"ok": True, "kind": "requires_failed", "note": "extra"}
        if action == "no_ok":
            return {"kind": "requires_failed"}
        if action == "ok_is_zero":
            return {"ok": 0}
        if action == "reject":
            return {"ok": False, "kind": params["kind"]}
        if action == "reject_without_kind":
            return {"ok": False}
        if action == "count_instances":
            self.observation = {"count": Loose.created, "mode": "Open"}
            return None
        if action == "raise":
            raise KeyError("B")
        if action == "not_wired":
            raise NotImplementedError("wire your implementation step")
        if action == "observe":
            self.observation = {
                "list": [],
                "int_key": {"count": {0: 1}, "mode": "Open"},
                "nan": {"count": math.nan, "mode": "Open"},
                "set": {"count": {1}, "mode": "Open"},
                "missing": {"count": 0},
                "extra": {"count": 0, "mode": "Open", "at": "noon"},
                "nested": {"count": [{"a": (1, None)}], "mode": "Open"},
            }[params["as"]]
            return None
        raise ValueError(f"unknown action {action}")

    def observe(self):
        return self.observation
