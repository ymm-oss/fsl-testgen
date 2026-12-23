// SPDX-License-Identifier: Apache-2.0
// The adapters of counter.py, loose.py and shapes.fsl for the Swift Testing
// suite. FSL_FIXTURE names the one makeAdapter() returns.
import Foundation

func fixtureAdapter() -> any Adapter {
    let name = String(cString: getenv("FSL_FIXTURE"))
    switch name {
    case "loose": return Loose()
    case "shapes": return Shapes()
    default: return Counter(name)
    }
}

final class Counter: Adapter {
    let variant: String
    var count = 0
    var mode = "Open"

    init(_ variant: String) { self.variant = variant }

    func reset() {
        count = 0
        mode = "Open"
    }

    func step(_ action: String, _ params: [String: Any]) -> StepResult? {
        let rejected = StepResult(ok: false, kind: "requires_failed")
        switch action {
        case "add":
            let n = params["n"] as! Int
            if mode != "Open" || count + n > 3 { return rejected }
            if !(variant == "missing_update" && n == 2) { count += n }
        case "close":
            if mode != "Open" && variant != "missing_guard" { return rejected }
            mode = "Closed"
        case "reopen":
            if mode != "Closed" { return StepResult(ok: false, kind: nil) }
            // The Adapter protocol cannot throw: an unimplemented action traps.
            if variant == "exception" { fatalError("reopen is not implemented") }
            count = variant == "out_of_range" ? -1 : 0
            mode = "Open"
        default: fatalError("unknown action \(action)")
        }
        return nil
    }

    func observe() -> [String: Any] { ["count": count, "mode": mode] }
}

struct Opaque {}

final class Loose: Adapter {
    nonisolated(unsafe) static var created = 0
    var observation: [String: Any] = [:]

    init() { Self.created += 1 }

    func reset() { observation = ["count": 0, "mode": "Open"] }

    func step(_ action: String, _ params: [String: Any]) -> StepResult? {
        print("printed by step \(action)")
        switch action {
        case "ok_with_kind": return StepResult(ok: true, kind: "requires_failed")
        case "reject": return StepResult(ok: false, kind: params["kind"] as? String)
        case "write_fd_1":
            let text = "written to file descriptor 1\n"
            _ = write(1, text, text.utf8.count)
        case "hang": while true { usleep(1000) }
        case "child_process":
            // It inherits stdout. (system() is not available on macOS.)
            let child = Process()
            child.executableURL = URL(fileURLWithPath: "/bin/echo")
            child.arguments = ["printed by a child process"]
            try! child.run()
            child.waitUntilExit()
        case "count_instances": observation = ["count": Self.created, "mode": "Open"]
        case "echo": observation = ["count": params["value"]!, "mode": "Open"]
        case "observe":
            let shapes: [String: [String: Any]] = [
                "missing": ["count": 0],
                "extra": ["count": 0, "mode": "Open", "at": "noon"],
                "fraction": ["count": 1.0, "mode": "Open"],
                "nan": ["count": Double.nan, "mode": "Open"],
                "object": ["count": [Opaque()] as [Any], "mode": "Open"],
                "nil": ["count": Int?.none as Any, "mode": "Open"],
            ]
            observation = shapes[params["as"] as! String]!
        default: break
        }
        return nil
    }

    func observe() -> [String: Any] { observation }
}

final class Shapes: Adapter {
    var big = 4_294_967_296
    var flag = false
    var pair: [String: Any] = ["at": 0, "mode": "Low"]
    var last: Any = FSLNull.instance
    var inner: Any = FSLNull.instance
    var count: [String: Any] = ["0": 0, "1": 0]
    var seen: [String: Any] = ["Low": false, "High": false]
    var order: [Int] = []

    func reset() {} // new for every reset, as in every test

    func step(_ action: String, _ params: [String: Any]) -> StepResult? {
        let k = params["k"] as! Int
        let m = params["m"] as! String
        if order.count >= 2 { return StepResult(ok: false, kind: "requires_failed") }
        big += 1
        flag = params["b"] as! Bool
        pair = ["at": k, "mode": m]
        inner = ["kind": "some", "value": last] as [String: Any]
        last = k
        count["\(k)"] = (count["\(k)"] as! Int) + 1
        seen[m] = true
        order.append(k)
        return nil
    }

    func observe() -> [String: Any] {
        let keys = Set(order).sorted()
        return [
            "big": big, "flag": flag, "pair": pair, "last": last, "inner": inner, "count": count,
            "seen": seen, "keys": keys, "order": order, "links": keys.map { [$0, $0] },
        ]
    }
}
