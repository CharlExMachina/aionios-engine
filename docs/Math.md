# Fixed-point math

`aion.math` is the signed Q32.32 arithmetic that simulation state uses. The same inputs give the same bits on every target. No result depends on floating point.

```blood
const GRAVITY: aion.math.Fx = aion.math.Fx.lit("-9.81")

fn fall(place: aion.math.Vec3, speed: aion.math.Vec3, step: aion.math.Fx) -> (aion.math.Vec3, aion.math.Vec3) fails { aion.math.Error } {
    let next = speed.add(aion.math.Vec3 { y: GRAVITY.mul(step)?, ..aion.math.Vec3.ZERO })?;
    (place.add(next.scale(step)?)?, next)
}
```

## Fx

`Fx` stores `raw / 2^32` in an `i64`. The range is about ±2.1 × 10⁹ and the resolution is 2⁻³², about 2.33 × 10⁻¹⁰. In JSON an `Fx` is its raw integer. Equality and ordering compare raw values. `Fx.EPSILON` is one raw unit. `Fx.MIN` and `Fx.MAX` are the raw `i64` limits.

Every multiplication, division, scaling and square root is computed exactly in 128-bit integers and rounded once, to nearest with ties to even. The rule is symmetric about zero, so rounding −x gives minus the rounding of x and a mirrored simulation keeps the same bits. `Fx.MIN` is the only value without a positive counterpart.

Every operation that can leave the range declares `fails { Error }`. `Error` is `Overflow`, `DivideByZero` or `Domain`. Nothing saturates, wraps or stops the program. In a chain such as `a.mul(b)?.add(c)?` operands evaluate from left to right, and the first error in that order is the one the caller gets.

| Function | Result |
| --- | --- |
| `Fx.from_int(n)` | `n`, for any `i32`. It cannot fail |
| `Fx.from_ratio(num, den)` | `num / den`, rounded once |
| `a.add(b)`, `a.sub(b)` | The exact sum or difference |
| `a.mul(b)`, `a.div(b)` | The product or quotient, rounded once |
| `a.mul_div(num, den)` | `a × num ÷ den`, rounded once. Use it for exact scaling such as `÷ 120` or `× 40 ÷ 11` |
| `a.neg()`, `a.abs()` | They fail only for `Fx.MIN` |
| `a.sqrt()` | The nearest root. A negative input is a `Domain` error |
| `Fx.hypot(a, b)` | The root of `a² + b²` from the exact sum of squares, rounded once |
| `a.square()` | The exact square as a 128-bit `Wide` in Q64.64. Use it to compare magnitudes without a root |
| `a.clamp(lo, hi)` | The larger of `lo` and the smaller of `a` and `hi`. When `lo` is above `hi` the result is `lo` |

There are no sines, exponentials or logarithms. Bake such constants into the rules of the game.

`Fx.to_f64` and `Vec3.to_f64` are for presentation. Never feed their result back into simulation state.

## Literals

`Fx.lit(text)` turns a decimal literal into an `Fx`. Use it in a `const`. It stops the program when the text is not a number or is out of range, so never give it text from a file or a person. `Fx.parse(text)` returns an error for the same text.

A literal is an optional sign, digits with an optional fraction, and an optional exponent of up to three digits, for example `0.2387`, `-1.064` or `1e-6`. An underscore separates digits. A literal has at most 27 significant digits, and leading zeros do not count. A value more than 38 decimal places below one is zero. The decimal value is rounded once, to nearest with ties to even.

## Vec3

`Vec3` has the public components `x`, `y` and `z`. `add`, `sub` and `neg` are exact. `scale` rounds once per component. `dot`, `cross`, `length` and `distance` add exact 128-bit products and round once. `length_squared` returns a `Wide` and cannot overflow, because each square is at most 2^126. `a.lerp(b, t)` is `a + (b − a) × t` per component. `normalize` divides each component by the rounded length, and a zero vector is a `Domain` error.

## 128-bit values

[wide.blood](../pkg/math/wide.blood) holds the unsigned `Wide` and the signed `Signed`, each made of two 64-bit words. Each function below computes the exact result first and rounds once.

- `Wide.product` and `Signed.product` multiply two 64-bit values exactly.
- `Wide.div_round(d)` divides and rounds halves to even. It fails when `d` is zero and when the quotient does not fit 64 bits.
- `Signed.round_q32()` divides by 2^32, rounds halves to even and fails when the result does not fit an `i64`.
- `Wide.sqrt_round()` is the nearest integer root. An integer never has an exact half, so ties do not occur.
- `div_q32(n, d)` is `n × 2^32 ÷ d` and `scale_ratio(n, num, den)` is `n × num ÷ den`, both on `i64` values and rounded once.

## Speed

`Wide.sqrt_round` corrects an `f64` estimate with one comparison. Below 2⁹⁶ the root is below 2⁴⁸. Rounding `n`, the sum and the root moves the estimate by at most a 2⁻⁵² part, which is under 1/16. The truncated estimate is then the nearest root or one below it. Above 2⁹⁶ one Newton step first brings the estimate within 2⁻³⁶ of the root, and rounding down leaves the same two candidates. There is no loop that repeats until the root fits. LLVM unrolls such a loop with AVX2 on x86-64, and each call then pays for vectors that the loop almost never uses.

`Wide.div_round` divides two words by one only when the high word is not zero. A scaling by a constant such as `mul_div(1, 120)` stays inline and becomes a multiplication.

The small helpers carry `@inline(always)`. A failing function that returns a vector writes it to memory word by word. A copy of that vector with one wider load must wait until those writes reach the cache. `Vec3.normalize` returns a vector whose length rounds to one as it is, since a division by one changes nothing.

## Rules fingerprint

`aion.math.RULES` is a digest of the three source files that define the arithmetic. A test fails when a source changes and the digest does not. Put `RULES` into a game's own rules fingerprint, so that a replay recorded with other arithmetic is refused.

## Tests

```sh
blood test pkg/math
```

The [parity test](../pkg/math/parity_tests.blood) runs a million random and boundary inputs through every operation and compares the results with recorded digests.
