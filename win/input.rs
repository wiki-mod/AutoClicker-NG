// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::actions::{Input, MouseAction, MouseButton};
use std::mem::size_of;
use windows_sys::Win32::UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::SetCursorPos};

pub(crate) fn send(input: Input) -> bool {
    if let Input::Mouse { x, y, .. } = input
        && unsafe { SetCursorPos(x, y) } == 0
    {
        return false;
    }
    send_event(input)
}

pub(crate) fn release(input: Input) {
    // Cleanup releases held buttons at the current pointer position.
    send_event(input);
}

fn send_event(input: Input) -> bool {
    let event = match input {
        Input::Key {
            code,
            extended,
            pressed,
        } => {
            let flags = if extended { KEYEVENTF_EXTENDEDKEY } else { 0 }
                | if pressed { 0 } else { KEYEVENTF_KEYUP };
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: code,
                        dwFlags: flags,
                        ..Default::default()
                    },
                },
            }
        }
        Input::Mouse {
            action: MouseAction::Move,
            ..
        } => return true,
        Input::Mouse {
            action: MouseAction::Button(button, pressed),
            ..
        } => {
            let (down, up, data) = match button {
                MouseButton::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, 0),
                MouseButton::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, 0),
                MouseButton::Middle => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0),
                MouseButton::Side1 => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 1),
                MouseButton::Side2 => (MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, 2),
            };
            mouse_input(if pressed { down } else { up }, data)
        }
        Input::Mouse {
            action: MouseAction::Scroll { horizontal, delta },
            ..
        } => mouse_input(
            if horizontal {
                MOUSEEVENTF_HWHEEL
            } else {
                MOUSEEVENTF_WHEEL
            },
            delta as u32,
        ),
    };
    unsafe { SendInput(1, &event, size_of::<INPUT>() as i32) == 1 }
}

pub(crate) fn click_at_cursor(down: u32, up: u32, count: usize) -> bool {
    send_clicks(&click_inputs(down, up, count))
}

pub(crate) fn click_inputs(down: u32, up: u32, count: usize) -> Vec<INPUT> {
    (0..count)
        .flat_map(|_| [mouse_input(down, 0), mouse_input(up, 0)])
        .collect()
}

pub(crate) fn send_clicks(inputs: &[INPUT]) -> bool {
    let size = size_of::<INPUT>() as i32;
    let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), size) } as usize;
    if sent % 2 == 1 {
        unsafe { SendInput(1, &inputs[sent], size) };
    }
    sent == inputs.len()
}

fn mouse_input(flags: u32, data: u32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dwFlags: flags,
                mouseData: data,
                ..Default::default()
            },
        },
    }
}
