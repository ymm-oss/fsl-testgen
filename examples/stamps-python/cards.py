class Refused(Exception):
    pass


class StampCards:
    """The stamp cards of one customer, by name."""

    FULL = 4

    def __init__(self, names):
        self._stamps = {name: 0 for name in names}

    def count(self, name):
        return self._stamps[name]

    def buy(self, name):
        if self.count(name) >= self.FULL:
            raise Refused("the card is full")
        self._stamps[name] += 1

    def redeem(self, name):
        if self.count(name) < self.FULL:
            raise Refused("the card is not full")
        self._stamps[name] = 0

    def merge(self, source, target):
        if source == target or self.count(source) == 0:
            raise Refused("nothing to merge")
        if self.count(source) + self.count(target) > self.FULL:
            raise Refused("too many stamps")
        self._stamps[target] += self._stamps[source]
        self._stamps[source] = 0
