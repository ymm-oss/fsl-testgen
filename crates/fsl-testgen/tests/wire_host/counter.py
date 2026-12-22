# SPDX-License-Identifier: Apache-2.0
"""The counter of `fslc drive`'s reference adapter as an in-language Adapter.

fsl-lang/fsl has the spec (`rust/fslc/tests/fixtures/drive/counter.fsl`) and a
process adapter for it (`counter_adapter.py` there), one correct variant and
four broken ones. The classes below implement the same five variants behind
`reset` / `step` / `observe`, the interface of the generated suite, so that
the suite, the host and the direct process adapter can be compared on one
implementation.

Ordinary steps return nothing, as the in-language contract allows; only a
rejection returns a dict.
"""


class Correct:
    variant = "correct"

    def __init__(self):
        self.count, self.mode = 0, "Open"

    def reset(self):
        self.count, self.mode = 0, "Open"

    def step(self, action, params):
        if action == "add":
            n = params["n"]
            if self.mode != "Open" or self.count + n > 3:
                return {"ok": False, "kind": "requires_failed"}
            if not (self.variant == "missing_update" and n == 2):
                self.count += n
        elif action == "close":
            if self.mode != "Open" and self.variant != "missing_guard":
                return {"ok": False, "kind": "requires_failed"}
            self.mode = "Closed"
        elif action == "reopen":
            if self.mode != "Closed":
                return {"ok": False}
            if self.variant == "exception":
                raise RuntimeError("reopen is not implemented")
            self.count = -1 if self.variant == "out_of_range" else 0
            self.mode = "Open"
        else:
            raise ValueError(f"unknown action {action}")
        return None

    def observe(self):
        return {"count": self.count, "mode": self.mode}


class MissingGuard(Correct):
    variant = "missing_guard"


class MissingUpdate(Correct):
    variant = "missing_update"


class Raising(Correct):
    variant = "exception"


class OutOfRange(Correct):
    variant = "out_of_range"


VARIANTS = {
    "correct": Correct,
    "missing_guard": MissingGuard,
    "missing_update": MissingUpdate,
    "exception": Raising,
    "out_of_range": OutOfRange,
}
