// SPDX-License-Identifier: AGPL-3.0-or-later

pub(crate) const MAX_ACTIONS: usize = 500_000;
pub(crate) type Text = [&'static str; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Action {
    pub delay: u32,
    pub input: Input,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Input {
    Key {
        // The key number is the stable ID already used by the .acng format.
        code: u16,
        extended: bool,
        pressed: bool,
    },
    Mouse {
        x: i32,
        y: i32,
        action: MouseAction,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum MouseButton {
    Left,
    Right,
    Middle,
    Side1,
    Side2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MouseAction {
    Move,
    Button(MouseButton, bool),
    Scroll { horizontal: bool, delta: i32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum HeldInput {
    Key(u16, bool),
    Button(MouseButton),
}

impl Input {
    pub(crate) fn held_state(self) -> Option<(HeldInput, Option<Self>)> {
        match self {
            Self::Key {
                code,
                extended,
                pressed,
            } => Some((
                HeldInput::Key(code, extended),
                pressed.then_some(Self::Key {
                    code,
                    extended,
                    pressed: false,
                }),
            )),
            Self::Mouse {
                x,
                y,
                action: MouseAction::Button(button, pressed),
            } => Some((
                HeldInput::Button(button),
                pressed.then_some(Self::Mouse {
                    x,
                    y,
                    action: MouseAction::Button(button, false),
                }),
            )),
            _ => None,
        }
    }
}
