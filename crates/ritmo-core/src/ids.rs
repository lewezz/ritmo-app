use std::fmt;

use uuid::Uuid;

macro_rules! id_type {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(Uuid);

        impl $name {
            pub fn random() -> Self {
                Self(Uuid::new_v4())
            }

            pub fn from_uuid(uuid: Uuid) -> Self {
                Self(uuid)
            }
        }

        impl From<Uuid> for $name {
            fn from(uuid: Uuid) -> Self {
                Self(uuid)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

id_type!(
    /// Stable identifier of an inbox entry.
    InboxItemId
);
id_type!(
    /// Stable identifier of a task.
    TaskId
);
id_type!(
    /// Stable identifier of a calendar event.
    EventId
);
id_type!(
    /// Stable identifier of a note.
    NoteId
);
id_type!(
    /// Stable identifier of a project.
    ProjectId
);
id_type!(
    /// Stable identifier of a routine.
    RoutineId
);
id_type!(
    /// Stable identifier of a focus session.
    FocusId
);
