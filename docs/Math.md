# Fixed-point math

`aion-math` is deterministic signed Q32.32 arithmetic for simulation state. It is `no_std` and has no floating point on its authoritative paths.

## Fx

`Fx` stores `raw / 2^32` in an `i64`. The range is about ±2.1 × 10⁹ and the resolution is 2⁻³² ≈ 2.33 × 10⁻¹⁰. It serializes as the raw `i64`. Equality and ordering compare raw values. `FRAC_BITS` is 32. `EPSILON` is one raw unit. `MIN` and `MAX` are the raw `i64` limits.

Every multiplication, division, scaling and square root is computed exactly in 128-bit integers and rounded once, to nearest with ties to even. The rule is symmetric about zero: `round(−x) = −round(x)`, so a mirrored simulation stays bit-exact under negation. `Fx::MIN` is the only value without a positive counterpart.

Narrowing back to `i64` is checked. Overflow, division by zero and domain errors return `MathError` (`Overflow`, `DivideByZero`, `Domain`). Nothing saturates, wraps or panics, and no result depends on the `overflow-checks` build setting.

- `from_int` takes any `i32`; every one is representable.
- `from_ratio(num, den)` is `num / den`, rounded once.
- `mul_div(num, den)` is `self × num ÷ den` with one rounding, for exact rational scaling such as `÷ 120` or `× 40 ÷ 11`.
- `checked_neg` and `checked_abs` fail only for `Fx::MIN`.
- `sqrt` rounds to nearest; a negative input is a domain error.
- `hypot(a, b)` is `sqrt(a² + b²)` from the exact 128-bit sum of squares, rounded once.
- `square_wide` is the exact square in Q64.64 (`raw²`), for comparing magnitudes without a square root.
- `clamp(lo, hi)` is `max(lo, min(self, hi))`. It never panics: when `lo > hi` the result is `lo`.
- There are no transcendental functions. Bake such constants into the rules instead.
- `to_f64` and `Vec3::to_f64` are for presentation only. Never feed their result back into authoritative state.

## Literals

`fx!(literal)` is a compile-time `Fx` constant. An invalid or out-of-range literal does not compile. `Fx::lit` does the same inside a `const` item and panics at run time on bad input. `Fx::parse` returns an error instead and is the one to use on untrusted text.

The grammar is an optional sign, digits with an optional fraction, and an optional exponent of up to three digits (`"0.2387"`, `"-1.064"`, `"1e-6"`). Underscores are digit separators. Up to 27 significant digits are accepted; leading zeros do not count. A value more than 38 decimal places below one rounds to zero. The decimal value is rounded once, to nearest with ties to even.

## Calc

The arithmetic operators on `Fx` return a `Calc`: a checked expression. Each operation rounds as its `checked_*` method does. Operands evaluate left to right as in any Rust expression, and the first error in that order is kept. `Calc::get` returns the value or that first error. `Calc` is `must_use`.

## Vec3

`Vec3` has public `x`, `y` and `z` components; its operations are checked. Addition and subtraction are exact. `checked_scale` rounds once per component. Dot products, cross products, lengths and distances accumulate exact 128-bit products and round once, so they do not depend on component order beyond the sum. `length_squared_wide` never overflows, since each square is at most 2^126. `lerp` is `self + (to − self) × t` per component. `normalize` divides each component by the rounded length; a zero vector is a domain error.

## wide

The `wide` module holds the 128-bit rounding primitives the rest is built on. Each computes the exact rational result first and rounds once, to nearest with ties to even, symmetrically about zero.

- `div_round(n, d)` fails with `DivideByZero` when `d` is zero and with `Overflow` when the quotient leaves `i128`.
- `div_round_u128` is the unsigned form.
- `shr_round(n, bits)` is `div_round(n, 2^bits)` without a division, for `bits` in `1..=126`. Any other shift is a domain error.
- `sqrt_round` is the integer square root rounded to nearest. An integer never has an exact half, so no tie rule applies.
- `narrow` converts to `i64` or fails with `Overflow`.
