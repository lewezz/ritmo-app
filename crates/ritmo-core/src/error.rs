use thiserror::Error;

/// A rule of the domain was not respected. The UI translates these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum DomainError {
    #[error("the text is empty")]
    EmptyText,
    #[error("the title is empty")]
    EmptyTitle,
    #[error("the title is longer than {max} characters")]
    TitleTooLong { max: usize },
    #[error("the estimate must be between 1 and {max} minutes")]
    EstimateOutOfRange { max: u16 },
    #[error("the available time must be between 0 and {max} minutes")]
    CapacityOutOfRange { max: u16 },
    #[error("the plan already has {max} priorities")]
    PlanFull { max: usize },
    #[error("the end is not after the start")]
    EndsBeforeStart,
    #[error("no day of the week is chosen")]
    NoWeekdays,
    #[error("another focus session is not finished")]
    SessionOpen,
    #[error("the operation is not valid in the current state")]
    InvalidTransition,
}
