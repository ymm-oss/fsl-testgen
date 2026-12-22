// SPDX-License-Identifier: Apache-2.0
// The adapters of counter.py, loose.py and shapes.fsl for the kotlin.test
// suite. FSL_FIXTURE names the one makeAdapter() returns.

fun fixtureAdapter(): Adapter = when (val name = System.getenv("FSL_FIXTURE")) {
    "loose" -> Loose()
    "shapes" -> Shapes()
    else -> Counter(name)
}

class RuntimeError(message: String) : Exception(message)

class Counter(private val variant: String) : Adapter {
    private var count = 0
    private var mode = "Open"

    override fun reset() {
        count = 0
        mode = "Open"
    }

    override fun step(action: String, params: Map<String, Any?>): StepResult? {
        when (action) {
            "add" -> {
                val n = params["n"] as Int
                if (mode != "Open" || count + n > 3) return StepResult(false, "requires_failed")
                if (!(variant == "missing_update" && n == 2)) count += n
            }
            "close" -> {
                if (mode != "Open" && variant != "missing_guard") return StepResult(false, "requires_failed")
                mode = "Closed"
            }
            "reopen" -> {
                if (mode != "Closed") return StepResult(false)
                if (variant == "exception") throw RuntimeError("reopen is not implemented")
                count = if (variant == "out_of_range") -1 else 0
                mode = "Open"
            }
            else -> throw IllegalArgumentException(action)
        }
        return null
    }

    override fun observe(): Map<String, Any?> = mapOf("count" to count, "mode" to mode)
}

class Loose : Adapter {
    companion object {
        var created = 0
        var failReset = false
    }

    private var observation: Map<String, Any?> = mapOf()

    init {
        created += 1
    }

    override fun reset() {
        if (failReset) {
            failReset = false
            throw IllegalStateException("reset failed")
        }
        observation = mapOf("count" to 0, "mode" to "Open")
    }

    override fun step(action: String, params: Map<String, Any?>): StepResult? {
        println("printed by step $action")
        when (action) {
            "ok_with_kind" -> return StepResult(true, "requires_failed")
            "reject" -> return StepResult(false, params["kind"] as String?)
            "raise" -> throw IllegalStateException("B")
            "raise_error" -> TODO("later")
            "fail_next_reset" -> failReset = true
            "count_instances" -> observation = mapOf("count" to created, "mode" to "Open")
            "echo" -> observation = mapOf("count" to params["value"], "mode" to "Open")
            "observe" -> observation = mapOf(
                "missing" to mapOf("count" to 0),
                "extra" to mapOf("count" to 0, "mode" to "Open", "at" to "noon"),
                "fraction" to mapOf("count" to 1.0, "mode" to "Open"),
                "nan" to mapOf("count" to Double.NaN, "mode" to "Open"),
                "set" to mapOf("count" to listOf(java.util.TreeSet(listOf(1))), "mode" to "Open"),
                "int_key" to mapOf("count" to mapOf(0 to 1), "mode" to "Open"),
            ).getValue(params["as"] as String)
        }
        return null
    }

    override fun observe(): Map<String, Any?> = observation
}

class Shapes : Adapter {
    private var big = 4294967296L
    private var flag = false
    private var pair = mapOf<String, Any?>("at" to 0, "mode" to "Low")
    private var last: Int? = null
    private var inner: Map<String, Any?>? = null
    private val count = mutableMapOf("0" to 0, "1" to 0)
    private val seen = mutableMapOf("Low" to false, "High" to false)
    private val order = mutableListOf<Int>()

    override fun reset() = Unit // new for every reset, as in every test

    override fun step(action: String, params: Map<String, Any?>): StepResult? {
        val k = params["k"] as Int
        val m = params["m"] as String
        if (order.size >= 2) return StepResult(false, "requires_failed")
        big += 1
        flag = params["b"] as Boolean
        pair = mapOf("at" to k, "mode" to m)
        inner = mapOf("kind" to "some", "value" to last)
        last = k
        count["$k"] = count.getValue("$k") + 1
        seen[m] = true
        order += k
        return null
    }

    override fun observe(): Map<String, Any?> {
        val keys = order.toSet().sorted()
        return mapOf(
            "big" to big, "flag" to flag, "pair" to pair, "last" to last, "inner" to inner,
            "count" to count, "seen" to seen, "keys" to keys, "order" to order,
            "links" to keys.map { listOf(it, it) },
        )
    }
}
