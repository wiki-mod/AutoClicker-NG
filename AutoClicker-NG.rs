// SPDX-License-Identifier: AGPL-3.0-or-later

#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

#[path = "shared/actions.rs"]
mod actions;
#[path = "shared/duration_text.rs"]
mod duration_text;
#[path = "shared/playback.rs"]
mod playback;
#[path = "shared/script_text.rs"]
mod script_text;

#[cfg(windows)]
#[path = "win/interval_clicker.rs"]
mod interval_clicker;
#[cfg(target_os = "linux")]
#[path = "lin/linux_app.rs"]
mod linux_app;
#[cfg(windows)]
#[path = "win/macro_window.rs"]
mod macro_window;
#[cfg(windows)]
#[path = "win/window_layout.rs"]
mod window_layout;
#[cfg(windows)]
#[path = "win/input.rs"]
mod windows_input;

#[cfg(windows)]
fn main() {
    let mut args = std::env::args_os().skip(1);
    match args.next() {
        Some(flag) if flag == "--clicker" => {
            macro_window::run(None, false, macro_window::Tab::Clicker)
        }
        Some(flag) if flag == "--run-script" => {
            macro_window::run(args.next().map(Into::into), true, macro_window::Tab::Script)
        }
        Some(flag) if flag == "--open-script" => macro_window::run(
            args.next().map(Into::into),
            false,
            macro_window::Tab::Script,
        ),
        _ => macro_window::run(None, false, macro_window::Tab::Script),
    }
}

#[cfg(target_os = "linux")]
fn main() {
    linux_app::run();
}

#[cfg(not(any(windows, target_os = "linux")))]
fn main() {
    eprintln!("AutoClicker NG is available on Windows.");
}
