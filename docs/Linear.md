# Linear algebra

`aion.linear` is the vector, quaternion and matrix math of the engine and its games. The bits of every result are fixed, because stored fixtures and digests hash them. So a change to the order in which a function rounds is a change to every fixture. The package holds what the engine and the games call, and the plain `f64` vector operations that belong beside those.

It adds two things to Blood's own `math` package: the `f64` types, which `math` does not have, and the `f32` operations whose last bits differ in `math`.

## Types

| Precision | Types |
| --- | --- |
| `f64` | `aion.linear.DVec2`, `DVec3`, `DVec4`, `DQuat`, `DMat3`, `DMat4` |
| `f32` | `math.Vec2`, `math.Vec3`, `math.Vec4`, `math.Quat`, `math.Mat3`, `math.Mat4` |

Vectors and quaternions copy. `DMat3` and `DMat4` move, so a copy of 72 or 128 bytes is always a written `clone()`. Matrices are column-major. `to_array` and `from_array` use the memory order of the fields. The default of a matrix or quaternion is the identity and the default of a vector is zero.

## Which f32 function to call

These `math` methods give the fixed bits. Call them directly.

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

`Vec4.dot`, `Vec4.length` and `Quat.dot` also differ. Nothing calls them, so `aion.linear` has no counterpart. Compare any other `math` method on every target before its result reaches a fixture.

Two spellings need care:

- Dividing by a scalar is `v.div(math.Vec3.splat(s))`. `v.scale(1.0 / s)` rounds twice.
- `DVec3.exceeds(a, b)` is true when any component of `a` is greater. For "any component is less", swap the operands.

## Order of operations

A sum of three products is `(x + y) + z`. A four-component `f64` sum is `((x + y) + z) + w`. For `f32`, `Mat4.mul`, `mul_vec4` and `transform_point3` also use `((x + y) + z) + w`. The quaternion dot product in `aion.linear` uses `(x + y) + (z + w)`. No operation is fused. This order holds on every target.

`min` and `max` are `a < b ? a : b` and `a > b ? a : b` per component, so a NaN in the first operand gives the second operand. `normalize` multiplies by the reciprocal of the length and does not check for zero. `quat.slerp` takes the short way and falls back to a normalized lerp when the two rotations are closer than one `f32` epsilon.

Sines and cosines come from `aion.libm`. Which NaN an operation returns is not part of the contract.

`aion.libm` also takes whole lists. `sinf_each`, `cosf_each`, `sin_cosf_each` and `atan2f_each` work on eight numbers at a time and give the same bits as `sinf`, `cosf`, `sin_cosf` and `atan2f`. Angles from the whole circle go 7 to 9 times as fast that way on a Ryzen 9 7950X, and 3 to 4 times in Chromium. When every angle of a list is below an eighth of a turn, `sinf` or `cosf` in a loop is faster.

## Speed

Every type is a struct of plain scalar fields. The compiler vectorizes those into the lane-indexed NEON multiplies the hardware wants. A struct built on `simd<f32, 4>` was slower, because reading one lane to multiply by it moves the value through a general register.
