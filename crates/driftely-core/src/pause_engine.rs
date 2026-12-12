use crate::models::{PausePolicy, ScreenAssignment};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Reason why a wallpaper is currently paused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PauseReason {
    Manual,
    Fullscreen,
    Maximized,
    Battery,
    ScreenLocked,
}

/// Effective playback state resolved for a specific screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectivePlayback {
    pub paused: bool,
    pub reason: Option<PauseReason>,
}

/// Live OS/desktop signals consumed by `PauseEvaluator`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SystemSignals {
    pub fullscreen_screens: HashSet<String>,
    pub maximized_screens: HashSet<String>,
    pub on_battery: bool,
    pub screen_locked: bool,
}

/// Pure evaluator resolving whether a screen's wallpaper should be paused.
pub struct PauseEvaluator;

impl PauseEvaluator {
    pub fn evaluate(
        policy: &PausePolicy,
        assignment: &ScreenAssignment,
        screen_names: &[&str],
        signals: &SystemSignals,
    ) -> EffectivePlayback {
        if assignment.manual_paused {
            return EffectivePlayback {
                paused: true,
                reason: Some(PauseReason::Manual),
            };
        }
        if policy.pause_on_screen_lock && signals.screen_locked {
            return EffectivePlayback {
                paused: true,
                reason: Some(PauseReason::ScreenLocked),
            };
        }
        if policy.pause_on_battery && signals.on_battery {
            return EffectivePlayback {
                paused: true,
                reason: Some(PauseReason::Battery),
            };
        }
        if policy.pause_on_fullscreen
            && matches_any_screen(screen_names, &signals.fullscreen_screens)
        {
            return EffectivePlayback {
                paused: true,
                reason: Some(PauseReason::Fullscreen),
            };
        }
        if policy.pause_on_maximized
            && matches_any_screen(screen_names, &signals.maximized_screens)
        {
            return EffectivePlayback {
                paused: true,
                reason: Some(PauseReason::Maximized),
            };
        }
        EffectivePlayback {
            paused: false,
            reason: None,
        }
    }
}

fn matches_any_screen(screen_names: &[&str], active: &HashSet<String>) -> bool {
    if active.is_empty() {
        return false;
    }
    if screen_names.is_empty() {
        return true;
    }
    screen_names.iter().any(|name| active.contains(*name)) || active.contains("default")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_priority_and_per_screen_matching() {
        let policy = PausePolicy {
            pause_on_fullscreen: true,
            pause_on_maximized: true,
            pause_on_battery: true,
            pause_on_screen_lock: true,
        };
        let mut assignment = ScreenAssignment::default();
        let mut signals = SystemSignals::default();

        assert_eq!(
            PauseEvaluator::evaluate(&policy, &assignment, &["DP-1"], &signals),
            EffectivePlayback {
                paused: false,
                reason: None
            }
        );

        signals.fullscreen_screens.insert("HDMI-A-1".into());
        assert!(!PauseEvaluator::evaluate(&policy, &assignment, &["DP-1"], &signals).paused);
        assert_eq!(
            PauseEvaluator::evaluate(&policy, &assignment, &["HDMI-A-1"], &signals).reason,
            Some(PauseReason::Fullscreen)
        );

        signals.on_battery = true;
        assert_eq!(
            PauseEvaluator::evaluate(&policy, &assignment, &["DP-1"], &signals).reason,
            Some(PauseReason::Battery)
        );

        signals.screen_locked = true;
        assert_eq!(
            PauseEvaluator::evaluate(&policy, &assignment, &["DP-1"], &signals).reason,
            Some(PauseReason::ScreenLocked)
        );

        assignment.manual_paused = true;
        assert_eq!(
            PauseEvaluator::evaluate(&policy, &assignment, &["DP-1"], &signals).reason,
            Some(PauseReason::Manual)
        );
    }
}
