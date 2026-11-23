//! The bend shape: an exponential bow per segment, as the bend of the
//! segment's first point says. It never overshoots: between two points it
//! stays between their values.
//!
//! Across a segment, at `t` from 0.0 to 1.0, the curve runs
//! `y0 + (y1 - y0) * f(t)` with `f(t) = expm1(a t) / expm1(a)`. The exponent
//! `a` is `-4 atanh(bend)`, the same as `2 ln((1 - m) / m)` with
//! `m = (1 + bend) / 2`: at the middle of the segment the curve has come the
//! share `m` of the way from the first point to the second. A bend of 0.0
//! gives `a = 0.0` and a straight line. A positive bend starts fast, as
//! seen from the first point toward the second.
//!
//! Splitting a segment at a share `s` of its width keeps the curve exactly:
//! the left part takes the exponent `a * s`, the right part `a * (1 - s)`.
//! Merging two segments adds their exponents. The editor of midi-transform
//! does both when it adds or removes a point (`curve/bend.ts` in its web
//! UI); the tests here check the rules against the curve the processor
//! plays.

use super::CurvePoint;

/// The exponent of a segment with `bend`: `-4 atanh(bend)`. Up to 9.19 either
/// way at `Curve::MAX_BEND`.
pub(super) fn exponent(bend: f64) -> f64 {
    -4.0 * bend.atanh()
}

/// The exponent of each segment, from the bend of its first point.
pub(super) fn exponents(points: &[CurvePoint]) -> Vec<f64> {
    points[..points.len() - 1]
        .iter()
        .map(|point| exponent(point.bend))
        .collect()
}

/// The value at `t`, from 0.0 to 1.0 across the segment from `start` to
/// `end`, of the bow with `exponent`.
pub(super) fn value_at(start: CurvePoint, end: CurvePoint, exponent: f64, t: f64) -> f64 {
    // `exp_m1` keeps its accuracy for small exponents, where the plain
    // form loses it. An exponent below `f64::EPSILON` runs straight: its
    // bow differs from the line by less than rounding, while the ratio
    // would lose its precision once `exponent * t` is subnormal.
    let share = if exponent.abs() < f64::EPSILON {
        t
    } else {
        (exponent * t).exp_m1() / exponent.exp_m1()
    };
    start.y + (end.y - start.y) * share
}

#[cfg(test)]
mod tests {
    use super::super::testing::sampled;
    use super::super::{Curve, CurvePoint, CurveShape};
    use super::exponent;

    /// The bend of a segment with `exponent`: `-tanh(exponent / 4)`, the
    /// inverse of `exponent()`, kept within `Curve::MAX_BEND`. The rule of
    /// `bendOfExponent()` in the editor's `curve/bend.ts`.
    fn bend_of(exponent: f64) -> f64 {
        (-(exponent / 4.0).tanh()).clamp(-Curve::MAX_BEND, Curve::MAX_BEND)
    }

    /// The bends of the two parts of a segment with `bend`, split at the
    /// share `share` of its width. The rule of `splitBend()` in the
    /// editor's `curve/bend.ts`.
    fn split(bend: f64, share: f64) -> (f64, f64) {
        let whole = exponent(bend);
        (bend_of(whole * share), bend_of(whole * (1.0 - share)))
    }

    /// The bend of the segment that two segments with `left` and `right`
    /// become when the point between them goes. The rule of `mergeBends()`
    /// in the editor's `curve/bend.ts`. A straight segment leaves the other
    /// bend exactly as it was.
    fn merge(left: f64, right: f64) -> f64 {
        if left == 0.0 {
            return right;
        }
        if right == 0.0 {
            return left;
        }
        bend_of(exponent(left) + exponent(right))
    }

    /// A bend curve through points at these coordinates with these bends.
    fn bend_curve(points: &[(f64, f64, f64)]) -> Curve {
        let points = points
            .iter()
            .map(|&(x, y, bend)| CurvePoint::new(x, y).with_bend(bend))
            .collect();
        Curve::new(CurveShape::Bend, points).expect("valid points")
    }

    #[test]
    fn test_a_bend_runs_through_its_points_and_its_middle() {
        for bend in [-Curve::MAX_BEND, -0.5, -1e-12, 0.0, 1e-12, 0.3, Curve::MAX_BEND] {
            let curve = bend_curve(&[(0.2, 0.1, bend), (0.6, 0.9, 0.0)]);
            assert!((curve.value_at(0.2) - 0.1).abs() < 1e-12, "{bend}");
            assert!((curve.value_at(0.6) - 0.9).abs() < 1e-12, "{bend}");
            // At the middle it has come the share (1 + bend) / 2 of the way.
            let middle = 0.1 + 0.8 * (1.0 + bend) / 2.0;
            assert!((curve.value_at(0.4) - middle).abs() < 1e-12, "{bend}");
        }
    }

    #[test]
    fn test_no_bend_runs_straight() {
        let curve = bend_curve(&[(0.0, 0.2, 0.0), (1.0, 0.8, 0.0)]);
        for x in [0.1, 0.25, 0.5, 0.9] {
            assert!((curve.value_at(x) - (0.2 + 0.6 * x)).abs() < 1e-15, "{x}");
        }
    }

    #[test]
    fn test_a_tiny_bend_runs_straight() {
        // Bends whose exponent times x is subnormal would lose their
        // precision in the bow's ratio.
        for bend in [5e-324, -5e-324, 1e-320, 1e-300, 1e-17] {
            let curve = bend_curve(&[(0.0, 0.0, bend), (1.0, 1.0, 0.0)]);
            for x in [0.3, 0.7] {
                assert!((curve.value_at(x) - x).abs() < 1e-15, "{bend} {x}");
            }
        }
    }

    #[test]
    fn test_a_positive_bend_starts_fast_also_downward() {
        let rising = bend_curve(&[(0.0, 0.0, 0.5), (1.0, 1.0, 0.0)]);
        assert!(rising.value_at(0.25) > 0.25);
        // Seen from the first point toward the second: down fast, then slow.
        let falling = bend_curve(&[(0.0, 1.0, 0.5), (1.0, 0.0, 0.0)]);
        assert!(falling.value_at(0.25) < 0.75);
        assert!((rising.value_at(0.3) + falling.value_at(0.3) - 1.0).abs() < 1e-15);
    }

    #[test]
    fn test_a_bend_stays_between_the_values_of_each_segment() {
        let curve = bend_curve(&[
            (0.0, 0.0, Curve::MAX_BEND),
            (0.3, 1.0, -Curve::MAX_BEND),
            (0.5, 0.2, 0.4),
            (1.0, 0.6, 0.0),
        ]);
        let values = sampled(&curve, 1000);
        let segments = [(0.0, 0.3, 0.0, 1.0), (0.3, 0.5, 0.2, 1.0), (0.5, 1.0, 0.2, 0.6)];
        for (step, value) in values.iter().enumerate() {
            let x = step as f64 / 1000.0;
            let &(_, _, low, high) = segments
                .iter()
                .find(|&&(start, end, _, _)| (start..=end).contains(&x))
                .unwrap();
            assert!((low..=high).contains(value), "{value} at {x}");
        }
        // Within a segment it never turns back.
        for pair in values[..300].windows(2) {
            assert!(pair[1] >= pair[0]);
        }
    }

    #[test]
    fn test_the_largest_bend_has_an_exponent_of_9_19() {
        assert!((exponent(Curve::MAX_BEND).abs() - 9.19).abs() < 0.005);
        assert_eq!(exponent(0.0), 0.0);
        // The exponent and the bend turn into each other.
        for bend in [-0.9, -0.2, 0.0, 0.45, Curve::MAX_BEND] {
            assert!((bend_of(exponent(bend)) - bend).abs() < 1e-14, "{bend}");
        }
    }

    #[test]
    fn test_a_split_keeps_the_curve() {
        for (bend, share) in [(0.6, 0.3), (-0.95, 0.5), (Curve::MAX_BEND, 0.9), (-0.2, 0.01)] {
            let (start, end) = ((0.1, 0.2), (0.7, 0.95));
            let whole = bend_curve(&[(start.0, start.1, bend), (end.0, end.1, 0.0)]);
            let x = start.0 + (end.0 - start.0) * share;
            let (left, right) = split(bend, share);
            let parts = bend_curve(&[
                (start.0, start.1, left),
                (x, whole.value_at(x), right),
                (end.0, end.1, 0.0),
            ]);
            for step in 0..=100 {
                let x = step as f64 / 100.0;
                let error = (whole.value_at(x) - parts.value_at(x)).abs();
                assert!(error < 1e-14, "{bend} at {share}: {error} at {x}");
            }
        }
    }

    #[test]
    fn test_a_merge_undoes_a_split() {
        for (bend, share) in [(0.6, 0.3), (-0.95, 0.5), (Curve::MAX_BEND, 0.9), (0.0, 0.4)] {
            let (left, right) = split(bend, share);
            assert!((merge(left, right) - bend).abs() < 1e-14, "{bend} at {share}");
        }
        // Two bends that add up to more than the largest one give it.
        assert_eq!(merge(0.9, 0.9), Curve::MAX_BEND);
        assert_eq!(merge(-0.9, -0.9), -Curve::MAX_BEND);
        // Opposite bends cancel.
        assert!(merge(0.5, -0.5).abs() < 1e-15);
    }

    #[test]
    fn test_values_the_web_ui_checks() {
        // The same values as examples/midi-transform/webview/test/curve-hermite-bend.test.ts,
        // which checks that the editor draws the curve the processor plays
        // and splits and merges bends as here.
        let curve = bend_curve(&[(0.0, 0.1, 0.6), (0.3, 0.8, -0.9), (0.7, 0.4, 0.25), (1.0, 1.0, 0.0)]);
        let expected = [
            (0.1, 0.5503518036326028),
            (0.2, 0.7290740353431452),
            (0.35, 0.7987913359667447),
            (0.5, 0.78),
            (0.65, 0.6089894680165217),
            (0.8, 0.6705825054081134),
            (0.95, 0.937349503244868),
        ];
        for (x, y) in expected {
            assert!((curve.value_at(x) - y).abs() < 1e-12, "{x}: {}", curve.value_at(x));
        }

        let (left, right) = split(0.6, 0.3);
        assert!((left - 0.2049978814687217).abs() < 1e-12, "{left}");
        assert!((right - 0.4504008506480095).abs() < 1e-12, "{right}");
        let merged = merge(0.3, -0.7);
        assert!((merged - -0.5063291139240506).abs() < 1e-12, "{merged}");
    }
}
