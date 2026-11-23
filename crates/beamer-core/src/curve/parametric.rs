//! The shapes whose spans are parametric cubics, x(t) and y(t): B-spline
//! and Bezier. Every span is turned into cubic coefficients when the curve
//! is created; a value solves x(t) = x for t by bisection.
//!
//! The B-spline is clamped and uniform, of degree `min(3, n - 1)` for `n`
//! points: two points give a line, three a quadratic, four or more a cubic.
//! It runs through the first and the last point and is drawn toward the
//! others, staying inside the hull of its points. Its x rises with t, as
//! the x of its points rises.
//!
//! A Bezier span runs from a point to the next with the handle after the
//! first and the one before the second as its inner control points. An
//! automatic handle (None) follows the monotone slope at its point, a third
//! of the segment long, so that a curve with only automatic handles is the
//! monotone curve. Every handle is used as its effective handle: scaled
//! along its direction, keeping its angle, so that its x stays within the
//! segment and its y within 0.0 to 1.0. With both handles within the
//! segment by x, the x of the span never falls, so the curve stays a
//! function of x; at worst it has a vertical tangent, which is why the
//! solver bisects.
//!
//! The editor of midi-transform computes the same spans with the same
//! operations in the same order (`curve/parametric.ts` in its web UI), so
//! that both agree to 1e-12.

use super::{hermite, CurveHandle, CurvePoint};

/// How many times the solver halves t for a value, so that the work per
/// value is bounded. The editor's TypeScript (`curve/parametric.ts` in
/// midi-transform's web UI) takes the same, so that both agree to 1e-12.
pub(super) const PARAMETRIC_STEPS: u32 = 48;

/// The coefficients of a polynomial of at most the third degree, from the
/// constant one up.
type Cubic = [f64; 4];

/// A span of a parametric curve: x and y as cubics of t from 0.0 to 1.0.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Span {
    x: Cubic,
    y: Cubic,
}

impl Span {
    /// The span of the cubic Bezier from `start` through the control points
    /// `first` and `second` to `end`, each as x and y.
    fn bezier(start: [f64; 2], first: [f64; 2], second: [f64; 2], end: [f64; 2]) -> Self {
        let coefficients = |axis: usize| -> Cubic {
            let (p0, p1, p2, p3) = (start[axis], first[axis], second[axis], end[axis]);
            [
                p0,
                3.0 * (p1 - p0),
                3.0 * (p0 - 2.0 * p1 + p2),
                p3 - p0 + 3.0 * (p1 - p2),
            ]
        };
        Self {
            x: coefficients(0),
            y: coefficients(1),
        }
    }
}

/// The value of `cubic` at `t`, by Horner's rule.
fn cubic_at(cubic: &Cubic, t: f64) -> f64 {
    ((cubic[3] * t + cubic[2]) * t + cubic[1]) * t + cubic[0]
}

/// The value at `x` of the curve made of `spans`, with `x` between the
/// first and the last point. Finds the span whose x starts at or before
/// `x`, then halves t `PARAMETRIC_STEPS` times to find where x(t) reaches
/// `x`.
pub(super) fn value_at(spans: &[Span], x: f64) -> f64 {
    let index = spans.partition_point(|span| span.x[0] <= x).max(1) - 1;
    let span = &spans[index];
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..PARAMETRIC_STEPS {
        let middle = 0.5 * (low + high);
        if cubic_at(&span.x, middle) < x {
            low = middle;
        } else {
            high = middle;
        }
    }
    cubic_at(&span.y, 0.5 * (low + high))
}

/// The spans of the clamped uniform B-spline with `points` as its control
/// points, of degree `min(3, n - 1)`: one span fewer than the points beyond
/// the degree.
///
/// The knots are counted in spans: `degree + 1` at 0, one at each border
/// between two spans and `degree + 1` at the end. Over each span the basis
/// functions of its control points come from the recursion of Cox and
/// de Boor, as polynomials of t across the span.
pub(super) fn b_spline_spans(points: &[CurvePoint]) -> Vec<Span> {
    let count = points.len();
    let degree = (count - 1).min(3);
    let span_count = count - degree;
    let knot = |index: usize| index.saturating_sub(degree).min(span_count) as f64;

    (0..span_count)
        .map(|span| {
            let start = span as f64;
            // `basis[j]` is the basis function of control point `span + j`
            // at the degree reached so far. At degree 0 only the function
            // of the span's own knot interval is not 0.
            let mut basis: [Cubic; 4] = [[0.0; 4]; 4];
            basis[degree] = [1.0, 0.0, 0.0, 0.0];
            for level in 1..=degree {
                let mut next: [Cubic; 4] = [[0.0; 4]; 4];
                for j in degree - level..=degree {
                    let index = span + j;
                    // The part that rises from knot `index`, with the
                    // function of the same control point one degree lower.
                    if j > degree - level {
                        let width = knot(index + level) - knot(index);
                        if width > 0.0 {
                            add_times_linear(&mut next[j], &basis[j], start - knot(index), 1.0, width);
                        }
                    }
                    // The part that falls to knot `index + level + 1`, with
                    // the function of the next control point one degree
                    // lower.
                    if j < degree {
                        let width = knot(index + level + 1) - knot(index + 1);
                        if width > 0.0 {
                            add_times_linear(
                                &mut next[j],
                                &basis[j + 1],
                                knot(index + level + 1) - start,
                                -1.0,
                                width,
                            );
                        }
                    }
                }
                basis = next;
            }

            let mut x = [0.0; 4];
            let mut y = [0.0; 4];
            for (j, function) in basis.iter().enumerate().take(degree + 1) {
                let point = points[span + j];
                for power in 0..4 {
                    x[power] += function[power] * point.x;
                    y[power] += function[power] * point.y;
                }
            }
            Span { x, y }
        })
        .collect()
}

/// Adds `polynomial` times `(constant + slope * t) / width` to `sum`.
/// `polynomial` is at most of the second degree, so that the product fits.
fn add_times_linear(sum: &mut Cubic, polynomial: &Cubic, constant: f64, slope: f64, width: f64) {
    for power in 0..4 {
        let lower = if power > 0 { polynomial[power - 1] } else { 0.0 };
        sum[power] += (constant * polynomial[power] + slope * lower) / width;
    }
}

/// The spans of the Bezier curve through `points`, one per segment, with
/// the effective handles of the points as their inner control points.
pub(super) fn bezier_spans(points: &[CurvePoint]) -> Vec<Span> {
    let slopes = hermite::monotone_slopes(points);
    points
        .windows(2)
        .enumerate()
        .map(|(index, pair)| {
            let (start, end) = (pair[0], pair[1]);
            let width = end.x - start.x;
            let after = effective_handle(
                start,
                start.after.unwrap_or_else(|| automatic_after(slopes[index], width)),
                width,
            );
            let before = effective_handle(
                end,
                end.before.unwrap_or_else(|| automatic_before(slopes[index + 1], width)),
                width,
            );
            Span::bezier(
                [start.x, start.y],
                [start.x + after.dx, start.y + after.dy],
                [end.x + before.dx, end.y + before.dy],
                [end.x, end.y],
            )
        })
        .collect()
}

/// The automatic handle after a point with `slope`, whose segment after it
/// is `width` wide: along the slope, a third of the segment long by x.
fn automatic_after(slope: f64, width: f64) -> CurveHandle {
    CurveHandle::new(width / 3.0, slope * width / 3.0)
}

/// The automatic handle before a point with `slope`, whose segment before
/// it is `width` wide.
fn automatic_before(slope: f64, width: f64) -> CurveHandle {
    CurveHandle::new(-width / 3.0, -slope * width / 3.0)
}

/// What `handle` of `point` does in a segment `width` wide: the handle
/// scaled along its direction so that its x stays within the segment and
/// its y within 0.0 to 1.0. A handle straight up or down is held by y
/// alone.
fn effective_handle(point: CurvePoint, handle: CurveHandle, width: f64) -> CurveHandle {
    let mut scale: f64 = 1.0;
    if handle.dx != 0.0 {
        scale = scale.min(width / handle.dx.abs());
    }
    if handle.dy > 0.0 {
        scale = scale.min((1.0 - point.y) / handle.dy);
    } else if handle.dy < 0.0 {
        scale = scale.min(point.y / -handle.dy);
    }
    CurveHandle::new(handle.dx * scale, handle.dy * scale)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{curve, sampled};
    use super::super::{Curve, CurveHandle, CurvePoint, CurveShape};
    use super::{b_spline_spans, cubic_at};

    /// The Bezier curve through `points` with their handles.
    fn bezier(points: Vec<CurvePoint>) -> Curve {
        Curve::new(CurveShape::Bezier, points).expect("valid points")
    }

    /// The point of the cubic Bezier from `p0` to `p3` at `t`.
    fn bezier_point(p0: (f64, f64), p1: (f64, f64), p2: (f64, f64), p3: (f64, f64), t: f64) -> (f64, f64) {
        let s = 1.0 - t;
        let at = |a: f64, b: f64, c: f64, d: f64| s * s * s * a + 3.0 * s * s * t * b + 3.0 * s * t * t * c + t * t * t * d;
        (at(p0.0, p1.0, p2.0, p3.0), at(p0.1, p1.1, p2.1, p3.1))
    }

    #[test]
    fn test_b_spline_of_two_points_is_a_line() {
        let line = curve(CurveShape::BSpline, &[(0.2, 0.1), (0.8, 0.7)]);
        for x in [0.3, 0.5, 0.75] {
            assert!((line.value_at(x) - (x - 0.1)).abs() < 1e-12, "{x}");
        }
    }

    #[test]
    fn test_b_spline_of_three_points_is_a_quadratic() {
        let points = [(0.0, 0.0), (0.3, 1.0), (1.0, 0.2)];
        let quadratic = curve(CurveShape::BSpline, &points);
        for t in [0.1, 0.25, 0.5, 0.8] {
            let s: f64 = 1.0 - t;
            let at = |a: f64, b: f64, c: f64| s * s * a + 2.0 * s * t * b + t * t * c;
            let x = at(points[0].0, points[1].0, points[2].0);
            let y = at(points[0].1, points[1].1, points[2].1);
            assert!((quadratic.value_at(x) - y).abs() < 1e-12, "{t}");
        }
    }

    #[test]
    fn test_b_spline_of_four_points_is_the_cubic_bezier_of_them() {
        let points = [(0.0, 0.1), (0.2, 0.9), (0.7, 0.0), (1.0, 0.8)];
        let cubic = curve(CurveShape::BSpline, &points);
        for t in [0.1, 0.3, 0.5, 0.9] {
            let (x, y) = bezier_point(points[0], points[1], points[2], points[3], t);
            assert!((cubic.value_at(x) - y).abs() < 1e-12, "{t}");
        }
    }

    #[test]
    fn test_b_spline_spans_meet_smoothly() {
        // Seven points give four cubic spans. Where two meet, their values
        // and their first two derivatives agree.
        let points: Vec<_> = [(0.0, 0.0), (0.1, 0.8), (0.3, 0.2), (0.5, 0.9), (0.6, 0.4), (0.8, 0.1), (1.0, 1.0)]
            .iter()
            .map(|&(x, y)| CurvePoint::new(x, y))
            .collect();
        let spans = b_spline_spans(&points);
        assert_eq!(spans.len(), 4);
        let derivative = |cubic: &[f64; 4]| [cubic[1], 2.0 * cubic[2], 3.0 * cubic[3], 0.0];
        for pair in spans.windows(2) {
            for (end, start) in [(pair[0].x, pair[1].x), (pair[0].y, pair[1].y)] {
                let (end_first, start_first) = (derivative(&end), derivative(&start));
                let (end_second, start_second) = (derivative(&end_first), derivative(&start_first));
                assert!((cubic_at(&end, 1.0) - cubic_at(&start, 0.0)).abs() < 1e-12);
                assert!((cubic_at(&end_first, 1.0) - cubic_at(&start_first, 0.0)).abs() < 1e-12);
                assert!((cubic_at(&end_second, 1.0) - cubic_at(&start_second, 0.0)).abs() < 1e-12);
            }
        }
        // It starts at the first point and ends at the last.
        assert_eq!(cubic_at(&spans[0].x, 0.0), 0.0);
        assert_eq!(cubic_at(&spans[0].y, 0.0), 0.0);
        assert!((cubic_at(&spans[3].x, 1.0) - 1.0).abs() < 1e-12);
        assert!((cubic_at(&spans[3].y, 1.0) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn test_b_spline_stays_within_its_points_and_runs_into_the_ends() {
        let points = [(0.1, 0.3), (0.2, 0.9), (0.25, 0.35), (0.6, 0.8), (0.9, 0.4)];
        let spline = curve(CurveShape::BSpline, &points);
        for y in sampled(&spline, 1000) {
            assert!((0.3..=0.9).contains(&y), "{y}");
        }
        assert!((spline.value_at(0.1 + 1e-12) - 0.3).abs() < 1e-9);
        assert!((spline.value_at(0.9 - 1e-12) - 0.4).abs() < 1e-9);
        // The inner points are drawn toward, not run through.
        assert!((spline.value_at(0.2) - 0.9).abs() > 0.1);
    }

    #[test]
    fn test_bezier_with_automatic_handles_is_the_monotone_curve() {
        let points = [(0.0, 0.1), (0.3, 0.2), (0.45, 0.8), (0.7, 0.6), (0.72, 0.6), (1.0, 1.0)];
        let monotone = curve(CurveShape::Monotone, &points);
        let automatic = curve(CurveShape::Bezier, &points);
        for (bezier, monotone) in sampled(&automatic, 1000).iter().zip(sampled(&monotone, 1000)) {
            assert!((bezier - monotone).abs() < 1e-12, "{bezier} and {monotone}");
        }
    }

    #[test]
    fn test_bezier_runs_through_every_point() {
        let handle = |dx, dy| Some(CurveHandle::new(dx, dy));
        let curve = bezier(vec![
            CurvePoint::new(0.0, 0.1).with_handles(None, handle(0.2, 0.5)),
            CurvePoint::new(0.4, 0.7).with_handles(handle(-0.1, 0.2), handle(0.0, -0.3)),
            CurvePoint::new(0.6, 0.2),
            CurvePoint::new(1.0, 0.9).with_handles(handle(-0.3, 0.0), None),
        ]);
        for point in curve.points() {
            assert!((curve.value_at(point.x) - point.y).abs() < 1e-12, "{}", point.x);
        }
    }

    #[test]
    fn test_bezier_follows_its_handles() {
        let (p0, p3) = ((0.2, 0.1), (0.8, 0.6));
        let (after, before) = ((0.3, 0.6), (-0.1, -0.1));
        let curve = bezier(vec![
            CurvePoint::new(p0.0, p0.1).with_handles(None, Some(CurveHandle::new(after.0, after.1))),
            CurvePoint::new(p3.0, p3.1).with_handles(Some(CurveHandle::new(before.0, before.1)), None),
        ]);
        let p1 = (p0.0 + after.0, p0.1 + after.1);
        let p2 = (p3.0 + before.0, p3.1 + before.1);
        for t in [0.1, 0.4, 0.7, 0.95] {
            let (x, y) = bezier_point(p0, p1, p2, p3, t);
            assert!((curve.value_at(x) - y).abs() < 1e-12, "{t}");
        }
    }

    #[test]
    fn test_bezier_handles_are_scaled_to_fit_along_their_direction() {
        let with_after = |dx, dy| {
            bezier(vec![
                CurvePoint::new(0.0, 0.2).with_handles(None, Some(CurveHandle::new(dx, dy))),
                CurvePoint::new(0.5, 0.5),
                CurvePoint::new(1.0, 0.6),
            ])
        };
        // Twice the segment's width by x plays as the segment's width.
        let long = with_after(1.0, 0.2);
        let fitting = with_after(0.5, 0.1);
        assert_eq!(sampled(&long, 200), sampled(&fitting, 200));
        // Above 1.0 by y plays as up to 1.0 by y.
        let high = with_after(0.4, 1.6);
        let fitting = with_after(0.2, 0.8);
        assert_eq!(sampled(&high, 200), sampled(&fitting, 200));
        // Straight up is held by y alone.
        let up = with_after(0.0, 3.0);
        let fitting = with_after(0.0, 0.8);
        assert_eq!(sampled(&up, 200), sampled(&fitting, 200));
    }

    #[test]
    fn test_bezier_with_the_longest_handles_stays_a_function() {
        // Both handles as wide as the segment and opposed by y: at the middle
        // the curve stands vertical.
        let curve = bezier(vec![
            CurvePoint::new(0.0, 0.0).with_handles(None, Some(CurveHandle::new(1.0, 0.0))),
            CurvePoint::new(1.0, 1.0).with_handles(Some(CurveHandle::new(-1.0, 0.0)), None),
        ]);
        let values = sampled(&curve, 1000);
        for pair in values.windows(2) {
            assert!(pair[1] >= pair[0], "the curve falls: {} to {}", pair[0], pair[1]);
        }
        // Where the curve stands vertical, x hardly changes with t, so the
        // solver finds t (so also y) to about the cube root of the precision
        // of x.
        assert!((curve.value_at(0.5) - 0.5).abs() < 1e-4);
        assert!(values.iter().all(|value| (0.0..=1.0).contains(value)));
    }

    #[test]
    fn test_bezier_can_turn_within_a_segment_but_stays_in_range() {
        let curve = bezier(vec![
            CurvePoint::new(0.0, 0.5).with_handles(None, Some(CurveHandle::new(0.3, 2.0))),
            CurvePoint::new(1.0, 0.5).with_handles(Some(CurveHandle::new(-0.3, -2.0)), None),
        ]);
        let values = sampled(&curve, 1000);
        // The handles are scaled to reach 1.0 and 0.0 by y, which the curve
        // comes toward but does not reach.
        assert!(values.iter().any(|&value| value > 0.6));
        assert!(values.iter().any(|&value| value < 0.4));
        assert!(values.iter().all(|value| (0.0..=1.0).contains(value)));
    }

    #[test]
    fn test_values_the_web_ui_checks() {
        // The same values as examples/midi-transform/webview/test/curve-parametric.test.ts,
        // which checks that the editor draws the curve the processor plays.
        let points = [(0.0, 0.1), (0.3, 0.2), (0.45, 0.8), (0.7, 0.6), (1.0, 1.0)];
        let b_spline = curve(CurveShape::BSpline, &points);
        let quadratic = curve(CurveShape::BSpline, &[(0.1, 0.0), (0.3, 1.0), (0.9, 0.4)]);
        let handle = |dx, dy| Some(CurveHandle::new(dx, dy));
        let bezier = bezier(vec![
            CurvePoint::new(0.0, 0.1).with_handles(None, handle(0.2, 0.5)),
            CurvePoint::new(0.3, 0.2),
            CurvePoint::new(0.45, 0.8).with_handles(handle(-0.1, 0.2), handle(0.0, -0.3)),
            CurvePoint::new(0.7, 0.6).with_handles(handle(-0.5, 0.1), None),
            CurvePoint::new(1.0, 1.0).with_handles(handle(-0.1, 0.4), None),
        ]);
        let expected = [
            (&b_spline, 0.1, 0.1446851339125278),
            (&b_spline, 0.35, 0.4079685870016406),
            (&b_spline, 0.5, 0.620823446185583),
            (&b_spline, 0.65, 0.6819310787258973),
            (&b_spline, 0.9, 0.8771705921744496),
            (&quadratic, 0.2, 0.3455844122715716),
            (&quadratic, 0.5, 0.6249223594996214),
            (&quadratic, 0.8, 0.4911688245431431),
            (&bezier, 0.1, 0.29795216660029655),
            (&bezier, 0.35, 0.5279810060990935),
            (&bezier, 0.5, 0.6053703127243922),
            (&bezier, 0.6, 0.6112717934407426),
            (&bezier, 0.9, 0.8202621596278644),
        ];
        for (curve, x, y) in expected {
            assert!((curve.value_at(x) - y).abs() < 1e-12, "{:?} at {x}: {}", curve.shape(), curve.value_at(x));
        }
    }
}
