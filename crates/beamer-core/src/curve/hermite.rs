//! The shapes that run through every point with a slope at each: monotone,
//! Catmull-Rom and natural. They share the cubic Hermite spline between two
//! points and differ only in their slopes.

use super::CurvePoint;

/// The value at `t`, from 0.0 to 1.0 across the segment from `start` to
/// `end`, of the cubic Hermite spline with `start_slope` and `end_slope`
/// at the two points.
pub(super) fn value_at(
    start: CurvePoint,
    end: CurvePoint,
    start_slope: f64,
    end_slope: f64,
    t: f64,
) -> f64 {
    let width = end.x - start.x;
    let t2 = t * t;
    let t3 = t2 * t;
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;
    h00 * start.y + h10 * width * start_slope + h01 * end.y + h11 * width * end_slope
}

/// The slopes at the points for a monotone cubic through them, after
/// Fritsch and Carlson in the form of Fritsch and Butland: where the curve
/// turns, the slope is flat, elsewhere it is a weighted harmonic mean of the
/// slopes of the segments beside the point. At the two ends it follows the
/// three-point formula, limited so that the end segments do not overshoot.
pub(super) fn monotone_slopes(points: &[CurvePoint]) -> Vec<f64> {
    let count = points.len();
    let widths: Vec<f64> = points.windows(2).map(|pair| pair[1].x - pair[0].x).collect();
    let secants: Vec<f64> = points
        .windows(2)
        .zip(&widths)
        .map(|(pair, width)| (pair[1].y - pair[0].y) / width)
        .collect();

    // Two points make a straight line.
    if count == 2 {
        return vec![secants[0]; 2];
    }

    let mut slopes = vec![0.0; count];
    for index in 1..count - 1 {
        let (before, after) = (secants[index - 1], secants[index]);
        if before * after > 0.0 {
            let (h0, h1) = (widths[index - 1], widths[index]);
            let w1 = 2.0 * h1 + h0;
            let w2 = h1 + 2.0 * h0;
            slopes[index] = (w1 + w2) / (w1 / before + w2 / after);
        }
    }
    slopes[0] = end_slope(widths[0], widths[1], secants[0], secants[1]);
    slopes[count - 1] = end_slope(
        widths[count - 2],
        widths[count - 3],
        secants[count - 2],
        secants[count - 3],
    );
    slopes
}

/// The slope at an end point from the end segment (`h0`, `d0`) and the one
/// next to it (`h1`, `d1`).
fn end_slope(h0: f64, h1: f64, d0: f64, d1: f64) -> f64 {
    let slope = ((2.0 * h0 + h1) * d0 - h0 * d1) / (h0 + h1);
    if slope * d0 <= 0.0 {
        0.0
    } else if d0 * d1 <= 0.0 && slope.abs() > 3.0 * d0.abs() {
        3.0 * d0
    } else {
        slope
    }
}

/// The slopes at the points for a Catmull-Rom spline through them: at a
/// point between two others the slope of the line through those two, at an
/// end the slope of the end segment.
pub(super) fn catmull_rom_slopes(points: &[CurvePoint]) -> Vec<f64> {
    let count = points.len();
    let slope = |left: usize, right: usize| (points[right].y - points[left].y) / (points[right].x - points[left].x);
    (0..count)
        .map(|index| slope(index.saturating_sub(1), (index + 1).min(count - 1)))
        .collect()
}

/// The slopes at the points for a natural cubic spline through them: smooth
/// up to the second derivative at every point and with none at the two
/// ends. Solves the tridiagonal system of the slopes from the first point
/// to the last and back (the Thomas algorithm), which needs no pivoting:
/// every row weighs more on its own slope than on its neighbors'.
pub(super) fn natural_slopes(points: &[CurvePoint]) -> Vec<f64> {
    let count = points.len();
    let widths: Vec<f64> = points.windows(2).map(|pair| pair[1].x - pair[0].x).collect();
    let secants: Vec<f64> = points
        .windows(2)
        .zip(&widths)
        .map(|(pair, width)| (pair[1].y - pair[0].y) / width)
        .collect();

    // Row `index` of the system reads
    // `lower * slopes[index - 1] + diagonal * slopes[index] + upper * slopes[index + 1] = right`.
    let row = |index: usize| -> (f64, f64, f64, f64) {
        if index == 0 {
            (0.0, 2.0, 1.0, 3.0 * secants[0])
        } else if index == count - 1 {
            (1.0, 2.0, 0.0, 3.0 * secants[count - 2])
        } else {
            let (h0, h1) = (widths[index - 1], widths[index]);
            (
                h1,
                2.0 * (h0 + h1),
                h0,
                3.0 * (h1 * secants[index - 1] + h0 * secants[index]),
            )
        }
    };

    // Forward: each row loses its slope before it, leaving
    // `slopes[index] + uppers[index] * slopes[index + 1] = rights[index]`.
    let mut uppers = vec![0.0; count];
    let mut rights = vec![0.0; count];
    for index in 0..count {
        let (lower, diagonal, upper, right) = row(index);
        let (upper_before, right_before) = if index == 0 {
            (0.0, 0.0)
        } else {
            (uppers[index - 1], rights[index - 1])
        };
        let pivot = diagonal - lower * upper_before;
        uppers[index] = upper / pivot;
        rights[index] = (right - lower * right_before) / pivot;
    }

    // Back: from the last slope to the first.
    let mut slopes = rights;
    for index in (0..count - 1).rev() {
        slopes[index] -= uppers[index] * slopes[index + 1];
    }
    slopes
}

#[cfg(test)]
mod tests {
    use super::super::testing::{curve, sampled};
    use super::super::{Curve, CurvePoint, CurveShape};
    use super::{catmull_rom_slopes, natural_slopes};

    #[test]
    fn test_monotone_runs_through_every_point() {
        let points = [(0.0, 0.1), (0.3, 0.2), (0.45, 0.8), (0.7, 0.6), (1.0, 1.0)];
        let monotone = curve(CurveShape::Monotone, &points);
        for (x, y) in points {
            assert!((monotone.value_at(x) - y).abs() < 1e-12, "{x}");
        }
    }

    #[test]
    fn test_monotone_does_not_overshoot_close_points() {
        // A steep step between two close points, where a natural spline
        // swings below the first and above the last.
        let points = [(0.0, 0.0), (0.48, 0.1), (0.52, 0.9), (1.0, 1.0)];
        let monotone = curve(CurveShape::Monotone, &points);
        let values = sampled(&monotone, 1000);
        for pair in values.windows(2) {
            assert!(pair[1] >= pair[0], "the curve falls: {} to {}", pair[0], pair[1]);
        }
    }

    #[test]
    fn test_monotone_stays_between_the_values_of_each_segment() {
        let points = [(0.0, 0.5), (0.2, 1.0), (0.25, 0.0), (0.6, 0.3), (0.62, 0.3), (1.0, 0.0)];
        let monotone = curve(CurveShape::Monotone, &points);
        for pair in points.windows(2) {
            let (low, high) = (pair[0].1.min(pair[1].1), pair[0].1.max(pair[1].1));
            for step in 0..=100 {
                let x = pair[0].0 + (pair[1].0 - pair[0].0) * step as f64 / 100.0;
                let y = monotone.value_at(x);
                assert!((low - 1e-12..=high + 1e-12).contains(&y), "{y} at {x}");
            }
        }
        // Flat between two points at the same height.
        assert!((monotone.value_at(0.61) - 0.3).abs() < 1e-12);
    }

    #[test]
    fn test_monotone_is_smooth_at_a_point() {
        let monotone = curve(CurveShape::Monotone, &[(0.0, 0.0), (0.4, 0.7), (1.0, 1.0)]);
        let h = 1e-6;
        let before = (monotone.value_at(0.4) - monotone.value_at(0.4 - h)) / h;
        let after = (monotone.value_at(0.4 + h) - monotone.value_at(0.4)) / h;
        assert!((before - after).abs() < 1e-4, "{before} and {after}");
    }

    #[test]
    fn test_catmull_rom_and_natural_run_through_every_point() {
        let points = [(0.0, 0.1), (0.3, 0.2), (0.45, 0.8), (0.7, 0.6), (1.0, 1.0)];
        for shape in [CurveShape::CatmullRom, CurveShape::Natural] {
            let spline = curve(shape, &points);
            for (x, y) in points {
                assert!((spline.value_at(x) - y).abs() < 1e-12, "{shape:?} at {x}");
            }
        }
    }

    #[test]
    fn test_two_points_make_a_straight_line_in_every_hermite_shape() {
        for shape in [CurveShape::Monotone, CurveShape::CatmullRom, CurveShape::Natural] {
            let line = curve(shape, &[(0.2, 0.1), (0.8, 0.7)]);
            for x in [0.3, 0.5, 0.75] {
                assert!((line.value_at(x) - (x - 0.1)).abs() < 1e-12, "{shape:?} at {x}");
            }
        }
    }

    #[test]
    fn test_catmull_rom_takes_the_slope_of_the_two_neighbors() {
        let points: Vec<_> = [(0.0, 0.0), (0.2, 0.6), (0.5, 0.3), (1.0, 1.0)]
            .iter()
            .map(|&(x, y)| CurvePoint::new(x, y))
            .collect();
        let slopes = catmull_rom_slopes(&points);
        let expected = [3.0, 0.6, 0.5, 1.4];
        for (slope, expected) in slopes.iter().zip(expected) {
            assert!((slope - expected).abs() < 1e-12, "{slope} and {expected}");
        }
    }

    #[test]
    fn test_catmull_rom_and_natural_can_overshoot_but_the_output_stays_in_range() {
        // A steep step between two close points, which the monotone shape
        // takes without overshooting.
        let points = [(0.0, 0.2), (0.45, 0.3), (0.55, 0.7), (1.0, 0.8)];
        for shape in [CurveShape::CatmullRom, CurveShape::Natural] {
            let spline = curve(shape, &points);
            let values = sampled(&spline, 1000);
            assert!(values.windows(2).any(|pair| pair[1] < pair[0]), "{shape:?} never turns");
            assert!(values.iter().all(|value| (0.0..=1.0).contains(value)), "{shape:?}");
        }
    }

    #[test]
    fn test_natural_has_no_second_derivative_at_the_ends_and_is_smooth_at_a_point() {
        let points = [(0.1, 0.1), (0.3, 0.6), (0.6, 0.4), (0.9, 0.8)];
        let natural = curve(CurveShape::Natural, &points);
        let second = |x: f64, h: f64| {
            (natural.value_at(x + h) - 2.0 * natural.value_at(x) + natural.value_at(x - h)) / (h * h)
        };
        // Next to the ends, where a monotone or Catmull-Rom curve would
        // still bend.
        let h = 1e-5;
        assert!(second(0.1 + h, h).abs() < 1e-2, "{}", second(0.1 + h, h));
        assert!(second(0.9 - h, h).abs() < 1e-2, "{}", second(0.9 - h, h));
        // Within a segment just before and just after a point, the second
        // derivative is the same.
        let h = 1e-4;
        let (before, after) = (second(0.3 - 2.0 * h, h), second(0.3 + 2.0 * h, h));
        assert!((before - after).abs() < 1e-1, "{before} and {after}");
        // The slope is the same on both sides of a point.
        let slope_before = (natural.value_at(0.6) - natural.value_at(0.6 - 1e-7)) / 1e-7;
        let slope_after = (natural.value_at(0.6 + 1e-7) - natural.value_at(0.6)) / 1e-7;
        assert!((slope_before - slope_after).abs() < 1e-4, "{slope_before} and {slope_after}");
    }

    #[test]
    fn test_natural_slopes_stay_finite_at_the_closest_points() {
        let points: Vec<_> = [(0.0, 0.0), (Curve::MIN_POINT_DISTANCE, 1.0), (0.5, 0.0), (1.0, 1.0)]
            .iter()
            .map(|&(x, y)| CurvePoint::new(x, y))
            .collect();
        for slope in natural_slopes(&points) {
            assert!(slope.is_finite(), "{slope}");
        }
    }

    #[test]
    fn test_values_the_web_ui_checks() {
        // The same values as examples/midi-transform/webview/test/curve-hermite-bend.test.ts,
        // which checks that the editor draws the curve the processor plays.
        let points = [(0.0, 0.1), (0.3, 0.2), (0.45, 0.8), (0.7, 0.6), (1.0, 1.0)];
        let monotone = curve(CurveShape::Monotone, &points);
        let floor = curve(CurveShape::Monotone, &[(0.2, 0.0), (0.5, 0.9), (1.0, 1.0)]);
        let catmull_rom = curve(CurveShape::CatmullRom, &points);
        let natural = curve(CurveShape::Natural, &points);
        // Where the natural spline overshoots, the output holds at 1.0.
        let steep = curve(CurveShape::Natural, &[(0.0, 0.0), (0.4, 0.95), (0.6, 0.98), (1.0, 0.0)]);
        let expected = [
            (&monotone, 0.1, 0.11083158630328444),
            (&monotone, 0.35, 0.37064989517819696),
            (&monotone, 0.5, 0.7792000000000001),
            (&monotone, 0.65, 0.6208),
            (&monotone, 0.9, 0.7853198653198653),
            (&floor, 0.1, 0.0),
            (&floor, 0.3, 0.4043445692883894),
            (&floor, 0.45, 0.8474133895131085),
            (&floor, 0.75, 0.9752808988764046),
            (&catmull_rom, 0.1, 0.10617283950617284),
            (&catmull_rom, 0.35, 0.37901234567901226),
            (&catmull_rom, 0.5, 0.8082909090909093),
            (&catmull_rom, 0.65, 0.6171636363636362),
            (&catmull_rom, 0.9, 0.8451178451178452),
            // Below 0.0, held at 0.0.
            (&natural, 0.1, 0.0),
            (&natural, 0.35, 0.4093776371308016),
            (&natural, 0.5, 0.8621097046413503),
            (&natural, 0.65, 0.6700210970464133),
            (&natural, 0.9, 0.7651945616502578),
            (&steep, 0.2, 0.5671428571428572),
            (&steep, 0.5, 1.0),
            (&steep, 0.8, 0.604642857142857),
        ];
        for (curve, x, y) in expected {
            assert!((curve.value_at(x) - y).abs() < 1e-12, "{:?} at {x}: {}", curve.shape(), curve.value_at(x));
        }
    }
}
