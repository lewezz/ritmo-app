use chrono::NaiveDate;

use crate::{ProjectId, Record, Task, TaskState, Title, is_available};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectState {
    Active,
    /// Its tasks are not suggested. Their deadlines are still warned about.
    OnHold,
    Completed,
}

/// The fields of a project the user can write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectDraft {
    pub title: Title,
    /// What will be true when it is finished.
    pub outcome: Option<String>,
    pub state: ProjectState,
}

pub type Project = Record<ProjectId, ProjectDraft>;

impl Project {
    pub fn is_active(&self) -> bool {
        !self.archived && self.content.state == ProjectState::Active
    }

    /// The task to go on with: the first available one by deadline and age.
    /// `None` means the project has no next step, which only the user can write.
    pub fn next_task<'a>(&self, tasks: &'a [Task], today: NaiveDate) -> Option<&'a Task> {
        tasks
            .iter()
            .filter(|task| task.content.project == Some(self.id) && is_available(task, today))
            .min_by_key(|task| {
                let due = task.content.due.map(|due| due.expires());
                (due.is_none(), due, task.created_at, task.id)
            })
    }

    pub fn open_tasks(&self, tasks: &[Task]) -> usize {
        let own = |task: &&Task| task.content.project == Some(self.id);
        tasks
            .iter()
            .filter(own)
            .filter(|task| task.state == TaskState::Open)
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LocalDay, TaskDraft, TaskId, Timestamp};
    use chrono::{Duration, TimeZone, Utc};

    #[test]
    fn the_next_task_is_available_and_the_most_pressing() {
        let now: Timestamp = Utc.with_ymd_and_hms(2026, 12, 28, 9, 0, 0).unwrap();
        let today = now.date_naive();
        let draft = ProjectDraft {
            title: Title::new("Move house").unwrap(),
            outcome: None,
            state: ProjectState::Active,
        };
        let project = Project::create(ProjectId::random(), draft, now);
        let day = |days| LocalDay {
            date: today + Duration::days(days),
            timezone: chrono_tz::Europe::Madrid,
        };
        let task = |change: &dyn Fn(&mut TaskDraft)| {
            let mut draft = TaskDraft::titled(Title::new("a").unwrap());
            draft.project = Some(project.id);
            change(&mut draft);
            Task::create(TaskId::random(), draft, now)
        };
        let tasks = [
            task(&|t| t.waiting_for = Some("the keys".into())),
            task(&|t| t.not_before = Some(day(1))),
            task(&|t| t.project = None),
            task(&|_| {}),
            task(&|t| t.due = Some(day(9).into())),
        ];
        let next = |tasks| project.next_task(tasks, today).map(|t: &Task| t.id);
        assert_eq!(next(&tasks), Some(tasks[4].id));
        assert_eq!(next(&tasks[..4]), Some(tasks[3].id));
        assert_eq!(next(&tasks[..3]), None);
        assert_eq!(project.open_tasks(&tasks), 4);
    }
}
