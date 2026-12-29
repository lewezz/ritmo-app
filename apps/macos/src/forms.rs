//! Sheets of notes and projects, and the menu to choose a project.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSAccessibility, NSPopUpButton, NSTextField, NSTextView, NSView};
use objc2_foundation::{NSString, ns_string};
use ritmo_app::Command;
use ritmo_core::{
    CapturedText, Note, NoteDraft, NoteId, Project, ProjectDraft, ProjectId, ProjectState,
    Revision, Title,
};

use crate::editor::text_area;
use crate::sheet::{Frame, field, form_grid, text_of};
use crate::strings;
use crate::window::activate;

/// Menu with fixed choices. Two of them may have the same name.
pub struct Choice<T> {
    pub popup: Retained<NSPopUpButton>,
    values: Vec<T>,
}

impl<T: Copy + PartialEq> Choice<T> {
    pub fn new(name: &str, options: Vec<(String, T)>, chosen: T, mtm: MainThreadMarker) -> Self {
        let popup = NSPopUpButton::new(mtm);
        popup.setAccessibilityLabel(Some(&NSString::from_str(name)));
        if let Some(menu) = popup.menu() {
            for (title, _) in &options {
                // `addItemWithTitle` of the button would remove duplicates.
                // SAFETY: no action is set.
                unsafe {
                    menu.addItemWithTitle_action_keyEquivalent(
                        &NSString::from_str(title),
                        None,
                        ns_string!(""),
                    );
                }
            }
        }
        let values: Vec<T> = options.into_iter().map(|(_, value)| value).collect();
        if let Some(index) = values.iter().position(|value| *value == chosen) {
            popup.selectItemAtIndex(index as isize);
        }
        Self { popup, values }
    }

    pub fn get(&self) -> Option<T> {
        let index = usize::try_from(self.popup.indexOfSelectedItem()).ok()?;
        self.values.get(index).copied()
    }
}

/// Unfinished projects, and `current` whatever its state.
pub fn project_choice(
    projects: &[Project],
    current: Option<ProjectId>,
    mtm: MainThreadMarker,
) -> Choice<Option<ProjectId>> {
    let offered = |project: &&Project| {
        Some(project.id) == current
            || !project.archived && project.content.state != ProjectState::Completed
    };
    let mut options = vec![(strings::NO_PROJECT.to_owned(), None)];
    options.extend(projects.iter().filter(offered).map(|project| {
        let title = project.content.title.as_str().to_owned();
        (title, Some(project.id))
    }));
    Choice::new(strings::FIELD_PROJECT, options, current, mtm)
}

pub struct NoteEditor {
    pub frame: Frame,
    editing: Option<(NoteId, Revision)>,
    title: Retained<NSTextField>,
    pub body: Retained<NSTextView>,
    project: Choice<Option<ProjectId>>,
}

impl NoteEditor {
    /// `project` is the one proposed for a new note.
    pub fn new(
        note: Option<&Note>,
        project: Option<ProjectId>,
        projects: &[Project],
        target: &AnyObject,
        mtm: MainThreadMarker,
    ) -> Self {
        let title = field(strings::FIELD_EVENT, strings::FIELD_NOTE_TITLE_HINT, mtm);
        let (scroll, body) = text_area(strings::FIELD_NOTE, mtm);
        let project = note.map_or(project, |note| note.content.project);
        let project = project_choice(projects, project, mtm);
        if let Some(note) = note {
            let text = note.content.title.as_ref().map_or("", Title::as_str);
            title.setStringValue(&NSString::from_str(text));
            body.setString(&NSString::from_str(note.content.body.as_str()));
        }
        let grid = form_grid(
            &[
                (strings::FIELD_EVENT, &title as &NSView),
                (strings::FIELD_NOTE, &scroll),
                (strings::FIELD_PROJECT, &project.popup),
            ],
            mtm,
        );
        activate(&[scroll.heightAnchor().constraintEqualToConstant(220.0)]);
        let heading = match note {
            Some(_) => strings::EDITOR_NOTE_EDIT,
            None => strings::EDITOR_NOTE_CREATE,
        };
        let frame = Frame::new(heading, &[&grid], strings::SAVE, target, mtm);
        frame.window.setInitialFirstResponder(Some(&body));
        Self {
            frame,
            editing: note.map(|note| (note.id, note.revision)),
            title,
            body,
            project,
        }
    }

    pub fn command(&self) -> Result<Command, String> {
        let draft = parse_note(
            &text_of(&self.title),
            self.body.string().to_string(),
            self.project.get().flatten(),
        )?;
        Ok(match self.editing {
            Some((id, revision)) => Command::EditNote(id, revision, draft),
            None => Command::CreateNote(draft),
        })
    }
}

fn parse_note(title: &str, body: String, project: Option<ProjectId>) -> Result<NoteDraft, String> {
    let title = (!title.trim().is_empty()).then(|| Title::new(title));
    Ok(NoteDraft {
        title: title.transpose().map_err(|e| strings::domain_error(&e))?,
        body: CapturedText::new(body).map_err(|e| strings::domain_error(&e))?,
        project,
    })
}

pub struct ProjectEditor {
    pub frame: Frame,
    editing: Option<(ProjectId, Revision)>,
    pub title: Retained<NSTextField>,
    outcome: Retained<NSTextField>,
    state: Choice<ProjectState>,
}

impl ProjectEditor {
    pub fn new(project: Option<&Project>, target: &AnyObject, mtm: MainThreadMarker) -> Self {
        let title = field(strings::FIELD_PROJECT, strings::FIELD_PROJECT_HINT, mtm);
        let outcome = field(strings::FIELD_OUTCOME, strings::FIELD_OUTCOME_HINT, mtm);
        let states = vec![
            (strings::ACTIVE.to_owned(), ProjectState::Active),
            (strings::ON_HOLD_LONG.to_owned(), ProjectState::OnHold),
            (strings::COMPLETED.to_owned(), ProjectState::Completed),
        ];
        let state = project.map_or(ProjectState::Active, |p| p.content.state);
        let state = Choice::new(strings::FIELD_STATE, states, state, mtm);
        if let Some(project) = project {
            let content = &project.content;
            title.setStringValue(&NSString::from_str(content.title.as_str()));
            let text = content.outcome.as_deref().unwrap_or_default();
            outcome.setStringValue(&NSString::from_str(text));
        }
        let grid = form_grid(
            &[
                (strings::FIELD_PROJECT, &title as &NSView),
                (strings::FIELD_OUTCOME, &outcome),
                (strings::FIELD_STATE, &state.popup),
            ],
            mtm,
        );
        let heading = match project {
            Some(_) => strings::EDITOR_PROJECT_EDIT,
            None => strings::EDITOR_PROJECT_CREATE,
        };
        let frame = Frame::new(heading, &[&grid], strings::SAVE, target, mtm);
        frame.window.setInitialFirstResponder(Some(&title));
        Self {
            frame,
            editing: project.map(|project| (project.id, project.revision)),
            title,
            outcome,
            state,
        }
    }

    pub fn command(&self) -> Result<Command, String> {
        let outcome = text_of(&self.outcome).trim().to_owned();
        let draft = ProjectDraft {
            title: Title::new(&text_of(&self.title)).map_err(|e| strings::domain_error(&e))?,
            outcome: (!outcome.is_empty()).then_some(outcome),
            state: self.state.get().unwrap_or(ProjectState::Active),
        };
        Ok(match self.editing {
            Some((id, revision)) => Command::EditProject(id, revision, draft),
            None => Command::CreateProject(draft),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_only_needs_its_text() {
        let note = parse_note(" ", " as typed\n".into(), None).unwrap();
        assert_eq!((note.title, note.body.as_str()), (None, " as typed\n"));
        assert!(parse_note("Title", " \n".into(), None).is_err());
    }
}
