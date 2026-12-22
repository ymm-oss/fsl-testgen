// SPDX-License-Identifier: Apache-2.0

//! The wire hosts (`generate --wire-host`): `wire_host.py` for the pytest
//! suite and `wire_host.mjs` for the Vitest suite. Each puts its suite's
//! adapter on `adapter-wire.v1` so that `fslc drive` drives the same adapter
//! the suite tests.
//!
//! The contract is fsl-lang/fsl's `docs/design/DESIGN-adapter-wire.md`
//! ("What path G does differently, and why it stays") and the copy of its
//! schema in `schemas/adapter-wire.v1.schema.json`. A host judges nothing;
//! it only fills in what the in-language contract leaves out
//! (`docs/WIRE-HOST.md`).

use fsl_testgen_core::render::{json_inline, python_literal};
use fsl_testgen_core::{GeneratedFile, TestgenInput};
use serde_json::{Map, Value, json};

/// The file the host is written to, next to `test_conformance.py`.
pub(super) const PYTHON_HOST: &str = "wire_host.py";

/// The file the host is written to, next to `conformance.test.ts`.
pub(super) const VITEST_HOST: &str = "wire_host.mjs";

/// `$defs/rejection_kind` of `adapter-wire.v1`: the kinds a rejection may
/// carry on the wire. Any other kind an adapter returns is dropped.
pub(super) const REJECTION_KINDS: [&str; 6] = [
    "requires_failed",
    "partial_op",
    "type_bound",
    "invariant",
    "trans",
    "ensures",
];

const TEMPLATE: &str = r#""""Auto-generated adapter-wire.v1 host for FSL spec.
Source: __SOURCE__
Source digest: __DIGEST__

Puts the Adapter of test_conformance.py (the suite generated with this file)
on adapter-wire.v1, so that `fslc drive` drives the same adapter class the
suite tests:

    fslc drive SPEC --adapter-cmd python3 wire_host.py

It reads one request per line on stdin, calls Adapter, and writes one response
per line on stdout. It judges nothing; `fslc drive` does. It needs what the
suite needs (the suite imports pytest) and nothing else.

What the in-language contract leaves open, the host fills in:

- reset: a new Adapter and its reset(), as every generated test starts;
  answered {"ok": true}.
- step: a dict whose 'ok' is False is a rejection. It is sent with its 'kind'
  when that is one of the wire's rejection kinds, and without one otherwise
  ('bad_call', or any other value). Anything else, None included, is answered
  {"ok": true}: if the spec rejects that step, drive reports
  unexpected_accept, so a missing guard still fails.
- observe: the dict is sent as it is. The host adds no state field and drops
  none; drive reports a missing or an extra one as protocol_violation.
- An exception raised by Adapter, or an observation that is not JSON with
  string keys, is answered with an error. Anything Adapter writes to stdout
  goes to stderr instead, never to the wire: print(), os.write(1, ...) and the
  output of a child process alike.
- hello: the host refuses a session at another protocol version, for another
  spec, or for a spec whose state fields or actions are not the ones this file
  was generated for. Regenerate the suite and the host together. Every other
  request before a successful hello is answered with an error.
"""
import json
import os
import sys

PROTOCOL = 'adapter-wire.v1'
SCHEMA_VERSION = '1.0.0'
REJECTION_KINDS = frozenset(__KINDS__)
SPEC = __SPEC__
STATE = __STATE__
ACTIONS = __ACTIONS__

# The wire is a copy of this process's stdout. File descriptor 1 itself, and
# with it sys.stdout and the stdout a child process inherits, is pointed at
# stderr before the adapter is imported, so nothing it writes reaches the wire.
WIRE = os.fdopen(os.dup(1), 'w', encoding='utf-8', newline='\n')
os.dup2(2, 1)
sys.stdout = sys.stderr

try:
    from test_conformance import Adapter
    IMPORT_ERROR = None
except Exception as error:  # answered to hello, so drive reports it
    Adapter = None
    IMPORT_ERROR = f'cannot import Adapter from test_conformance.py: {type(error).__name__}: {error}'


class Refusal(Exception):
    """A request the host answers with an error of its own."""


def error_response(message):
    return {'error': {'message': message}}


def failure_response(failure):
    text = f'{type(failure).__name__}: {failure}'
    if isinstance(failure, NotImplementedError):
        text = 'adapter not wired: ' + text
    return error_response(text)


def hello(request):
    protocol, version = request.get('protocol'), request.get('schema_version')
    if (protocol, version) != (PROTOCOL, SCHEMA_VERSION):
        return error_response(
            f'this host speaks {PROTOCOL} {SCHEMA_VERSION} only, not {protocol} {version}')
    if IMPORT_ERROR is not None:
        return error_response(IMPORT_ERROR)
    if request.get('spec') != SPEC:
        return error_response(
            f"this host was generated for the spec {SPEC}, not {request.get('spec')}")
    names = [action['name'] for action in request.get('actions') or []]
    if len(names) != len(set(names)):
        return error_response('hello names an action twice')
    state = sorted(request.get('state') or [])
    actions = {action['name']: sorted(action['params']) for action in request.get('actions') or []}
    if state != sorted(STATE) or actions != {name: sorted(params) for name, params in ACTIONS.items()}:
        return error_response(
            f'the spec {SPEC} has other state fields or actions than this host was '
            'generated for: regenerate the suite and the host')
    return {'type': 'hello', 'protocol': PROTOCOL, 'schema_version': SCHEMA_VERSION}


def step_response(result):
    if isinstance(result, dict) and result.get('ok') is False:
        kind = result.get('kind')
        if isinstance(kind, str) and kind in REJECTION_KINDS:
            return {'ok': False, 'kind': kind}
        return {'ok': False}
    return {'ok': True}


def check_keys(value, path):
    if isinstance(value, dict):
        for key, member in value.items():
            if not isinstance(key, str):
                raise Refusal(
                    f'observe(): the key {key!r} in {path} is not a string; '
                    "the wire writes a Map key as a string ('0', 'true', a member name)")
            check_keys(member, f'{path}.{key}')
    elif isinstance(value, (list, tuple)):
        for index, member in enumerate(value):
            check_keys(member, f'{path}[{index}]')


class Session:
    def __init__(self):
        self.greeted = False
        self.adapter = None

    def answer(self, request):
        kind = request.get('type')
        if kind == 'hello':
            self.greeted, self.adapter = False, None
            response = hello(request)
            self.greeted = 'type' in response
            return response
        if IMPORT_ERROR is not None:
            raise Refusal(IMPORT_ERROR)
        if not self.greeted:
            raise Refusal(f'{kind} before a successful hello')
        if kind == 'reset':
            self.adapter = None
            adapter = Adapter()
            adapter.reset()
            self.adapter = adapter
            return {'ok': True}
        if kind not in ('step', 'observe'):
            raise Refusal(f'unknown request type {kind!r}')
        if self.adapter is None:
            raise Refusal(f'{kind} before a successful reset')
        if kind == 'step':
            return step_response(self.adapter.step(request['action'], request['params']))
        state = self.adapter.observe()
        if not isinstance(state, dict):
            raise Refusal(f'observe() returned a {type(state).__name__}, not a dict')
        check_keys(state, 'state')
        return {'state': state}


def send(response):
    try:
        line = json.dumps(response, allow_nan=False)
    except (TypeError, ValueError) as failure:
        line = json.dumps(error_response(
            f'the answer is not JSON: {type(failure).__name__}: {failure}'))
    WIRE.write(line + '\n')
    WIRE.flush()


def main():
    sys.stdin.reconfigure(encoding='utf-8')
    session = Session()
    for line in sys.stdin:
        try:
            request = json.loads(line)
        except ValueError as failure:
            send(error_response(f'not a JSON line: {failure}'))
            continue
        if not isinstance(request, dict):
            send(error_response('a request is a JSON object'))
            continue
        if request.get('type') == 'bye':
            return 0
        try:
            response = session.answer(request)
        except Refusal as refusal:
            response = error_response(str(refusal))
        except Exception as failure:
            response = failure_response(failure)
        send(response)
    return 0


if __name__ == '__main__':
    sys.exit(main())
"#;

/// `wire_host.py` for the pytest suite of `input`.
pub(super) fn python(input: &TestgenInput) -> GeneratedFile {
    let actions = input
        .actions()
        .iter()
        .map(|action| (action.name.clone(), Value::from(action.params.clone())))
        .collect::<Map<_, _>>();
    host(
        PYTHON_HOST,
        TEMPLATE,
        input,
        &Value::Object(actions),
        |value| python_literal(value, &[]),
    )
}

/// `wire_host.mjs` for the Vitest suite of `input`.
pub(super) fn vitest(input: &TestgenInput) -> GeneratedFile {
    // Pairs, not an object: `__proto__` is no member of an object literal.
    let actions = input
        .actions()
        .iter()
        .map(|action| json!([action.name, action.params]))
        .collect::<Value>();
    host(
        VITEST_HOST,
        include_str!("wire_host.mjs.txt"),
        input,
        &actions,
        json_inline,
    )
}

/// Fill `template`: its header from the source, its constants with `literal`.
fn host(
    path: &str,
    template: &str,
    input: &TestgenInput,
    actions: &Value,
    literal: impl Fn(&Value) -> String,
) -> GeneratedFile {
    let digest = input.document()["source"]["digest"]
        .as_str()
        .unwrap_or_default();
    // In the order the slots appear in the template.
    let content = fill(
        template,
        &[
            ("__SOURCE__", input.source_name().to_owned()),
            ("__DIGEST__", digest.to_owned()),
            ("__KINDS__", literal(&json!(REJECTION_KINDS))),
            ("__SPEC__", literal(&json!(input.spec_name()))),
            ("__STATE__", literal(&json!(input.state_order()))),
            ("__ACTIONS__", literal(actions)),
        ],
    );
    GeneratedFile {
        path: path.to_owned(),
        content,
    }
}

/// Fill each slot once, in order, never searching a filled-in value for a
/// later slot: a spec, state field or action may be spelled like a slot.
fn fill(template: &str, slots: &[(&str, String)]) -> String {
    let mut text = String::with_capacity(template.len());
    let mut rest = template;
    for (slot, value) in slots {
        let (head, tail) = rest
            .split_once(slot)
            .unwrap_or_else(|| panic!("template slot {slot} missing or out of order"));
        text.push_str(head);
        text.push_str(value);
        rest = tail;
    }
    text.push_str(rest);
    text
}
