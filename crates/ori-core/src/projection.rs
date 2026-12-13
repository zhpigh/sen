//! Projection: the pure `project(sample, target_dims)` function.
//!
//! ADR 0011 §3: projection is a **pure function**. The same input must
//! always give the same output — that is the precondition for replay
//! reproducibility and for audit.
//!
//! ADR 0011 §3.1: a dimension-reducing projection **must** declare the
//! dimensions it dropped, and that declaration enters the evidence chain.
//! ADR 0011 §4: a projected (推演) result must never be silently promoted
//! to a fact.

use ori_ir::{Axes, Axis, ProjectionLoss, ProjectionNotice, Sample};

/// Why a projection failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectionError {
    /// The target dimensionality is outside the supported 1..=4 range.
    UnsupportedTargetDims {
        /// The requested target.
        requested: u8,
    },
    /// The sample has fewer dimensions than the projection needs to keep.
    NotEnoughDimensions {
        /// The dimensionality of the sample.
        have: u8,
        /// The dimensionality required by the target.
        need: u8,
    },
}

impl ProjectionError {
    /// The stable, machine-readable reason code.
    pub fn code(&self) -> &'static str {
        match self {
            ProjectionError::UnsupportedTargetDims { .. } => "projection_unsupported_target_dims",
            ProjectionError::NotEnoughDimensions { .. } => "projection_not_enough_dimensions",
        }
    }
}

/// Projects a sample onto a target dimensionality.
///
/// # Behaviour
///
/// - **Up-projection** (fewer dims than the target): the sample is returned
///   unchanged, with the evidence carrying no loss notice. A projection may
///   not invent dimensions — that is the projector’s job, not the kernel’s.
/// - **Down-projection** (more dims than the target): the excess spatial
///   dimensions are dropped and the **dropped dimension names** are declared
///   in the returned sample’s evidence, together with the
///   [`ProjectionLoss::DimensionDropped`] marker. The metric dimension is
///   dropped last, because a metric is a measurement rather than a
///   position.
/// - **Equal**: the sample is returned unchanged.
///
/// The function is deterministic: same input, same output, always.
///
/// # Errors
///
/// Returns [`ProjectionError::UnsupportedTargetDims`] when `target_dims` is
/// outside `1..=4`.
pub fn project(sample: &Sample, target_dims: u8) -> Result<Vec<Sample>, ProjectionError> {
    if !(1..=4).contains(&target_dims) {
        return Err(ProjectionError::UnsupportedTargetDims {
            requested: target_dims,
        });
    }

    let current_total = sample.axes.total_dims();
    let current_total_u8 = u8::try_from(current_total).unwrap_or(u8::MAX);

    if current_total_u8 <= target_dims {
        // Up-projection or identity: the kernel does not invent dimensions.
        return Ok(vec![sample.clone()]);
    }

    let target_spatial = usize::from(target_dims);
    let keep_spatial = target_spatial.min(sample.axes.dims.len());
    let dropped: Vec<String> = sample.axes.dims[keep_spatial..]
        .iter()
        .map(|a| a.name.clone())
        .collect();

    let mut axes = Axes::new(sample.axes.dims[..keep_spatial].to_vec());
    // The metric survives only if there is room for it after the spatial
    // dimensions have been kept.
    if sample.axes.metric.is_some() && keep_spatial < target_spatial {
        axes.metric = sample.axes.metric.clone();
    } else if let Some(metric) = &sample.axes.metric {
        dropped.push(metric.name.clone());
    }

    let mut out = sample.clone();
    out.axes = axes;

    let notice = ProjectionNotice {
        dropped_dims: dropped,
        kind: ProjectionLoss::DimensionDropped,
    };
    let mut evidence = out.evidence.clone().with_projection(notice);
    // A dimension-reduced result is a projection, not a raw observation.
    evidence.projected = true;
    out.evidence = evidence;

    Ok(vec![out])
}

/// Projects a batch of samples.
///
/// The function is a pure map: the output order matches the input order, and
/// the output length matches the input length.
pub fn project_all(samples: &[Sample], target_dims: u8) -> Result<Vec<Sample>, ProjectionError> {
    let mut out = Vec::with_capacity(samples.len());
    for sample in samples {
        out.extend(project(sample, target_dims)?);
    }
    Ok(out)
}

/// Builds a two-dimensional axes descriptor from two axis names.
pub fn axes_2d(x: &str, y: &str) -> Axes {
    Axes::new(vec![Axis::named(x), Axis::named(y)])
}

/// Builds a one-dimensional axes descriptor.
pub fn axes_1d(x: &str) -> Axes {
    Axes::new(vec![Axis::named(x)])
}

/// Builds a three-dimensional axes descriptor.
pub fn axes_3d(x: &str, y: &str, z: &str) -> Axes {
    Axes::new(vec![Axis::named(x), Axis::named(y), Axis::named(z)])
}
