# Writing an Adapter

## The interface

| Function | Do | Return |
|---|---|---|
| `reset()` | put the implementation in the spec's `init` state | nothing |
| `step(action, params)` | perform one action | nothing or `ok: true` when it was done; `ok: false` with a `kind` when the implementation refused |
| `observe()` | read the implementation's state | one object with every state field of the spec |

Action, parameter and field names are spelled as in the `testgen-input.v1`
document. When in doubt, look at the document rather than the spec source:

```sh
fslc testgen-input spec.fsl | python3 -c 'import json,sys; d=json.load(sys.stdin); print(json.dumps({"state": d["state"], "actions": d["actions"]}, indent=1))'
```

An action split by `branches` arrives as `submit.b1`; in a `compose` spec
actions are `alias.action` and fields `alias.field`.

`kind` for a refusal is normally `requires_failed`. Use another kind only when
a forbidden scenario expects it: the test then compares the kind exactly.

## Values

| FSL | JSON, Python, TypeScript | Swift | Kotlin | Dart | PHP |
|---|---|---|---|---|---|
| integer, range | integer, never `1.0` | `Int` | `Int` or `Long` | `int` | `int` |
| `Bool` | `true` / `false`, never `1` | `Bool` | `Boolean` | `bool` | `bool` |
| enum | member name as a string | `String` | `String` | `String` | `string` |
| `Option` | `null` or the value | `FSLNull.instance` or the value | `null` or the value | `null` or the value | `null` or the value |
| struct | object by field name | `[String: Any]` | `Map` | `Map` | array by name |
| `Map` | object with **string** keys, one for every key of the domain | `[String: Any]` | `Map` | `Map` | array by key |
| `Seq`, `Set` | array (Python: `list`, not `tuple` or `set`) | `[Any]` | `List` | `List` | list |

An `Option` whose value is itself an `Option` keeps a tag, so that "some, but
empty" is not "none": `null`, or `{"kind": "some", "value": …}` around the inner
one.

Kotlin: read numeric parameters through `Number`, as in
`(params["n"] as Number).toInt()`.

## Binding the adapter

Keep the adapter in its own file and make only this edit in the generated file.
Redo it after every regeneration.

| Target | Edit in the generated file |
|---|---|
| `pytest` | append `from cart_adapter import CartAdapter as Adapter` at the end |
| `vitest` | import your factory and let `makeAdapter()` return it |
| `swift` | let `makeAdapter()` return your adapter |
| `kotlin` | let `makeAdapter()` return your adapter instead of `null` |
| `dart` | let `makeAdapter()` return your adapter |
| `phpunit` | let `makeAdapter()` return your adapter |

For `pytest` the appended import replaces the generated `Adapter`: the fixture
and `wire_host.py` look the name up when they run. Do not raise
`NotImplementedError` in a wired adapter; the suite reads it as "not wired".

For `vitest`, `wire_host.mjs` calls the `makeAdapter()` you edited in the suite.
Return plain objects and arrays from `observe`: the host refuses a `Map`, a
`Set`, `undefined`, `NaN` and class instances.

## Example: Python

The implementation refuses with an exception. The adapter translates that one
exception, and reads the state back from the implementation:

```python
# cart_adapter.py
from shop.cart import Cart, CartError


class CartAdapter:
    def reset(self):
        self.cart = Cart(stock={0: 1, 1: 1}, users=[0, 1])

    def step(self, action, params):
        calls = {
            "add_to_cart": lambda: self.cart.add(params["u"], params["i"]),
            "remove_from_cart": lambda: self.cart.remove(params["u"]),
            "checkout": lambda: self.cart.checkout(params["u"]),
        }
        call = calls[action]  # an unknown action is a KeyError
        try:
            call()
        except CartError:  # the implementation's own refusal, nothing wider
            return {"ok": False, "kind": "requires_failed"}
        return {"ok": True}

    def observe(self):
        return {
            "stock": {str(item): self.cart.stock_of(item) for item in (0, 1)},
            "cart": {str(user): self.cart.item_of(user) for user in (0, 1)},
        }
```

## Example: TypeScript

`makeAdapter()` runs once per file and `reset()` before every test, so `reset`
must build everything anew.

```ts
// cart-adapter.ts
import { Cart, CartError } from "../src/cart";

export function makeCartAdapter() {
  let cart: Cart;
  return {
    reset() {
      cart = new Cart({ stock: [1, 1], users: 2 });
    },
    step(action: string, params: Record<string, unknown>) {
      const user = params.u as number;
      try {
        switch (action) {
          case "add_to_cart": cart.add(user, params.i as number); break;
          case "remove_from_cart": cart.remove(user); break;
          case "checkout": cart.checkout(user); break;
          default: throw new Error(`unknown action ${action}`);
        }
      } catch (error) {
        if (error instanceof CartError) return { ok: false, kind: "requires_failed" };
        throw error;
      }
      return { ok: true };
    },
    observe() {
      return {
        stock: { "0": cart.stockOf(0), "1": cart.stockOf(1) },
        cart: { "0": cart.itemOf(0) ?? null, "1": cart.itemOf(1) ?? null },
      };
    },
  };
}
```

## Names and ids that differ from the spec

The spec says printer `0` and `Busy`; the code says `"lp-east"` and
`"printing"`. Keep one
table for each kind of value, use it in both directions, and fail on anything
that is not in it:

```ts
const PRINTERS = ["lp-east", "lp-west"]; // Printer 0, 1
const STATUSES: Record<string, string> = { ready: "Idle", printing: "Busy", jam: "Broken" };

function printerName(value: unknown): string {
  const name = PRINTERS[value as number];
  if (name === undefined) throw new Error(`not a Printer: ${String(value)}`);
  return name;
}
function toSpec(table: Record<string, string>, value: string): string {
  const found = table[value];
  if (found === undefined) throw new Error(`not in the spec: ${value}`);
  return found;
}
```

An unknown value replaced by a default would hide a wrong state.

## A command-line tool or a batch job

It keeps no state between runs, so the state is what it answers for the input so
far:

- `step` adds one item to the input and runs the real tool on all of it.
- `observe` reads the output of that run (counts, status, exit code).
- If the spec has a "running" state, keep one process with its stdin open: it is
  running while it has not exited.
- Say in the report which fields are read directly and which are inferred.

## A service or a database

The generated `Adapter` is synchronous in every target. If the client is
asynchronous (`fetch` in TypeScript), connect the suite to the synchronous core
of the application, or test over the network with `fslc drive` only and your own
[process adapter](#a-process-adapter), which can `await`. The generated hosts
cannot.

- Start it once and make `reset` restore the initial data; do not restart it for
  every test.
- Read `observe` through a query or a read endpoint, after the write is visible.
  If an action finishes in the background, wait for it to finish inside `step`,
  with a time limit.
- Turn only the status the service uses for a refusal (for example 409) into a
  rejection. A 500 is an error, not a rejection.
- Use a test instance. `reset` deletes data.
- Fix the clock, random values and generated ids, or map them to the spec's
  values in one place.

## Every transition

`fslc drive` runs a selection. [scripts/every_transition.py](../scripts/every_transition.py)
sends all transitions up to a depth to the same adapter command, whatever its
language, and prints the steps that show each difference:

```sh
fslc conformance spec.fsl --depth 12 |
  timeout 300 python3 path/to/skill/scripts/every_transition.py python3 tests/wire_host.py
```

Raise `--depth` until the number of transitions stops growing: then every
transition the spec can reach has been tried. If it does not stop, use the depth
chosen for `fslc drive`.

It does not report transitions whose start state the implementation cannot
reach as passed: they are listed as "not checked". Use it next to `fslc drive`,
which also checks the shape of every answer. A `Set` must come back in the
order `fslc conformance` prints; another order shows as a `state_mismatch` that
is not one.

## A process adapter

`pytest` and `vitest` have a generated one (`--wire-host`). Write your own for
another language, or when the client is asynchronous. `fslc drive` starts the
adapter as a process and exchanges one JSON object per line on stdin and stdout
(`adapter-wire.v1`). Requests and answers alternate:

| Request | Answer |
|---|---|
| `{"type":"hello","protocol":P,"schema_version":V,…}` | `{"type":"hello","protocol":P,"schema_version":"1.0.0"}` |
| `{"type":"reset"}` | `{"ok":true}` |
| `{"type":"step","action":A,"params":{…}}` | `{"ok":true}`, `{"ok":false}` or `{"ok":false,"kind":K}` |
| `{"type":"observe"}` | `{"state":{…}}` with exactly the fields of the spec |
| `{"type":"bye"}` | nothing; exit with status 0 |

- An exception is answered with `{"error":{"message":"…"}}`.
- `kind` is one of `requires_failed`, `partial_op`, `type_bound`, `invariant`,
  `trans`, `ensures`. Send no other member.
- Flush after every line, and write logs to stderr: anything else on stdout
  breaks the protocol.

This one is for a service behind `fetch`, whose adapter's functions are `async`;
it works for synchronous ones too. Start it with `node drive-adapter.mjs`, or
with a runner such as `tsx` when the adapter is TypeScript:

```js
// drive-adapter.mjs
import { createInterface } from "node:readline";
import { makeServiceAdapter } from "./service-adapter.mjs";

const adapter = makeServiceAdapter();
async function answer(request) {
  switch (request.type) {
    case "hello": return { type: "hello", protocol: request.protocol, schema_version: "1.0.0" };
    case "reset": await adapter.reset(); return { ok: true };
    case "step": return await adapter.step(request.action, request.params); // always { ok: … }
    case "observe": return { state: await adapter.observe() };
    default: throw new Error(`unknown request ${request.type}`);
  }
}
for await (const line of createInterface({ input: process.stdin })) {
  const request = JSON.parse(line);
  if (request.type === "bye") break;
  let response;
  try {
    response = await answer(request);
  } catch (error) {
    response = { error: { message: String(error) } };
  }
  process.stdout.write(JSON.stringify(response) + "\n");
}
```

The full contract is
[DESIGN-adapter-wire.md](https://gitlab.com/fsl-lang/fsl/-/blob/main/docs/design/DESIGN-adapter-wire.md).
