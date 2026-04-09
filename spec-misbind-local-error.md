# Spec: Fix Default-Argument Local Misbinding In Matchbox

## Summary

Matchbox currently misbinds locals inside functions that declare default parameters.

This shows up as either:

- incorrect runtime values
- `null` where a computed value should exist
- `Can only call functions` when evaluating otherwise valid expressions

The bug was discovered while testing `bx-camera`, but the fault appears to be in Matchbox function-local/default-argument handling rather than in the camera module.

## Observed Behavior

A helper function like this can fail:

```boxlang
function printLeadingBytes(bytes, limit = 64) {
    count = min(len(bytes), limit)
    println(count)
}
```

Runtime failure:

```text
VM Runtime Error: Can only call functions.
```

The same underlying expressions work outside that default-argument function shape.

## Confirmed Reproductions

### Repro 1: Combined expression with default parameter fails

```boxlang
function f(b, limit = 64) {
    count = min(len(b), limit)
    println("count:", count)
}

b = bytesNew([1,2,3])
f(b)
```

Observed result:

- `Can only call functions`

### Repro 2: Simple `len()` assignment with default parameter misbinds

```boxlang
function f(b, limit = 64) {
    count = len(b)
    println("count:", count)
}

b = bytesNew([1,2,3])
f(b)
```

Observed result:

- `count: null`

### Repro 3: Parameter values are visibly misbound

```boxlang
function f(b, limit = 64) {
    println(b, limit)
}

b = bytesNew([1,2,3])
f(b)
```

Observed result:

- prints `<bytes len:3> 64`
- this output confirms the function is entered, but downstream local evaluation is inconsistent

### Control Cases That Work

These work correctly:

```boxlang
b = bytesNew([1,2,3])
println("len:", len(b))
println("bytesLen:", bytesLen(b))
```

```boxlang
function f(b) {
    println("len:", len(b))
}

b = bytesNew([1,2,3])
f(b)
```

```boxlang
function f(n) {
    println("min:", min(n, 64))
}

f(3)
```

This strongly suggests the defect is tied specifically to default-parameter handling and local-slot/runtime binding, not to `len()`, `bytesLen()`, or `min()` themselves.

## Scope

This spec is about Matchbox function-call semantics only.

Out of scope:

- camera backend behavior
- bytes implementation correctness
- throw semantics
- BoxLang module loading

## Expected Behavior

Functions with default parameters must behave identically to functions without defaults after argument binding is complete.

These should all work:

```boxlang
function f(b, limit = 64) {
    count = min(len(b), limit)
    println("count:", count)
}
```

```boxlang
function f(b, limit = 64) {
    count = len(b)
    println("count:", count)
}
```

```boxlang
function f(n, limit = 64) {
    println(min(n, limit))
}
```

## Likely Root Cause

The strongest current hypothesis is:

- default-argument evaluation or binding writes into the wrong local slots
- or the callee frame/local layout is inconsistent with how the compiler emits reads for locals/parameters in functions with defaults
- or a temporary/captured value used during default evaluation is left in a slot later read as a callable

The observed symptoms are consistent with stack/local-slot corruption or off-by-one local indexing in function frames that include defaults.

## Areas To Inspect

### Compiler

Look at function compilation and parameter/default-argument lowering in Matchbox compiler code.

Relevant areas likely include:

- function declaration compilation
- call-site argument lowering
- local-slot allocation for parameters and locals
- default-parameter evaluation order

### VM

Look at runtime frame setup and local reads/writes for function calls.

Relevant areas likely include:

- frame creation during function invocation
- local-slot initialization
- named/default argument binding
- interactions between temporary values and local storage

## Acceptance Criteria

The issue is fixed when all of the following pass:

1. A function with default parameters can call `len()`, `bytesLen()`, and `min()` correctly.
2. Local assignment inside such a function produces correct values.
3. The minimal repros above no longer produce `Can only call functions`.
4. Existing function/default-argument behavior that already works does not regress.

## Proposed Tests

Add compiler/VM regression tests covering:

### Test 1: Default parameter plus `len(bytes)`

```boxlang
function f(b, limit = 64) {
    return len(b)
}

b = bytesNew([1,2,3])
println(f(b))
```

Expected:

```text
3
```

### Test 2: Default parameter plus nested call expression

```boxlang
function f(b, limit = 64) {
    return min(len(b), limit)
}

b = bytesNew([1,2,3])
println(f(b))
```

Expected:

```text
3
```

### Test 3: Default parameter local assignment

```boxlang
function f(b, limit = 64) {
    var count = len(b)
    println(count)
}

b = bytesNew([1,2,3])
f(b)
```

Expected:

```text
3
```

### Test 4: Multiple parameter/default combinations

Cover:

- one required + one default
- two defaults
- explicit override of the default
- no override of the default

### Test 5: Non-bytes control

Verify the same structure works for:

- arrays
- strings
- numeric arguments

## Temporary Workaround

Until Matchbox is fixed:

- avoid helper functions with default parameters in critical scripts
- inline logic where necessary
- prefer explicit arguments over defaulted parameters in hot code paths

This workaround was sufficient to keep `bx-camera` smoke testing moving.

## Notes

This issue was found while debugging [`examples/esp32-capture-smoke.bxs`](/home/jacob/dev/jbeers/bx-camera/examples/esp32-capture-smoke.bxs), but the repro is independent of the camera module and should be fixed in Matchbox itself.
