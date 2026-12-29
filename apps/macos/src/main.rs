//! Ritmo for macOS: native AppKit front end.

mod controller;
mod editor;
mod event_editor;
mod forms;
mod menu;
mod notifications;
mod presenter;
mod sheet;
#[cfg(feature = "smoke")]
mod smoke;
mod strings;
mod system;
mod window;

use std::path::PathBuf;
use std::process::ExitCode;

use objc2::MainThreadMarker;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

use controller::Controller;

#[derive(Debug, Default)]
struct Options {
    /// Alternative data folder, for tests and demos.
    data_dir: Option<PathBuf>,
    #[cfg(feature = "smoke")]
    smoke: Option<(String, PathBuf)>,
}

fn parse_options() -> Result<Options, String> {
    let mut options = Options::default();
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--data-dir") => {
                let dir = args.next().ok_or("--data-dir needs a folder")?;
                options.data_dir = Some(PathBuf::from(dir));
            }
            #[cfg(feature = "smoke")]
            Some("--smoke") => {
                let phase = args.next().and_then(|p| p.into_string().ok());
                let output = args.next().map(PathBuf::from);
                options.smoke = Some(phase.zip(output).ok_or("--smoke needs PHASE FOLDER")?);
            }
            // Never fall back to the real data because of a typo.
            _ => return Err(format!("unknown argument: {}", arg.to_string_lossy())),
        }
    }
    Ok(options)
}

fn main() -> ExitCode {
    let options = match parse_options() {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}\nusage: ritmo [--data-dir FOLDER]");
            return ExitCode::from(2);
        }
    };
    let Some(mtm) = MainThreadMarker::new() else {
        eprintln!("ritmo must start on the main thread");
        return ExitCode::FAILURE;
    };
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    let controller = Controller::install(mtm, options.data_dir);
    app.setDelegate(Some(ProtocolObject::from_ref(&*controller)));
    #[cfg(feature = "smoke")]
    if let Some((phase, output)) = options.smoke {
        smoke::start(&phase, output);
    }
    app.run();
    ExitCode::SUCCESS
}
