//! Axis descriptors.
//!
//! ADR 0011 §1: the kernel **never** interprets the physical meaning of an
//! axis. Whether `x` is a screen pixel or "metres travelled forward" is the
//! projector’s business (ADR 0002 layer ③), not the world model’s.
//!
//! Protocol v1.1 §3.1: the axis carries a name, an optional unit, and an
//! optional range. The range (`min`/`max`) is what a projector needs to lay
//! out an axis without guessing.

/// The unit of an axis.
///
/// The unit is *descriptive*, not convertible: the kernel never performs unit
/// arithmetic, because the physical meaning of an axis is not the kernel’s
/// concern.
///
/// This is a **controlled vocabulary** rather than a free-text string
/// (protocol v1.1 §3.1 permits either, provided both sides agree; the
/// controlled vocabulary is the stricter choice).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AxisUnit {
    /// A dimensionless count or index.
    Count,
    /// A plain number whose unit is not further specified.
    Scalar,
    /// Bytes.
    Byte,
    /// Seconds.
    Second,
    /// Milliseconds.
    Millisecond,
    /// Nanoseconds.
    Nanosecond,
    /// Percent, 0..=100.
    Percent,
    /// Absolute temperature in degrees Celsius.
    Celsius,
    /// Metres.
    Metre,
    /// Kilograms.
    Kilogram,
    /// Newtons.
    Newton,
    /// Pixels (screen-space axis).
    Pixel,
    /// Degrees of arc.
    Degree,
    /// The unit is deliberately left unspecified.
    Unspecified,
}

impl AxisUnit {
    /// The wire form of the unit, or `None` when the unit is unspecified.
    ///
    /// Protocol v1.1 models the unit as an optional string; this is the
    /// canonical string form of the controlled vocabulary.
    pub fn as_str(&self) -> Option<&'static str> {
        Some(match self {
            AxisUnit::Count => "count",
            AxisUnit::Scalar => "scalar",
            AxisUnit::Byte => "byte",
            AxisUnit::Second => "second",
            AxisUnit::Millisecond => "millisecond",
            AxisUnit::Nanosecond => "nanosecond",
            AxisUnit::Percent => "percent",
            AxisUnit::Celsius => "celsius",
            AxisUnit::Metre => "metre",
            AxisUnit::Kilogram => "kilogram",
            AxisUnit::Newton => "newton",
            AxisUnit::Pixel => "pixel",
            AxisUnit::Degree => "degree",
            AxisUnit::Unspecified => return None,
        })
    }

    /// Parses a unit from its wire form.
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "count" => AxisUnit::Count,
            "scalar" => AxisUnit::Scalar,
            "byte" => AxisUnit::Byte,
            "second" => AxisUnit::Second,
            "millisecond" => AxisUnit::Millisecond,
            "nanosecond" => AxisUnit::Nanosecond,
            "percent" => AxisUnit::Percent,
            "celsius" => AxisUnit::Celsius,
            "metre" => AxisUnit::Metre,
            "kilogram" => AxisUnit::Kilogram,
            "newton" => AxisUnit::Newton,
            "pixel" => AxisUnit::Pixel,
            "degree" => AxisUnit::Degree,
            _ => return None,
        })
    }
}

/// One dimension of a [`Sample`](crate::Sample).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq)]
pub struct Axis {
    /// Stable identifier for the axis, e.g. `"x"`, `"tier"`, `"depth"`.
    ///
    /// The name is a *label* only. Two axes with the same name in different
    /// subjects need not be comparable.
    pub name: String,
    /// The unit this axis is measured in.
    pub unit: AxisUnit,
    /// The lower bound of the axis' range, when known.
    pub min: Option<f64>,
    /// The upper bound of the axis' range, when known.
    pub max: Option<f64>,
}

impl Axis {
    /// Creates an axis with an explicit unit and no known range.
    pub fn new(name: impl Into<String>, unit: AxisUnit) -> Self {
        Self {
            name: name.into(),
            unit,
            min: None,
            max: None,
        }
    }

    /// Creates an axis with [`AxisUnit::Unspecified`] and no known range.
    pub fn named(name: impl Into<String>) -> Self {
        Self::new(name, AxisUnit::Unspecified)
    }

    /// Creates an axis with a known range.
    pub fn with_range(mut self, min: Option<f64>, max: Option<f64>) -> Self {
        self.min = min;
        self.max = max;
        self
    }

    /// The wire form of the unit.
    pub fn unit_str(&self) -> Option<&'static str> {
        self.unit.as_str()
    }
}

/// The dimension descriptors of a [`Sample`](crate::Sample).
///
/// `dims` holds 0..=3 spatial dimensions; `metric` is an optional fourth
/// dimension that carries a *measurement* rather than a position (ADR 0011 §1).
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq)]
pub struct Axes {
    /// Spatial dimensions, 0..=3.
    pub dims: Vec<Axis>,
    /// The optional metric dimension.
    pub metric: Option<Axis>,
}

impl Default for Axes {
    fn default() -> Self {
        Self {
            dims: Vec::new(),
            metric: None,
        }
    }
}

impl Axes {
    /// Creates axes with the given spatial dimensions and no metric.
    ///
    /// # Panics
    ///
    /// Panics if `dims.len() > 3` — the dimensionality bound of ADR 0011 is a
    /// type-level invariant of the projection contract, so violating it is a
    /// programming error rather than a runtime condition.
    pub fn new(dims: Vec<Axis>) -> Self {
        assert!(
            dims.len() <= 3,
            "ADR 0011: Axes.dims holds 0..=3 dimensions, got {}",
            dims.len()
        );
        Self { dims, metric: None }
    }

    /// Creates axes with spatial dimensions and a metric dimension.
    ///
    /// # Panics
    ///
    /// Panics if `dims.len() > 3`.
    pub fn with_metric(dims: Vec<Axis>, metric: Axis) -> Self {
        assert!(
            dims.len() <= 3,
            "ADR 0011: Axes.dims holds 0..=3 dimensions, got {}",
            dims.len()
        );
        Self {
            dims,
            metric: Some(metric),
        }
    }

    /// Number of spatial dimensions.
    pub fn spatial_dims(&self) -> usize {
        self.dims.len()
    }

    /// Total number of dimensions including the optional metric.
    pub fn total_dims(&self) -> usize {
        self.dims.len() + usize::from(self.metric.is_some())
    }

    /// Names of the spatial dimensions, in order.
    pub fn dim_names(&self) -> Vec<&str> {
        self.dims.iter().map(|a| a.name.as_str()).collect()
    }
}

/// Whether an axis is spatial or metric, for projection purposes.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisKind {
    /// A spatial dimension, i.e. one of `Axes::dims`.
    Spatial,
    /// The metric dimension.
    Metric,
}

/// Returns the kind of the axis at `index` within [`Axes`].
///
/// # Panics
///
/// Panics if `index` is out of range for the given axes.
pub fn axis_kind(axes: &Axes, index: usize) -> AxisKind {
    if index < axes.dims.len() {
        AxisKind::Spatial
    } else if index == axes.dims.len() && axes.metric.is_some() {
        AxisKind::Metric
    } else {
        panic!(
            "axis index {index} out of range for {} spatial dims + metric",
            axes.dims.len()
        )
    }
}

/// The modality a sample is primarily associated with.
///
/// Re-exported for convenience so downstream crates can build a
/// [`Modality`] alongside an [`Axis`] without importing two modules.
pub use crate::modality::Modality as AxisModality;
