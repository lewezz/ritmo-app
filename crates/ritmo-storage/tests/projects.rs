//! Notes and projects against a real SQLite file.

use ritmo_app::{AppError, RepositoryError, Ritmo, SystemClock, UndoKind};
use ritmo_core::{
    CapturedText, InboxState, NoteDraft, ProjectDraft, ProjectState, TaskDraft, Title,
};
use ritmo_storage::SqliteRepository;
use tempfile::TempDir;

type App = Ritmo<SqliteRepository, SystemClock>;

fn open(dir: &TempDir) -> App {
    let clock = SystemClock {
        timezone: || chrono_tz::Europe::Madrid,
    };
    let path = dir.path().join("ritmo.sqlite3");
    Ritmo::new(SqliteRepository::open(&path).unwrap(), clock)
}

fn project(title: &str) -> ProjectDraft {
    ProjectDraft {
        title: Title::new(title).unwrap(),
        outcome: Some("Keys in hand".into()),
        state: ProjectState::Active,
    }
}

fn note(body: &str) -> NoteDraft {
    NoteDraft {
        title: None,
        body: CapturedText::new(body).unwrap(),
        project: None,
    }
}

#[test]
fn notes_and_tasks_keep_their_project() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = open(&dir);
    let home = app.create_project(project("Move house")).unwrap();
    let linked = NoteDraft {
        title: Some(Title::new("Boxes").unwrap()),
        project: Some(home),
        ..note("  40 × 30 cm\n\nñandú ")
    };
    app.create_note(linked.clone()).unwrap();
    let task = TaskDraft {
        project: Some(home),
        ..TaskDraft::titled(Title::new("Call the movers").unwrap())
    };
    let task = app.create_task(task).unwrap();
    app.complete_task(task).unwrap();
    app.set_project_state(home, ProjectState::Completed)
        .unwrap();
    app.archive(home).unwrap();

    let mut app = open(&dir);
    let snapshot = app.snapshot().unwrap();
    assert_eq!(snapshot.notes[0].content, linked);
    assert_eq!(snapshot.tasks[0].content.project, Some(home));
    let stored = &snapshot.projects[0];
    assert!(stored.archived);
    assert_eq!(stored.content.state, ProjectState::Completed);
    assert_eq!(stored.content.outcome.as_deref(), Some("Keys in hand"));
    app.unarchive(home).unwrap();
    app.edit(home, 4, project("Move again")).unwrap();
    assert!(matches!(
        app.edit(home, 4, project("Stale")),
        Err(AppError::Repository(RepositoryError::Conflict))
    ));
}

#[test]
fn an_entry_becomes_a_note_with_its_text_and_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = open(&dir);
    let item = app.capture("  An idea\nwith ñ ").unwrap();
    let id = app.convert_to_note(item).unwrap();
    let snapshot = open(&dir).snapshot().unwrap();
    assert_eq!(snapshot.inbox[0].state, InboxState::ConvertedToNote(id));
    assert_eq!(
        snapshot.notes[0].content.body.as_str(),
        "  An idea\nwith ñ "
    );

    assert_eq!(app.undo().unwrap(), UndoKind::ConvertToNote);
    let snapshot = app.snapshot().unwrap();
    assert!(snapshot.notes.is_empty());
    assert_eq!(snapshot.inbox[0].state, InboxState::Pending);

    // A note edited later is not deleted by undoing.
    let id = app.convert_to_note(item).unwrap();
    open(&dir).edit(id, 1, note("longer")).unwrap();
    assert!(app.undo().is_err());
    assert_eq!(app.snapshot().unwrap().notes.len(), 1);
}

#[test]
fn a_project_on_hold_leaves_the_proposal_and_undo_brings_it_back() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = open(&dir);
    let id = app.create_project(project("Garden")).unwrap();
    let task = TaskDraft {
        project: Some(id),
        ..TaskDraft::titled(Title::new("Buy seeds").unwrap())
    };
    app.create_task(task).unwrap();
    let suggested = |app: &App| app.snapshot().unwrap().today.proposal.suggestions.len();
    assert_eq!(suggested(&app), 1);
    let paused = ProjectDraft {
        state: ProjectState::OnHold,
        ..project("Garden")
    };
    app.edit(id, 1, paused).unwrap();
    assert_eq!(suggested(&app), 0);
    app.undo().unwrap();
    assert_eq!(suggested(&app), 1);
}
