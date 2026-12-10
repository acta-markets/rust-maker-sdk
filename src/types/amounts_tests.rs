use super::*;

#[test]
fn display_views_divide_by_their_scale() {
    assert!((Strike::new(86_500_000_000).as_decimal() - 86.5).abs() < f64::EPSILON);
    assert!((Price::new(1_250_000_000).as_decimal() - 1.25).abs() < f64::EPSILON);
    assert!((Quantity::new(3_500_000_000).to_units(Decimals::new(9)) - 3.5).abs() < f64::EPSILON);
    assert!((Quantity::new(42).to_units(Decimals::new(0)) - 42.0).abs() < f64::EPSILON);
}
