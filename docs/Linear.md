# Linear algebra

`aion.linear` is the vector, quaternion and matrix math of the engine and its games. Every result has the bits glam 0.32.1 gives with its `libm` feature on aarch64, because stored fixtures and digests hash those bits. The package holds only what the engine and the games call.

It adds two things to Blood's own `math` package: the `f64` types, which `math` does not have, and the `f32` operations whose last bits differ in `math`.

## Types

| Precision | Types |
| --- | --- |
| `f64` | `aion.linear.DVec2`, `DVec3`, `DVec4`, `DQuat`, `DMat3`, `DMat4` |
| `f32` | `math.Vec2`, `math.Vec3`, `math.Vec4`, `math.Quat`, `math.Mat3`, `math.Mat4` |

Vectors and quaternions copy. `DMat3` and `DMat4` move, so a copy of 72 or 128 bytes is always a written `clone()`. Matrices are column-major. `to_array` and `from_array` use the memory order of the fields. The default of a matrix or quaternion is the identity and the default of a vector is zero.

## Which f32 function to call

These `math` methods give the same bits as glam, and the parity test covers each. Call them directly.

| Type | Methods |
| --- | --- |
| `Vec2` | `add`, `mul`, `scale`, `div`, `extend`, `splat`, `length` |
| `Vec3` | `add`, `sub`, `mul`, `scale`, `div`, `neg`, `dot`, `cross`, `length`, `length_sq`, `distance`, `extend`, `truncate`, `splat`, `abs` |
| `Vec4` | `truncate`, `scale` |
| `Mat3` | `from_mat4` |
| `Mat4` | `mul`, `mul_vec4`, `transform_point3`, `transform_vector3`, `from_cols`, `from_translation`, `from_scale` |

These `math` methods compile and look right, and their last bits differ. Call the function in the right column wherever a result reaches a fixture, a digest or a stored value.

| `math` | `aion.linear` |
| --- | --- |
| `Vec2.normalize_or_zero`, `Vec2.try_normalize` | `vec2.normalize` |
| `Vec3.min`, `Vec3.max`, `Vec3.lerp` | `vec3.min`, `vec3.max`, `vec3.lerp` |
| `Vec3.normalize_or_zero`, `Vec3.try_normalize` | `vec3.normalize_or_zero`, `vec3.normalize` |
| `Quat.normalize_or_identity`, `Quat.slerp` | `quat.normalize`, `quat.slerp` |
| `Mat4.from_rotation_x`, `_y`, `_z` | `mat4.from_rotation_x`, `_y`, `_z` |
| `Mat4.from_scale_rotation_translation` | `mat4.from_parts` |
| `Mat4.determinant` | `mat4.determinant` |

`Vec4.dot`, `Vec4.length` and `Quat.dot` also differ. Nothing calls them, so `aion.linear` has no counterpart. No other `math` method has been compared with glam. Compare one before its result reaches a fixture.

Two spellings need care:

- Dividing by a scalar is `v.div(math.Vec3.splat(s))`. `v.scale(1.0 / s)` rounds twice.
- `DVec3.exceeds(a, b)` is true when any component of `a` is greater. For "any component is less", swap the operands.

## Order of operations

A sum of three products is `(x + y) + z`. A four-component `f64` sum is `((x + y) + z) + w`. A four-component `f32` sum is `(x + y) + (z + w)`, the order of the aarch64 pairwise add. No operation is fused. This order holds on every target.

`min` and `max` are `a < b ? a : b` and `a > b ? a : b` per component, so a NaN in the first operand gives the second operand. `normalize` multiplies by the reciprocal of the length and does not check for zero. `quat.slerp` takes the short way and falls back to a normalized lerp when the two rotations are closer than one `f32` epsilon.

Sines and cosines come from `aion.libm`. Which NaN an operation returns is not part of the contract.

## Speed

Every type is a struct of plain scalar fields. The compiler vectorizes those into the lane-indexed NEON multiplies the hardware wants. A struct built on `simd<f32, 4>` was slower, because reading one lane to multiply by it moves the value through a general register.

## Parity

`parity_tests.blood` runs 200,000 rounds of random input through every function and compares 22 digests with those of a glam program that draws the same numbers in the same order. One round in eight mixes in zeros, infinities, NaN, subnormals, the largest and smallest magnitudes and raw bit patterns.
