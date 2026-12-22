from cards import Refused, StampCards

NAMES = ["red", "blue"]  # Card 0, 1


class StampsAdapter:
    def reset(self):
        self.cards = StampCards(NAMES)

    def step(self, action, params):
        calls = {
            "buy": lambda: self.cards.buy(NAMES[params["c"]]),
            "redeem": lambda: self.cards.redeem(NAMES[params["c"]]),
            "merge": lambda: self.cards.merge(NAMES[params["src"]], NAMES[params["dst"]]),
        }
        call = calls[action]  # an unknown action is a KeyError
        try:
            call()
        except Refused:  # the implementation's own refusal, nothing wider
            return {"ok": False, "kind": "requires_failed"}
        return {"ok": True}

    def observe(self):
        return {"stamps": {str(i): self.cards.count(name) for i, name in enumerate(NAMES)}}
