use iced_core::Pixels;

use crate::widget::dropdown::defaults::{EDGE_PADDING, MAX_WIDTH, MIN_WIDTH};

/// How a dropdown menu determines its width.
///
/// Use [`Width::min`] and [`Width::max`] to constrain [`Width::Auto`] or
/// [`Width::MatchTrigger`], for example `MenuWidth::Auto.max(240)`.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum Width {
    /// Fits the menu to its items, at least as wide as the trigger and the
    /// default minimum width, capped at the default maximum content width and
    /// the viewport width.
    #[default]
    Auto,
    /// Matches the trigger's laid-out width (floored at the default minimum
    /// menu width and clamped to the viewport width).
    MatchTrigger,
    /// Uses an explicit width in pixels (floored at the minimum menu width and
    /// clamped to the viewport width).
    Fixed(f32),
    /// Constrains [`Width::Auto`] or [`Width::MatchTrigger`] with explicit
    /// minimum and/or maximum bounds.
    Bounded {
        sizing: Sizing,
        min: Option<f32>,
        max: Option<f32>,
    },
}

/// The base sizing strategy of a [`Width::Bounded`] width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sizing {
    /// Equivalent to [`Width::Auto`].
    Auto,
    /// Equivalent to [`Width::MatchTrigger`].
    MatchTrigger,
}

impl Width {
    /// Returns a width with the given minimum bound in pixels, overriding the
    /// default minimum menu width.
    #[must_use]
    pub fn min(self, min: impl Into<Pixels>) -> Self {
        let min = min.into().0.max(0.0);
        match self {
            Self::Auto => Self::Bounded {
                sizing: Sizing::Auto,
                min: Some(min),
                max: None,
            },
            Self::MatchTrigger => Self::Bounded {
                sizing: Sizing::MatchTrigger,
                min: Some(min),
                max: None,
            },
            Self::Fixed(_) => self,
            Self::Bounded { sizing, max, .. } => Self::Bounded {
                sizing,
                min: Some(min),
                max,
            },
        }
    }

    /// Returns a width with the given maximum bound in pixels, overriding the
    /// default maximum content width.
    #[must_use]
    pub fn max(self, max: impl Into<Pixels>) -> Self {
        let max = max.into().0.max(0.0);
        match self {
            Self::Auto => Self::Bounded {
                sizing: Sizing::Auto,
                min: None,
                max: Some(max),
            },
            Self::MatchTrigger => Self::Bounded {
                sizing: Sizing::MatchTrigger,
                min: None,
                max: Some(max),
            },
            Self::Fixed(_) => self,
            Self::Bounded { sizing, min, .. } => Self::Bounded {
                sizing,
                min,
                max: Some(max),
            },
        }
    }

    pub(in crate::widget::dropdown) fn measures_content(self) -> bool {
        matches!(
            self,
            Self::Auto
                | Self::Bounded {
                    sizing: Sizing::Auto,
                    ..
                }
        )
    }

    pub(super) fn resolve(
        self,
        trigger_width: f32,
        content_width: f32,
        viewport_width: f32,
    ) -> f32 {
        let viewport_max = (viewport_width - EDGE_PADDING * 2.0).max(0.0);
        let desired = match self {
            Self::Auto => content_width
                .min(MAX_WIDTH)
                .max(trigger_width)
                .max(MIN_WIDTH),
            Self::MatchTrigger => trigger_width.max(MIN_WIDTH),
            Self::Fixed(width) => width.max(MIN_WIDTH),
            Self::Bounded {
                sizing: Sizing::Auto,
                min,
                max,
            } => {
                let min_bound = min.unwrap_or(MIN_WIDTH);
                match max {
                    Some(max_bound) => content_width
                        .max(trigger_width)
                        .max(min_bound)
                        .min(max_bound),
                    None => content_width
                        .min(MAX_WIDTH)
                        .max(trigger_width)
                        .max(min_bound),
                }
            }
            Self::Bounded {
                sizing: Sizing::MatchTrigger,
                min,
                max,
            } => {
                let min_bound = min.unwrap_or(MIN_WIDTH);
                let width = trigger_width.max(min_bound);
                match max {
                    Some(max_bound) => width.min(max_bound),
                    None => width,
                }
            }
        };
        desired.min(viewport_max)
    }
}

impl From<Pixels> for Width {
    fn from(width: Pixels) -> Self {
        Self::Fixed(width.0)
    }
}

impl From<f32> for Width {
    fn from(width: f32) -> Self {
        Self::Fixed(width)
    }
}

impl From<u32> for Width {
    fn from(width: u32) -> Self {
        Self::Fixed(width as f32)
    }
}
