//! Use cases of Ritmo, the ports they need and the worker that runs them off the UI thread.
#![forbid(unsafe_code)]

mod clock;
mod error;
mod repository;
mod service;
mod worker;

pub use clock::{Clock, SystemClock};
pub use error::{AppError, RepositoryError};
pub use repository::{AnyRecord, PlanChange, Records, Repository};
pub use service::{Ritmo, Snapshot, Today, UndoKind};
pub use worker::{Command, Event, RecordId, Worker, WorkerStopped};
