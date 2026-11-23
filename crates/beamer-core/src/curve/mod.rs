//! A curve through points that the user places: a velocity curve, the
//! response of a controller, a transfer function.
//!
//! A [`Curve`] maps a value from 0.0 to 1.0 to another one from 0.0 to 1.0.
//! It runs through its points from the first to the last by x. Before the
//! first point it holds the value of that point, after the last one too.
//! Between the points it runs as its [`CurveShape`] says. The shape belongs
//! to the whole curve:
//!
//! - [`Linear`](CurveShape::Linear) runs straight from point to point.
//! - [`Monotone`](CurveShape::Monotone), the default, is a monotone cubic
//!   (Fritsch-Carlson): smooth at every point, but between two points it
//!   stays between their values. Where the points rise, a harder hit never
//!   comes out softer than a softer one.
//! - [`CatmullRom`](CurveShape::CatmullRom) and
//!   [`Natural`](CurveShape::Natural) are smooth through every point too,
//!   with the slope of the two neighbors or with no bend at the two ends.
//!   Both can overshoot a point and turn back between two points.
//! - [`BSpline`](CurveShape::BSpline) runs through the first and the last
//!   point only and is drawn toward the others, staying inside their hull.
//!   Two points give a line, three a quadratic, more a cubic.
//! - [`Bezier`](CurveShape::Bezier) runs through every point with the two
//!   handles of each. An automatic handle follows the monotone slope, so
//!   with only automatic handles it is the monotone curve.
//! - [`Bend`](CurveShape::Bend) bows each segment exponentially, as the
//!   bend of its first point says. It stays between the values of its
//!   points as well.
//!
//! Whatever the shape, the value the curve gives stays from 0.0 to 1.0: a
//! shape that overshoots is clamped there.
//!
//! A point can hold more than its place: the bend of the segment after it
//! and its two Bezier handles. The shapes that do not read them keep them,
//! so switching from one shape to another and back loses nothing.
//!
//! A curve is checked when it is created, also from JSON: a saved state or
//! a web UI can hold anything. Reading it allocates nothing and takes no
//! lock, so the audio thread can read it through a
//! [`State`](crate::State).
//!
//! ```ignore
//! #[beamer::model]
//! struct VelocityModel {
//!     #[state(id = "velocity_curve")]
//!     velocity_curve: State<Curve>,
//! }
//!
//! // In prepare():
//! VelocityProcessor { velocity_curve: self.velocity_curve.reader(), model: self }
//!
//! // In process_midi(), once per block:
//! let curve = self.velocity_curve.latest();
//! // For each note-on:
//! let velocity = curve.value_at(note_on.velocity as f64);
//! ```
//!
//! # JSON
//!
//! A curve is saved and reaches a web UI as its shape and its points. The
//! shapes are named `linear`, `monotone`, `catmull_rom`, `natural`,
//! `b_spline`, `bezier` and `bend`. A point leaves out what it does not
//! set: a bend of 0.0, automatic handles and aligned handles. Read back, a
//! handle that is null is automatic, as one that is left out.
//!
//! ```json
//! {"shape":"bezier",
//!  "points":[
//!    {"x":0.0,"y":0.0},
//!    {"x":0.5,"y":0.7,"bend":0.4,"before":{"dx":-0.1,"dy":-0.05},"after":null,"aligned":false},
//!    {"x":1.0,"y":1.0}]}
//! ```

mod bend;
mod hermite;
mod parametric;

use std::fmt;

use serde::{Deserialize, Serialize};

/// A point of a [`Curve`], both coordinates from 0.0 to 1.0.
///
/// Besides its place it holds the bend of the segment after it and its
/// two Bezier handles. Only the shape that reads them uses them; the
/// others keep them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CurvePoint {
    /// The value that goes in.
    pub x: f64,
    /// The value that comes out.
    pub y: f64,
    /// The bend of the segment after the point, from `-Curve::MAX_BEND` to
    /// `Curve::MAX_BEND`. 0.0 runs straight, a positive bend starts fast.
    /// The last point has no segment after it and ignores it.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub bend: f64,
    /// The Bezier handle before the point, as an offset from it. None for
    /// an automatic handle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<CurveHandle>,
    /// The Bezier handle after the point, as an offset from it. None for
    /// an automatic handle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<CurveHandle>,
    /// Whether the two handles keep opposite directions when one of them
    /// moves. True when left out.
    #[serde(default = "aligned_by_default", skip_serializing_if = "is_true")]
    pub aligned: bool,
}

impl CurvePoint {
    /// A point at `x` and `y`, straight after it, with automatic aligned
    /// handles.
    pub const fn new(x: f64, y: f64) -> Self {
        Self {
            x,
            y,
            bend: 0.0,
            before: None,
            after: None,
            aligned: true,
        }
    }

    /// The point with `bend` for the segment after it.
    pub const fn with_bend(self, bend: f64) -> Self {
        Self { bend, ..self }
    }

    /// The point with the handles `before` and `after` it. None makes a
    /// handle automatic.
    pub const fn with_handles(self, before: Option<CurveHandle>, after: Option<CurveHandle>) -> Self {
        Self { before, after, ..self }
    }

    /// The point with its handles aligned or not.
    pub const fn with_aligned(self, aligned: bool) -> Self {
        Self { aligned, ..self }
    }
}

/// A Bezier handle of a [`CurvePoint`], as an offset from the point.
///
/// The handle before a point points left (`dx` at most 0.0), the one after
/// it points right (`dx` at least 0.0).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CurveHandle {
    /// The offset by x.
    pub dx: f64,
    /// The offset by y.
    pub dy: f64,
}

impl CurveHandle {
    /// A handle at the offset `dx` and `dy` from its point.
    pub const fn new(dx: f64, dy: f64) -> Self {
        Self { dx, dy }
    }
}

/// Whether `bend` leaves a segment straight, so that JSON can leave it out.
fn is_zero(bend: &f64) -> bool {
    *bend == 0.0
}

/// Whether `aligned` is true, so that JSON can leave it out.
fn is_true(aligned: &bool) -> bool {
    *aligned
}

/// The handles of a point that leaves `aligned` out are aligned.
fn aligned_by_default() -> bool {
    true
}

/// How a [`Curve`] runs between its points. The shape belongs to the whole
/// curve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CurveShape {
    /// Straight lines from point to point.
    #[serde(rename = "linear")]
    Linear,
    /// Smooth through every point without overshooting them: a monotone
    /// cubic.
    #[default]
    #[serde(rename = "monotone")]
    Monotone,
    /// Smooth through every point with the slope of its two neighbors: a
    /// Catmull-Rom spline. Can overshoot and turn between two points.
    #[serde(rename = "catmull_rom")]
    CatmullRom,
    /// Smooth through every point with no bend at the two ends: a natural
    /// cubic spline. Can overshoot and turn between two points.
    #[serde(rename = "natural")]
    Natural,
    /// Through the first and the last point, drawn toward the others as
    /// control points: a clamped uniform B-spline.
    #[serde(rename = "b_spline")]
    BSpline,
    /// Through every point with the Bezier handles of the points.
    #[serde(rename = "bezier")]
    Bezier,
    /// An exponential bow per segment, as the bend of its first point says.
    #[serde(rename = "bend")]
    Bend,
}

/// Why points do not make a [`Curve`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveError {
    /// A curve needs at least two points.
    TooFewPoints,
    /// A coordinate is not a number from 0.0 to 1.0. Holds the index of
    /// the point.
    OutOfRange(usize),
    /// A point does not lie to the right of the one before it. Holds the
    /// index of the point.
    NotIncreasing(usize),
    /// A point lies closer than [`Curve::MIN_POINT_DISTANCE`] to the one before
    /// it by x. Holds the index of the point.
    TooClose(usize),
    /// A bend is not a number from `-Curve::MAX_BEND` to
    /// [`Curve::MAX_BEND`]. Holds the index of the point.
    BendOutOfRange(usize),
    /// A handle is not finite or points the wrong way: the handle before a
    /// point to the right or the one after it to the left. Holds the index
    /// of the point.
    InvalidHandle(usize),
}

impl fmt::Display for CurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooFewPoints => write!(f, "a curve needs at least two points"),
            Self::OutOfRange(index) => {
                write!(f, "point {index} of the curve lies outside 0.0 to 1.0")
            }
            Self::NotIncreasing(index) => write!(
                f,
                "point {index} of the curve does not lie to the right of the point before it"
            ),
            Self::TooClose(index) => write!(
                f,
                "point {index} of the curve lies closer than {} to the point before it",
                Curve::MIN_POINT_DISTANCE
            ),
            Self::BendOutOfRange(index) => write!(
                f,
                "the bend of point {index} of the curve is not a number from -{max} to {max}",
                max = Curve::MAX_BEND
            ),
            Self::InvalidHandle(index) => write!(
                f,
                "a handle of point {index} of the curve is not finite or points the wrong way"
            ),
        }
    }
}

impl std::error::Error for CurveError {}

/// A curve through points, from 0.0 to 1.0 in and out.
///
/// See the [module documentation](self).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "CurveData", into = "CurveData")]
pub struct Curve {
    shape: CurveShape,
    points: Vec<CurvePoint>,
    /// What `value_at()` computes the curve with, made from the shape and
    /// the points when the curve is created.
    evaluator: Evaluator,
}

/// How `value_at()` computes a curve, with everything it needs computed
/// when the curve is created, so that it allocates nothing.
#[derive(Debug, Clone, PartialEq)]
enum Evaluator {
    /// Straight lines from point to point.
    Linear,
    /// A cubic Hermite spline with these slopes at the points.
    Hermite { slopes: Vec<f64> },
    /// An exponential bow per segment with these exponents, one for the
    /// segment after each point but the last.
    Bend { exponents: Vec<f64> },
    /// Parametric cubic spans, x(t) and y(t), which a value solves for t.
    /// They do not need to start at the points: a B-spline runs through
    /// its first and last point only.
    Parametric { spans: Vec<parametric::Span> },
}

impl Curve {
    /// The closest two points may lie by x. Closer points would make the
    /// slopes between them overflow.
    pub const MIN_POINT_DISTANCE: f64 = 1e-9;

    /// The largest bend of a segment, either way. A larger one would make
    /// the segment a corner.
    pub const MAX_BEND: f64 = 0.98;

    /// A curve of `shape` through `points`.
    ///
    /// The points need to be sorted by x with no two closer than
    /// [`Curve::MIN_POINT_DISTANCE`]. Both coordinates of each need to be from 0.0
    /// to 1.0, each bend from `-Curve::MAX_BEND` to [`Curve::MAX_BEND`]. A
    /// handle needs to be finite and to point away from its point: the one
    /// before it to the left or straight up or down, the one after it to the
    /// right or straight up or down.
    pub fn new(shape: CurveShape, points: Vec<CurvePoint>) -> Result<Self, CurveError> {
        if points.len() < 2 {
            return Err(CurveError::TooFewPoints);
        }
        for (index, point) in points.iter().enumerate() {
            let in_range = |value: f64| (0.0..=1.0).contains(&value);
            if !in_range(point.x) || !in_range(point.y) {
                return Err(CurveError::OutOfRange(index));
            }
            if index > 0 {
                let distance = point.x - points[index - 1].x;
                if distance <= 0.0 {
                    return Err(CurveError::NotIncreasing(index));
                }
                if distance < Self::MIN_POINT_DISTANCE {
                    return Err(CurveError::TooClose(index));
                }
            }
            if !(-Self::MAX_BEND..=Self::MAX_BEND).contains(&point.bend) {
                return Err(CurveError::BendOutOfRange(index));
            }
            let finite = |handle: CurveHandle| handle.dx.is_finite() && handle.dy.is_finite();
            let before_fits = point.before.is_none_or(|handle| finite(handle) && handle.dx <= 0.0);
            let after_fits = point.after.is_none_or(|handle| finite(handle) && handle.dx >= 0.0);
            if !before_fits || !after_fits {
                return Err(CurveError::InvalidHandle(index));
            }
        }
        let evaluator = match shape {
            CurveShape::Linear => Evaluator::Linear,
            CurveShape::Monotone => Evaluator::Hermite {
                slopes: hermite::monotone_slopes(&points),
            },
            CurveShape::CatmullRom => Evaluator::Hermite {
                slopes: hermite::catmull_rom_slopes(&points),
            },
            CurveShape::Natural => Evaluator::Hermite {
                slopes: hermite::natural_slopes(&points),
            },
            CurveShape::Bend => Evaluator::Bend {
                exponents: bend::exponents(&points),
            },
            CurveShape::BSpline => Evaluator::Parametric {
                spans: parametric::b_spline_spans(&points),
            },
            CurveShape::Bezier => Evaluator::Parametric {
                spans: parametric::bezier_spans(&points),
            },
        };
        Ok(Self {
            shape,
            points,
            evaluator,
        })
    }

    /// The straight line from (0, 0) to (1, 1), which gives every value
    /// back as it is.
    pub fn identity() -> Self {
        Self {
            shape: CurveShape::Monotone,
            points: vec![CurvePoint::new(0.0, 0.0), CurvePoint::new(1.0, 1.0)],
            evaluator: Evaluator::Hermite {
                slopes: vec![1.0, 1.0],
            },
        }
    }

    /// How the curve runs between its points.
    pub fn shape(&self) -> CurveShape {
        self.shape
    }

    /// The points, sorted by x.
    pub fn points(&self) -> &[CurvePoint] {
        &self.points
    }

    /// The value of the curve at `x`, from 0.0 to 1.0.
    ///
    /// Before the first point the curve holds its value, after the last
    /// point too. A NaN gives the value of the first point. Allocates
    /// nothing, so it can run on the audio thread.
    pub fn value_at(&self, x: f64) -> f64 {
        let first = self.points[0];
        let last = self.points[self.points.len() - 1];
        if x.is_nan() || x <= first.x {
            return first.y;
        }
        if x >= last.x {
            return last.y;
        }

        let y = match &self.evaluator {
            Evaluator::Linear => {
                let (left, t) = self.segment_at(x);
                let (a, b) = (self.points[left], self.points[left + 1]);
                a.y + t * (b.y - a.y)
            }
            Evaluator::Hermite { slopes } => {
                let (left, t) = self.segment_at(x);
                hermite::value_at(
                    self.points[left],
                    self.points[left + 1],
                    slopes[left],
                    slopes[left + 1],
                    t,
                )
            }
            Evaluator::Bend { exponents } => {
                let (left, t) = self.segment_at(x);
                bend::value_at(self.points[left], self.points[left + 1], exponents[left], t)
            }
            Evaluator::Parametric { spans } => parametric::value_at(spans, x),
        };
        // The output stays from 0.0 to 1.0, also for the shapes that can
        // overshoot their points.
        y.clamp(0.0, 1.0)
    }

    /// The segment that holds `x`, which lies between the first and the
    /// last point: the index of the last point at or before `x` and how far
    /// `x` lies into the segment, from 0.0 to 1.0.
    fn segment_at(&self, x: f64) -> (usize, f64) {
        let right = self.points.partition_point(|point| point.x <= x);
        let left = right - 1;
        let (a, b) = (self.points[left], self.points[right]);
        (left, (x - a.x) / (b.x - a.x))
    }
}

impl Default for Curve {
    fn default() -> Self {
        Self::identity()
    }
}

/// A curve as JSON has it, checked on its way to a [`Curve`].
#[derive(Serialize, Deserialize)]
struct CurveData {
    shape: CurveShape,
    points: Vec<CurvePoint>,
}

impl TryFrom<CurveData> for Curve {
    type Error = CurveError;

    fn try_from(data: CurveData) -> Result<Self, Self::Error> {
        Curve::new(data.shape, data.points)
    }
}

impl From<Curve> for CurveData {
    fn from(curve: Curve) -> Self {
        Self {
            shape: curve.shape,
            points: curve.points,
        }
    }
}

/// What the tests of the curve and of its evaluators share.
#[cfg(test)]
mod testing {
    use super::{Curve, CurvePoint, CurveShape};

    /// Every shape.
    pub(super) const ALL_SHAPES: [CurveShape; 7] = [
        CurveShape::Linear,
        CurveShape::Monotone,
        CurveShape::CatmullRom,
        CurveShape::Natural,
        CurveShape::BSpline,
        CurveShape::Bezier,
        CurveShape::Bend,
    ];

    /// A curve of `shape` through points at these coordinates.
    pub(super) fn curve(shape: CurveShape, points: &[(f64, f64)]) -> Curve {
        let points = points.iter().map(|&(x, y)| CurvePoint::new(x, y)).collect();
        Curve::new(shape, points).expect("valid points")
    }

    /// The values at `steps + 1` evenly spaced x from 0 to 1.
    pub(super) fn sampled(curve: &Curve, steps: usize) -> Vec<f64> {
        (0..=steps).map(|step| curve.value_at(step as f64 / steps as f64)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{curve, ALL_SHAPES};
    use super::*;

    #[test]
    fn test_identity_gives_values_back() {
        let identity = Curve::identity();
        for x in [0.0, 0.1, 0.25, 0.5, 0.9, 1.0] {
            assert!((identity.value_at(x) - x).abs() < 1e-12, "{x}");
        }
        assert_eq!(Curve::default(), identity);
        // The same as a monotone curve made from its two points.
        assert_eq!(identity, curve(CurveShape::Monotone, &[(0.0, 0.0), (1.0, 1.0)]));
    }

    #[test]
    fn test_linear_runs_straight_between_points() {
        let linear = curve(CurveShape::Linear, &[(0.0, 0.0), (0.5, 0.8), (1.0, 1.0)]);
        assert_eq!(linear.value_at(0.25), 0.4);
        assert_eq!(linear.value_at(0.5), 0.8);
        assert!((linear.value_at(0.75) - 0.9).abs() < 1e-12);
    }

    #[test]
    fn test_values_beyond_the_points_hold() {
        for shape in ALL_SHAPES {
            let inner = curve(shape, &[(0.2, 0.3), (0.6, 0.5), (0.8, 0.9)]);
            assert_eq!(inner.value_at(0.0), 0.3, "{shape:?}");
            assert_eq!(inner.value_at(0.1), 0.3, "{shape:?}");
            assert_eq!(inner.value_at(0.9), 0.9, "{shape:?}");
            assert_eq!(inner.value_at(1.0), 0.9, "{shape:?}");
            // Values outside 0 to 1 hold too.
            assert_eq!(inner.value_at(-1.0), 0.3, "{shape:?}");
            assert_eq!(inner.value_at(2.0), 0.9, "{shape:?}");
            assert_eq!(inner.value_at(f64::NAN), 0.3, "{shape:?}");
        }
    }

    #[test]
    fn test_points_that_make_no_curve_are_refused() {
        let new = |points: &[(f64, f64)]| {
            Curve::new(
                CurveShape::Monotone,
                points.iter().map(|&(x, y)| CurvePoint::new(x, y)).collect(),
            )
        };
        assert_eq!(new(&[]), Err(CurveError::TooFewPoints));
        assert_eq!(new(&[(0.5, 0.5)]), Err(CurveError::TooFewPoints));
        assert_eq!(new(&[(0.0, 0.0), (1.0, 1.5)]), Err(CurveError::OutOfRange(1)));
        assert_eq!(new(&[(-0.1, 0.0), (1.0, 1.0)]), Err(CurveError::OutOfRange(0)));
        assert_eq!(new(&[(0.0, f64::NAN), (1.0, 1.0)]), Err(CurveError::OutOfRange(0)));
        assert_eq!(new(&[(0.0, 0.0), (0.0, 1.0)]), Err(CurveError::NotIncreasing(1)));
        assert_eq!(
            new(&[(0.0, 0.0), (0.6, 0.5), (0.4, 0.6)]),
            Err(CurveError::NotIncreasing(2))
        );
        assert_eq!(new(&[(0.0, 0.0), (1e-310, 1.0)]), Err(CurveError::TooClose(1)));
    }

    #[test]
    fn test_the_closest_points_still_give_values() {
        for shape in ALL_SHAPES {
            let close = curve(shape, &[(0.0, 0.0), (Curve::MIN_POINT_DISTANCE, 1.0), (1.0, 0.5)]);
            for x in [Curve::MIN_POINT_DISTANCE / 2.0, 0.5, 1.0] {
                let y = close.value_at(x);
                assert!((0.0..=1.0).contains(&y), "{shape:?}: {y} at {x}");
            }
        }
    }

    #[test]
    fn test_bends_beyond_the_largest_are_refused() {
        let new = |bend: f64| {
            Curve::new(
                CurveShape::Bend,
                vec![CurvePoint::new(0.0, 0.0), CurvePoint::new(1.0, 1.0).with_bend(bend)],
            )
        };
        assert!(new(Curve::MAX_BEND).is_ok());
        assert!(new(-Curve::MAX_BEND).is_ok());
        assert_eq!(new(0.99), Err(CurveError::BendOutOfRange(1)));
        assert_eq!(new(-1.0), Err(CurveError::BendOutOfRange(1)));
        assert_eq!(new(f64::NAN), Err(CurveError::BendOutOfRange(1)));
        assert_eq!(new(f64::INFINITY), Err(CurveError::BendOutOfRange(1)));
    }

    #[test]
    fn test_handles_that_are_not_finite_or_point_the_wrong_way_are_refused() {
        let new = |before: Option<CurveHandle>, after: Option<CurveHandle>| {
            Curve::new(
                CurveShape::Bezier,
                vec![
                    CurvePoint::new(0.0, 0.0),
                    CurvePoint::new(0.5, 0.5).with_handles(before, after),
                    CurvePoint::new(1.0, 1.0),
                ],
            )
        };
        let left = CurveHandle::new(-0.1, 0.05);
        let right = CurveHandle::new(0.1, 0.05);
        // Straight up or down fits both ways.
        let vertical = CurveHandle::new(0.0, 0.3);
        assert!(new(Some(left), Some(right)).is_ok());
        assert!(new(Some(vertical), Some(vertical)).is_ok());
        assert!(new(None, None).is_ok());
        assert_eq!(new(Some(right), None), Err(CurveError::InvalidHandle(1)));
        assert_eq!(new(None, Some(left)), Err(CurveError::InvalidHandle(1)));
        let not_finite = CurveHandle::new(0.1, f64::NAN);
        assert_eq!(new(None, Some(not_finite)), Err(CurveError::InvalidHandle(1)));
        let endless = CurveHandle::new(f64::NEG_INFINITY, 0.0);
        assert_eq!(new(Some(endless), None), Err(CurveError::InvalidHandle(1)));
    }

    #[test]
    fn test_json_holds_the_shape_and_the_points() {
        let linear = curve(CurveShape::Linear, &[(0.0, 0.0), (0.5, 0.75), (1.0, 1.0)]);
        let json = serde_json::to_string(&linear).unwrap();
        assert_eq!(
            json,
            r#"{"shape":"linear","points":[{"x":0.0,"y":0.0},{"x":0.5,"y":0.75},{"x":1.0,"y":1.0}]}"#
        );
        assert_eq!(serde_json::from_str::<Curve>(&json).unwrap(), linear);

        // The slopes come back with the points.
        let monotone = curve(CurveShape::Monotone, &[(0.0, 0.2), (0.3, 0.6), (1.0, 0.9)]);
        let json = serde_json::to_string(&monotone).unwrap();
        assert_eq!(serde_json::from_str::<Curve>(&json).unwrap(), monotone);
    }

    #[test]
    fn test_each_shape_has_its_json_name() {
        let names = [
            (CurveShape::Linear, "linear"),
            (CurveShape::Monotone, "monotone"),
            (CurveShape::CatmullRom, "catmull_rom"),
            (CurveShape::Natural, "natural"),
            (CurveShape::BSpline, "b_spline"),
            (CurveShape::Bezier, "bezier"),
            (CurveShape::Bend, "bend"),
        ];
        assert_eq!(names.map(|(shape, _)| shape), ALL_SHAPES);
        for (shape, name) in names {
            let json = format!("\"{name}\"");
            assert_eq!(serde_json::to_string(&shape).unwrap(), json);
            assert_eq!(serde_json::from_str::<CurveShape>(&json).unwrap(), shape);
        }
    }

    #[test]
    fn test_json_holds_the_bend_and_the_handles_of_a_point() {
        let json = r#"{"shape":"bezier","points":[
            {"x":0,"y":0},
            {"x":0.5,"y":0.7,"bend":0.4,"before":{"dx":-0.1,"dy":-0.05},"after":null,"aligned":false},
            {"x":1,"y":1}]}"#;
        let bezier = serde_json::from_str::<Curve>(json).unwrap();
        let middle = CurvePoint::new(0.5, 0.7)
            .with_bend(0.4)
            .with_handles(Some(CurveHandle::new(-0.1, -0.05)), None)
            .with_aligned(false);
        assert_eq!(bezier.shape(), CurveShape::Bezier);
        assert_eq!(bezier.points(), [CurvePoint::new(0.0, 0.0), middle, CurvePoint::new(1.0, 1.0)]);

        // What a point does not set stays out of the JSON.
        assert_eq!(
            serde_json::to_string(&middle).unwrap(),
            r#"{"x":0.5,"y":0.7,"bend":0.4,"before":{"dx":-0.1,"dy":-0.05},"aligned":false}"#
        );
        assert_eq!(serde_json::to_string(&CurvePoint::new(0.5, 0.7)).unwrap(), r#"{"x":0.5,"y":0.7}"#);
        let json = serde_json::to_string(&bezier).unwrap();
        assert_eq!(serde_json::from_str::<Curve>(&json).unwrap(), bezier);
    }

    #[test]
    fn test_a_shape_keeps_what_it_does_not_read() {
        let points = vec![
            CurvePoint::new(0.0, 0.0).with_bend(0.5),
            CurvePoint::new(0.4, 0.6).with_handles(Some(CurveHandle::new(-0.1, 0.0)), None),
            CurvePoint::new(1.0, 1.0),
        ];
        for shape in ALL_SHAPES {
            let curve = Curve::new(shape, points.clone()).unwrap();
            assert_eq!(curve.points(), points, "{shape:?}");
        }
    }

    #[test]
    fn test_json_that_makes_no_curve_is_refused() {
        for json in [
            r#"{"shape":"monotone","points":[{"x":0.0,"y":0.0}]}"#,
            r#"{"shape":"monotone","points":[{"x":0.5,"y":0.0},{"x":0.2,"y":1.0}]}"#,
            r#"{"shape":"monotone","points":[{"x":0.0,"y":0.0},{"x":1.0,"y":2.0}]}"#,
            r#"{"shape":"bent","points":[{"x":0.0,"y":0.0},{"x":1.0,"y":1.0}]}"#,
            r#"{"shape":"bend","points":[{"x":0.0,"y":0.0,"bend":1.0},{"x":1.0,"y":1.0}]}"#,
            r#"{"shape":"bezier","points":[{"x":0.0,"y":0.0,"after":{"dx":-0.1,"dy":0.0}},{"x":1.0,"y":1.0}]}"#,
        ] {
            assert!(serde_json::from_str::<Curve>(json).is_err(), "{json}");
        }
    }

    #[test]
    fn test_a_state_refuses_a_curve_that_does_not_fit() {
        let state = crate::State::<Curve>::default();
        let refused = state.load(br#"{"shape":"linear","points":[{"x":1.0,"y":0.0},{"x":0.0,"y":1.0}]}"#);
        assert!(refused.unwrap_err().contains("point 1"));
        assert_eq!(*state.get(), Curve::identity());
    }
}
