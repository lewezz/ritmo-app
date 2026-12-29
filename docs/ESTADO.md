# Ritmo status

Updated: 2026-12-29

| Phase | Status |
|---|---|
| M0 — technical proof | Implemented. **Manual check** of VoiceOver and focus pending |
| M1 — vertical flow | Implemented; criteria verified by automatic tests |
| M2 — planner and Today | Implemented; criteria verified by automatic tests |
| M3 — agenda and 0.1 | In progress |

This is not 0.1 yet: the agenda is missing and nobody has tested the app by hand.

## Environment

macOS 27.2.1 (26B131), arm64, Command Line Tools with SDK 27.2, Xcode not used.
rustc/cargo 1.101.0 installed with rustup, minimal profile. Declared MSRV 1.89 (required
by `rusqlite` and `uuid`), not tested.

## Verified

`scripts/check.sh`, all green: format, 65 tests, clippy with `-D warnings`, release
bundle signed ad hoc and smoke test.

## Not verified (needs a person)

The session could not capture the screen nor control other apps. The smoke test runs
inside the process and does not replace this:

- [ ] VoiceOver: capture field, lists, Today card and forms.
- [ ] Keyboard-only use, tab order and visible focus.
- [ ] Look on screen. In the smoke pictures the sidebar selection is black; it seems an
      effect of drawing it off screen.
- [ ] Dead keys (´ + a), mouse, double click, and that headings cannot be selected.
- [ ] Small window, full screen and long texts.
- [ ] Alerts when the data cannot be opened (Try Again / Quit) and when the draft cannot
      be saved while quitting.
- [ ] macOS 14: the declared minimum, but it has only run on 27.2.
