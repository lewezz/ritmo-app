# Ritmo

Personal organizer for macOS: quick capture, inbox, tasks, agenda,
projects, notes, routines with local reminders,
focus sessions, an optional weekly review and a realistic daily plan.
Native Rust + AppKit, local SQLite data, no network and no accounts.

How to use it: [docs/MANUAL.md](docs/MANUAL.md). Status and tests: [docs/ESTADO.md](docs/ESTADO.md). Specification (in Spanish):
[docs/PLAN_DESARROLLO.md](docs/PLAN_DESARROLLO.md). Decisions: [docs/adr](docs/adr).

## Requirements

- macOS 14 or later on Apple Silicon (tested only on macOS 27.2).
- Xcode command line tools (`xcode-select --install`).
- Stable Rust 1.89 or later ([rustup.rs](https://rustup.rs)). If the terminal does not
  find `cargo`: `. "$HOME/.cargo/env"`.

## Usage

```sh
scripts/build-app.sh            # creates dist/Ritmo.app (ad hoc signature, local use)
open dist/Ritmo.app

# With test data, without touching the real one:
open -n dist/Ritmo.app --args --data-dir /tmp/ritmo-demo
cargo run -p ritmo-macos -- --data-dir /tmp/ritmo-demo
```

The real data is in `~/Library/Application Support/Ritmo/ritmo.sqlite3`. Ritmo does not
encrypt it.

### Backups

- Ritmo makes one a day by itself, in the `Backups` folder next to the database, and never
  deletes them. They are on the same disk.
- **File › Back Up…** writes one file with everything.
- **File › Restore Backup…** replaces all the data with one, after checking it. The data it
  replaces is kept in the `Backups` folder, next to the database.
- **File › Export as JSON…** is for other programs; Ritmo cannot import it.

These files are not encrypted. The same backup from the terminal, also while the app is open:

```sh
sqlite3 ~/Library/Application\ Support/Ritmo/ritmo.sqlite3 ".backup '$HOME/Desktop/ritmo-backup.sqlite3'"
```

### Reminders

macOS asks for permission the first time you save something with a reminder. They arrive with
the app closed. If you deny it, everything else works; change it in Ritmo › Reminder
Settings. There are no reminders with `--data-dir` nor with `cargo run`.

### Shortcuts

| Shortcut | Action | Shortcut | Action |
|---|---|---|---|
| ⌘N | Capture | ⌘1 … ⌘9 | Sections, in the order of the sidebar |
| Return / Esc | Save / leave the field | ⇧⌘N | New task |
| ⌘T / ⇧⌘T / ⌃⇧⌘T | Make task / appointment / note | ⌥⌘N / ⌃⌘N | New appointment / note |
| ⌘E / ⌘O | Edit / show project | ⌘B | Reserve time for a task |
| ⌥⌘← / ⌥⌘→ | Previous / next dates | ⌥⌘T | Agenda: go to today |
| ⌘D / ⌃⌘S / ⌘R | Done / skip routine or date / reopen | ⌃⌘P / ⌥⌘P | Postpone to tomorrow / until a date |
| ⌃⌘T / ⌃⌘D | Add to / remove from Today | ⌥⌘↑ | Move priority up |
| ⌘L / ⌥⌘L | Start / start with a timer | | |
| ⌘F | Search everything | | |
| ⌘J | Hard to start | ⌘K | Adjust my plan |
| ⌃⌘A / ⌃⌘R | Archive / Restore | ⌘Z | Undo |

## Development

```sh
scripts/check.sh   # everything below, in parallel
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
scripts/check-release.sh # builds twice and checks that the app is identical and clean
scripts/measure.sh # times with 1,000 records of each kind; needs a graphical session
scripts/smoke.sh   # drives the real window with a temporary profile; needs a graphical session
```

| Crate | Contents |
|---|---|
| `crates/ritmo-core` | Entities, rules and the pure planner |
| `crates/ritmo-app` | Use cases, ports, undo and the storage worker |
| `crates/ritmo-storage` | SQLite and migrations (`migrations/`, append only) |
| `apps/macos` | AppKit. `presenter.rs` decides what is shown and does not use AppKit; every visible text is in `strings.rs` |

On other systems the first three can be tested with
`cargo test -p ritmo-core -p ritmo-app -p ritmo-storage`.
