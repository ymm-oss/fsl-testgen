#!/usr/bin/env python3
"""Run every transition of `fslc conformance` against a process adapter.

    fslc conformance spec.fsl --depth N | python3 every_transition.py ADAPTER_CMD...

`fslc drive` runs a selection; this runs all transitions up to the depth, with
the same adapter command. It has no time limit: put `timeout` in front of it.
Exit status: 0 no difference, 1 differences, 2 the run did not happen.
"""
import json
import subprocess
import sys
from collections import Counter


def is_option(value):
    return isinstance(value, dict) and (
        value == {"kind": "none"}
        or (set(value) == {"kind", "value"} and value["kind"] == "some"))


def wire(value):
    """A conformance value as adapters exchange it: an Option is null or its value.

    An Option around an Option keeps the tag of its some, so that some(none)
    ({"kind": "some", "value": null}) is not none (null).
    """
    if is_option(value):
        if value["kind"] == "none":
            return None
        inner = value["value"]
        return {"kind": "some", "value": wire(inner)} if is_option(inner) else wire(inner)
    if isinstance(value, dict):
        return {k: wire(v) for k, v in value.items()}
    if isinstance(value, list):
        return [wire(v) for v in value]
    return value


def main():
    document = json.load(sys.stdin)
    if document.get("result") != "conformance" or len(sys.argv) < 2:
        print("need `fslc conformance` output on stdin and an adapter command")
        return 2
    vectors = document["vectors"]
    states = {s["id"]: s["state"] for s in document["states"]}
    ids = {json.dumps(state, sort_keys=True): id for id, state in states.items()}

    # The shortest steps to each state.
    first = document["states"][0]["id"]
    paths, queue = {first: []}, [first]
    accepted = {}
    for vector in vectors:
        if vector["outcome"]["kind"] == "ok":
            accepted.setdefault(vector["state"], []).append(vector)
    for state in queue:
        for vector in accepted.get(state, []):
            target = ids.get(json.dumps(vector["outcome"]["state"], sort_keys=True))
            if target is not None and target not in paths:
                paths[target] = paths[state] + [vector["action"]]
                queue.append(target)

    try:
        adapter = subprocess.Popen(
            sys.argv[1:], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    except OSError as error:
        print(f"cannot start the adapter: {error}")
        return 2

    def ask(**request):
        adapter.stdin.write(json.dumps(request) + "\n")
        adapter.stdin.flush()
        line = adapter.stdout.readline()
        if not line:
            raise RuntimeError("the adapter ended")
        answer = json.loads(line)
        if "error" in answer:
            raise RuntimeError(answer["error"]["message"])
        return answer

    def step(action):
        return ask(type="step", action=action["name"], params=wire(action["params"]))["ok"]

    def show(actions):
        return " ".join(
            f"{a['name']}({', '.join(map(str, a['params'].values()))})" for a in actions)

    actions = {v["action"]["name"]: list(v["action"]["params"]) for v in vectors}
    differences, skipped, checked = [], Counter(), 0
    try:
        ask(type="hello", protocol="adapter-wire.v1", schema_version="1.0.0",
            spec=document["spec"], state=list(states[first]),
            actions=[{"name": n, "params": p} for n, p in actions.items()])
        for vector in vectors:
            kind, action = vector["outcome"]["kind"], vector["action"]
            if kind not in ("ok", "requires_failed"):
                skipped[f"outcome {kind}"] += 1
                continue
            ask(type="reset")
            path = paths.get(vector["state"])
            if path is None or not all(step(before) for before in path) or (
                    ask(type="observe")["state"] != wire(states[vector["state"]])):
                skipped["start state not reached"] += 1
                continue
            checked += 1
            ok = step(action)
            state = ask(type="observe")["state"]
            if ok != (kind == "ok"):
                found = "unexpected_accept" if ok else "unexpected_reject"
            elif state != wire(vector["outcome"]["state"]):
                found = "state_mismatch"
            else:
                continue
            differences.append((found, action["name"], path + [action]))
        adapter.stdin.write('{"type":"bye"}\n')
        adapter.stdin.close()
        adapter.wait()
    except (RuntimeError, OSError, ValueError, KeyError) as error:
        adapter.kill()
        print(f"stopped after {checked} transitions: {error}")
        return 2

    print(f"{checked} of {len(vectors)} transitions checked, {len(differences)} differ")
    for reason, count in skipped.items():
        print(f"not checked: {count} ({reason})")
    for (found, name), count in Counter(d[:2] for d in differences).items():
        steps = min((d[2] for d in differences if d[:2] == (found, name)), key=len)
        print(f"{found} {name}: {count}, for example {show(steps)}")
    return 1 if differences or skipped["start state not reached"] or not checked else 0


sys.exit(main())
