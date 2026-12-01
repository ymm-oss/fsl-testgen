# SPDX-License-Identifier: Apache-2.0
"""An Adapter that answers as loosely as the in-language contract allows.

`tests/wire_host.rs` puts it behind the generated host and checks, one request
at a time, what the host makes of each answer. The step's action names the
answer; `observe` returns what the last step asked for.
"""

import math
import os
import subprocess
import sys

print("printed while the adapter is imported")


class Loose:
    created = 0
    fail_reset = False

    def __init__(self):
        Loose.created += 1
        self.observation = {"count": 0, "mode": "Open"}

    def reset(self):
        if Loose.fail_reset:
            Loose.fail_reset = False
            raise RuntimeError("reset failed")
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
        if action == "write_fd_1":
            os.write(1, b"written to file descriptor 1\n")
            return None
        if action == "child_process":
            subprocess.run([sys.executable, "-c", "print('printed by a child process')"], check=True)
            return None
        if action == "fail_next_reset":
            Loose.fail_reset = True
            return None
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
