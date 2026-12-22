# SPDX-License-Identifier: Apache-2.0
"""A box in a box, for fsl's `nested_option_replay.fsl`.

Its state is an `Option<Option<Bit>>`: none is `None`, and an outer some is
`{"kind": "some", "value": ...}` around the inner `Option`.
"""


class Conforming:
    empty_box = {"kind": "some", "value": None}

    def reset(self):
        self.x = None

    def step(self, action, params):
        before, after = {
            "wrap": (None, self.empty_box),
            "fill": (self.empty_box, {"kind": "some", "value": 1}),
            "clear": ({"kind": "some", "value": 1}, None),
        }[action]
        if self.x != before:
            return {"ok": False, "kind": "requires_failed"}
        self.x = after
        return {"ok": True}

    def observe(self):
        return {"x": self.x}


class Flattened(Conforming):
    """The defect: a full box is reported as its content, without the tag."""

    def observe(self):
        return {"x": 1 if self.x == {"kind": "some", "value": 1} else self.x}
