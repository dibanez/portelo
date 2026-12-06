//! Per-service zoom levels, in the same steps browsers use.

use serde::Deserialize;

pub const LEVELS: [f64; 13] = [
    0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ZoomStep {
    In,
    Out,
    Reset,
}

/// Next zoom level from `current`. A level between two steps (edited config)
/// moves to the nearest step in the requested direction.
pub fn step(current: f64, step: ZoomStep) -> f64 {
    let current = sanitize(current);
    match step {
        ZoomStep::Reset => 1.0,
        ZoomStep::In => LEVELS
            .iter()
            .copied()
            .find(|l| *l > current + 1e-6)
            .unwrap_or(LEVELS[LEVELS.len() - 1]),
        ZoomStep::Out => LEVELS
            .iter()
            .rev()
            .copied()
            .find(|l| *l < current - 1e-6)
            .unwrap_or(LEVELS[0]),
    }
}

/// Clamps a stored zoom level to the supported range; invalid values reset.
pub fn sanitize(level: f64) -> f64 {
    if level.is_finite() {
        level.clamp(LEVELS[0], LEVELS[LEVELS.len() - 1])
    } else {
        1.0
    }
}

/// Zoom to store for a service: `None` for the default level.
pub fn stored(level: f64) -> Option<f64> {
    let level = sanitize(level);
    ((level - 1.0).abs() > 1e-6).then_some(level)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_through_the_levels() {
        assert_eq!(step(1.0, ZoomStep::In), 1.1);
        assert_eq!(step(1.0, ZoomStep::Out), 0.9);
        assert_eq!(step(1.75, ZoomStep::Reset), 1.0);
        assert_eq!(step(0.67, ZoomStep::Out), 0.5);
    }

    #[test]
    fn stops_at_the_limits() {
        assert_eq!(step(3.0, ZoomStep::In), 3.0);
        assert_eq!(step(0.5, ZoomStep::Out), 0.5);
    }

    #[test]
    fn levels_between_steps_move_to_the_nearest_one() {
        assert_eq!(step(1.2, ZoomStep::In), 1.25);
        assert_eq!(step(1.2, ZoomStep::Out), 1.1);
    }

    #[test]
    fn sanitizes_stored_values() {
        assert_eq!(sanitize(10.0), 3.0);
        assert_eq!(sanitize(0.1), 0.5);
        assert_eq!(sanitize(f64::NAN), 1.0);
        assert_eq!(stored(1.0), None);
        assert_eq!(stored(1.25), Some(1.25));
        assert_eq!(stored(f64::INFINITY), None);
    }
}
