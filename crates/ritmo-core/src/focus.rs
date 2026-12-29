use chrono::Duration;

use crate::{DomainError, Estimate, FocusId, Revision, TaskId, Timestamp};

/// Longest silence that still counts as work. The app looks at the clock every
/// minute, so a longer one means that it was closed or the computer slept.
const MAX_SILENCE_SECONDS: i64 = 180;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusState {
    Running,
    Paused {
        /// Not by the user: nobody knows what happened since `last_seen`.
        interrupted: bool,
    },
    Ended {
        at: Timestamp,
    },
}

/// Time the user sets aside for one thing. It never completes a task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusSession {
    pub id: FocusId,
    pub task: Option<TaskId>,
    /// Optional. Reaching it is only said.
    pub planned: Option<Estimate>,
    pub state: FocusState,
    /// Only time in which the session was known to be running.
    pub active_seconds: u32,
    pub started_at: Timestamp,
    /// Last moment included in `active_seconds`.
    pub last_seen: Timestamp,
    pub revision: Revision,
}

impl FocusSession {
    pub fn start(
        id: FocusId,
        task: Option<TaskId>,
        planned: Option<Estimate>,
        now: Timestamp,
    ) -> Self {
        Self {
            id,
            task,
            planned,
            state: FocusState::Running,
            active_seconds: 0,
            started_at: now,
            last_seen: now,
            revision: 1,
        }
    }

    pub fn is_running(&self) -> bool {
        self.state == FocusState::Running
    }

    /// Adds the time since the last look, or pauses if there was a silence too
    /// long to know what happened. Does nothing unless it is running.
    #[must_use]
    pub fn beat(&self, now: Timestamp) -> Self {
        let mut next = self.clone();
        if !self.is_running() {
            return next;
        }
        next.revision += 1;
        let seconds = (now - self.last_seen).num_seconds();
        match u32::try_from(seconds) {
            Ok(added) if seconds <= MAX_SILENCE_SECONDS => {
                next.active_seconds = self.active_seconds.saturating_add(added);
                next.last_seen += Duration::seconds(seconds);
            }
            // Also if the clock went back.
            _ => next.state = FocusState::Paused { interrupted: true },
        }
        next
    }

    /// The app was not there: whatever passed since `last_seen` is not counted.
    #[must_use]
    pub fn interrupt(&self) -> Self {
        let mut next = self.clone();
        if self.is_running() {
            next.state = FocusState::Paused { interrupted: true };
            next.revision += 1;
        }
        next
    }

    pub fn pause(&self, now: Timestamp) -> Result<Self, DomainError> {
        if !self.is_running() {
            return Err(DomainError::InvalidTransition);
        }
        let mut next = self.beat(now);
        if next.is_running() {
            next.state = FocusState::Paused { interrupted: false };
        }
        Ok(next)
    }

    pub fn resume(&self, now: Timestamp) -> Result<Self, DomainError> {
        if !matches!(self.state, FocusState::Paused { .. }) {
            return Err(DomainError::InvalidTransition);
        }
        Ok(Self {
            state: FocusState::Running,
            last_seen: now,
            revision: self.revision + 1,
            ..self.clone()
        })
    }

    pub fn finish(&self, now: Timestamp) -> Result<Self, DomainError> {
        if matches!(self.state, FocusState::Ended { .. }) {
            return Err(DomainError::InvalidTransition);
        }
        let mut next = self.beat(now);
        next.state = FocusState::Ended { at: now };
        next.revision = self.revision + 1;
        Ok(next)
    }

    /// When the planned time will be reached if nothing stops it. `None` if
    /// there is none, it is not running or it was already reached.
    pub fn planned_end(&self) -> Option<Timestamp> {
        let left = self.planned_seconds()?.checked_sub(self.active_seconds)?;
        (self.is_running() && left > 0).then(|| self.last_seen + Duration::seconds(left.into()))
    }

    pub fn reached_plan(&self) -> bool {
        self.planned_seconds()
            .is_some_and(|planned| self.active_seconds >= planned)
    }

    fn planned_seconds(&self) -> Option<u32> {
        self.planned.map(|time| u32::from(time.minutes()) * 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(seconds: i64) -> Timestamp {
        let start: Timestamp = "2026-12-28T09:00:00Z".parse().unwrap();
        start + Duration::seconds(seconds)
    }

    fn session(planned: Option<u32>) -> FocusSession {
        let planned = planned.map(|minutes| Estimate::from_minutes(minutes).unwrap());
        FocusSession::start(FocusId::random(), None, planned, at(0))
    }

    #[test]
    fn only_running_time_is_counted() {
        let paused = session(None).beat(at(60)).pause(at(90)).unwrap();
        assert_eq!(paused.active_seconds, 90);
        assert_eq!(paused.beat(at(5000)), paused);
        let ended = paused.resume(at(5000)).unwrap().finish(at(5030)).unwrap();
        assert_eq!(ended.active_seconds, 120);
        assert_eq!(ended.state, FocusState::Ended { at: at(5030) });
        assert!(ended.finish(at(5031)).is_err());
        assert!(ended.resume(at(5031)).is_err());
    }

    #[test]
    fn a_long_silence_interrupts_without_inventing_time() {
        let running = session(None).beat(at(60));
        for now in [at(4000), at(-4000)] {
            let interrupted = running.beat(now);
            assert_eq!(interrupted.active_seconds, 60);
            let state = FocusState::Paused { interrupted: true };
            assert_eq!(interrupted.state, state);
            assert_eq!(running.pause(now).unwrap().state, state);
            assert_eq!(running.finish(now).unwrap().active_seconds, 60);
        }
        assert_eq!(running.interrupt().active_seconds, 60);
        assert!(!running.interrupt().is_running());
    }

    #[test]
    fn the_planned_time_is_a_moment_that_does_not_drift() {
        let running = session(Some(2));
        assert_eq!(running.planned_end(), Some(at(120)));
        assert_eq!(running.beat(at(50)).planned_end(), Some(at(120)));
        assert_eq!(running.pause(at(50)).unwrap().planned_end(), None);
        let over = running.beat(at(130));
        assert!(over.reached_plan() && over.is_running());
        assert_eq!(over.planned_end(), None);
        assert_eq!(session(None).planned_end(), None);
    }
}
