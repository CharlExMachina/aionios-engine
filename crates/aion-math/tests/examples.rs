use aion_math::{Fx, MathError, Vec3, fx};

#[test]
fn distance_and_rational_scaling() -> Result<(), MathError> {
    let start = Vec3::new(fx!(-1.5), fx!(0.25), fx!(3));
    let end = Vec3::new(fx!(1.5), fx!(4.25), fx!(3));
    let distance = start.distance(end)?;
    assert_eq!(distance, fx!(5));
    let per_tick = (distance * fx!(0.5)).mul_div(1, 120).get()?;
    assert_eq!(per_tick, distance.checked_mul(Fx::HALF)?.mul_div(1, 120)?);
    Ok(())
}

#[test]
fn calc_keeps_the_first_error() -> Result<(), MathError> {
    let rise = (fx!(1.75) - fx!(0.5)) * fx!(2) + Fx::HALF;
    assert_eq!(rise.get()?, fx!(3));
    assert_eq!((Fx::MAX + Fx::ONE).get(), Err(MathError::Overflow));
    assert_eq!((Fx::ONE / Fx::ZERO).get(), Err(MathError::DivideByZero));
    Ok(())
}

#[test]
fn fx_literals_round_at_compile_time() {
    assert_eq!(fx!(0.5), Fx::HALF);
    assert_eq!(fx!(-1.064).raw(), -4_569_845_203);
    assert_eq!(fx!(1e-6).raw(), 4_295);
}
