// SPDX-License-Identifier: AGPL-3.0-or-later

use std::fmt::Write as _;

use crate::actions::{Action, Input, MAX_ACTIONS, MouseAction, MouseButton, Text};
use crate::duration_text::{Delay, named_unit};

const OLD_HEADER: &str = "AutoClicker NG 1";
const HEADER: Text = ["AutoClicker NG Skript", "AutoClicker NG Script"];
const KEY_DOWN: &str = "keyd";
const KEY_UP: &str = "keyu";

fn key_event(name: &str) -> Option<&'static str> {
    match name {
        KEY_DOWN | "Taste drücken" | "Key down" => Some(KEY_DOWN),
        KEY_UP | "Taste loslassen" | "Key up" => Some(KEY_UP),
        _ => None,
    }
}
const EXTENDED: Text = [" (erweitert)", " (extended)"];
const STANDARD: Text = [" (Standardcode)", " (standard code)"];

// Stable key IDs used by existing .acng files.
const VK_BACK: u16 = 0x08;
const VK_TAB: u16 = 0x09;
const VK_RETURN: u16 = 0x0d;
const VK_SHIFT: u16 = 0x10;
const VK_CONTROL: u16 = 0x11;
const VK_MENU: u16 = 0x12;
const VK_PAUSE: u16 = 0x13;
const VK_CAPITAL: u16 = 0x14;
const VK_ESCAPE: u16 = 0x1b;
const VK_SPACE: u16 = 0x20;
const VK_PRIOR: u16 = 0x21;
const VK_NEXT: u16 = 0x22;
const VK_END: u16 = 0x23;
const VK_HOME: u16 = 0x24;
const VK_LEFT: u16 = 0x25;
const VK_UP: u16 = 0x26;
const VK_RIGHT: u16 = 0x27;
const VK_DOWN: u16 = 0x28;
const VK_SNAPSHOT: u16 = 0x2c;
const VK_INSERT: u16 = 0x2d;
const VK_DELETE: u16 = 0x2e;
const VK_LWIN: u16 = 0x5b;
const VK_RWIN: u16 = 0x5c;
const VK_APPS: u16 = 0x5d;
const VK_NUMPAD0: u16 = 0x60;
const VK_NUMPAD9: u16 = 0x69;
const VK_MULTIPLY: u16 = 0x6a;
const VK_ADD: u16 = 0x6b;
const VK_SEPARATOR: u16 = 0x6c;
const VK_SUBTRACT: u16 = 0x6d;
const VK_DECIMAL: u16 = 0x6e;
const VK_DIVIDE: u16 = 0x6f;
const VK_F1: u16 = 0x70;
const VK_F24: u16 = 0x87;
const VK_NUMLOCK: u16 = 0x90;
const VK_SCROLL: u16 = 0x91;
const VK_LSHIFT: u16 = 0xa0;
const VK_RSHIFT: u16 = 0xa1;
const VK_LCONTROL: u16 = 0xa2;
const VK_RCONTROL: u16 = 0xa3;
const VK_LMENU: u16 = 0xa4;
const VK_RMENU: u16 = 0xa5;
const VK_OEM_PLUS: u16 = 0xbb;
const VK_OEM_COMMA: u16 = 0xbc;
const VK_OEM_MINUS: u16 = 0xbd;
const VK_OEM_PERIOD: u16 = 0xbe;

const KEY_NAMES: &[(u16, Text)] = &[
    (VK_BACK, ["Rücktaste", "Backspace"]),
    (VK_TAB, ["Tab", "Tab"]),
    (VK_RETURN, ["Enter", "Enter"]),
    (VK_SHIFT, ["Umschalt", "Shift"]),
    (VK_CONTROL, ["Strg", "Ctrl"]),
    (VK_MENU, ["Alt", "Alt"]),
    (VK_PAUSE, ["Pause", "Pause"]),
    (VK_CAPITAL, ["Feststelltaste", "Caps Lock"]),
    (VK_ESCAPE, ["Esc", "Esc"]),
    (VK_SPACE, ["Leertaste", "Space"]),
    (VK_PRIOR, ["Bild hoch", "Page Up"]),
    (VK_NEXT, ["Bild runter", "Page Down"]),
    (VK_END, ["Ende", "End"]),
    (VK_HOME, ["Pos1", "Home"]),
    (VK_LEFT, ["Pfeil links", "Left Arrow"]),
    (VK_UP, ["Pfeil hoch", "Up Arrow"]),
    (VK_RIGHT, ["Pfeil rechts", "Right Arrow"]),
    (VK_DOWN, ["Pfeil runter", "Down Arrow"]),
    (VK_SNAPSHOT, ["Druck", "Print Screen"]),
    (VK_INSERT, ["Einfg", "Insert"]),
    (VK_DELETE, ["Entf", "Delete"]),
    (VK_LWIN, ["Linke Windows-Taste", "Left Windows key"]),
    (VK_RWIN, ["Rechte Windows-Taste", "Right Windows key"]),
    (VK_APPS, ["Menütaste", "Menu key"]),
    (VK_MULTIPLY, ["Ziffernblock *", "Numpad *"]),
    (VK_ADD, ["Ziffernblock +", "Numpad +"]),
    (
        VK_SEPARATOR,
        ["Ziffernblock Trennzeichen", "Numpad separator"],
    ),
    (VK_SUBTRACT, ["Ziffernblock -", "Numpad -"]),
    (VK_DECIMAL, ["Ziffernblock Dezimal", "Numpad decimal"]),
    (VK_DIVIDE, ["Ziffernblock /", "Numpad /"]),
    (VK_NUMLOCK, ["Num-Taste", "Num Lock"]),
    (VK_SCROLL, ["Rollen", "Scroll Lock"]),
    (VK_LSHIFT, ["Umschalt links", "Left Shift"]),
    (VK_RSHIFT, ["Umschalt rechts", "Right Shift"]),
    (VK_LCONTROL, ["Strg links", "Left Ctrl"]),
    (VK_RCONTROL, ["Strg rechts", "Right Ctrl"]),
    (VK_LMENU, ["Alt links", "Left Alt"]),
    (VK_RMENU, ["Alt Gr", "Right Alt"]),
    (VK_OEM_COMMA, ["Komma", "Comma"]),
    (VK_OEM_PERIOD, ["Punkt", "Period"]),
    (VK_OEM_PLUS, ["Plus-Taste", "Plus key"]),
    (VK_OEM_MINUS, ["Minus-Taste", "Minus key"]),
];

const NUMPAD_ENTER: Text = ["Ziffernblock Enter", "Numpad Enter"];
const VERTICAL_SCROLL: Text = ["Mausrad vertikal", "Vertical scroll"];
const HORIZONTAL_SCROLL: Text = ["Mausrad horizontal", "Horizontal scroll"];

const LEGACY_KEY_EXTENDED: u32 = 1;
const LEGACY_KEY_UP: u32 = 2;
const LEGACY_WHEEL: u32 = 0x0800;
const LEGACY_HORIZONTAL_WHEEL: u32 = 0x1000;

const MOUSE_NAMES: &[(MouseAction, u32, u32, Text)] = &[
    (MouseAction::Move, 0, 0, ["Maus bewegen", "Move mouse"]),
    (
        MouseAction::Button(MouseButton::Left, true),
        0x0002,
        0,
        ["Linkstaste drücken", "Left button down"],
    ),
    (
        MouseAction::Button(MouseButton::Left, false),
        0x0004,
        0,
        ["Linkstaste loslassen", "Left button up"],
    ),
    (
        MouseAction::Button(MouseButton::Right, true),
        0x0008,
        0,
        ["Rechtstaste drücken", "Right button down"],
    ),
    (
        MouseAction::Button(MouseButton::Right, false),
        0x0010,
        0,
        ["Rechtstaste loslassen", "Right button up"],
    ),
    (
        MouseAction::Button(MouseButton::Middle, true),
        0x0020,
        0,
        ["Mitteltaste drücken", "Middle button down"],
    ),
    (
        MouseAction::Button(MouseButton::Middle, false),
        0x0040,
        0,
        ["Mitteltaste loslassen", "Middle button up"],
    ),
    (
        MouseAction::Button(MouseButton::Side1, true),
        0x0080,
        1,
        ["Seitentaste 1 drücken", "Side button 1 down"],
    ),
    (
        MouseAction::Button(MouseButton::Side1, false),
        0x0100,
        1,
        ["Seitentaste 1 loslassen", "Side button 1 up"],
    ),
    (
        MouseAction::Button(MouseButton::Side2, true),
        0x0080,
        2,
        ["Seitentaste 2 drücken", "Side button 2 down"],
    ),
    (
        MouseAction::Button(MouseButton::Side2, false),
        0x0100,
        2,
        ["Seitentaste 2 loslassen", "Side button 2 up"],
    ),
];

pub(super) fn format_script(actions: &[Action], language: usize) -> String {
    align_actions(&unaligned_script(actions, language, true))
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ScriptColumns {
    command: usize,
    target: usize,
    delay: usize,
}

pub(crate) fn format_recording_update(
    actions: &[Action],
    displayed: usize,
    columns: &mut ScriptColumns,
    language: usize,
) -> (String, bool) {
    let previous_columns = *columns;
    let new_rows = unaligned_script(&actions[displayed..], language, displayed == 0);
    let aligned = align_with_columns(&new_rows, columns);
    if displayed != 0 && *columns != previous_columns {
        // Earlier rows only need redrawing when a later row widens a column.
        (format_script(actions, language), true)
    } else {
        (aligned, displayed == 0)
    }
}

fn unaligned_script(actions: &[Action], language: usize, include_header: bool) -> String {
    let mut text = String::new();
    if include_header {
        text.push_str(HEADER[language]);
        text.push('\n');
    }
    for &action in actions {
        text.push_str(&format_action(
            action.input,
            language,
            Delay::from_milliseconds(action.delay),
        ));
        text.push('\n');
    }
    text
}

fn format_action(input: Input, language: usize, delay: Delay) -> String {
    match input {
        Input::Key {
            code,
            extended,
            pressed,
        } => {
            let action = if pressed { KEY_DOWN } else { KEY_UP };
            let name = key_name(code, extended, language);
            format!("{action}, {name}, {delay}")
        }
        Input::Mouse {
            x,
            y,
            action: MouseAction::Scroll { horizontal, delta },
        } => {
            let name = if horizontal {
                HORIZONTAL_SCROLL
            } else {
                VERTICAL_SCROLL
            };
            format!("{}, X={x}, Y={y}, Δ={delta}, {delay}", name[language])
        }
        Input::Mouse { x, y, action } => {
            let name = MOUSE_NAMES
                .iter()
                .find(|(candidate, _, _, _)| *candidate == action)
                .expect("all pointer moves and buttons have script names")
                .3;
            format!("{}, X={x}, Y={y}, {delay}", name[language])
        }
    }
}

fn key_name(vk: u16, extended: bool, language: usize) -> String {
    if vk == VK_RETURN && extended {
        return NUMPAD_ENTER[language].to_owned();
    }
    let mut name = match vk {
        0x30..=0x39 | 0x41..=0x5a => char::from(vk as u8).to_string(),
        VK_F1..=VK_F24 => format!("F{}", vk - VK_F1 + 1),
        VK_NUMPAD0..=VK_NUMPAD9 => format!(
            "{} {}",
            ["Ziffernblock", "Numpad"][language],
            vk - VK_NUMPAD0
        ),
        _ => KEY_NAMES.iter().find(|&&(code, _)| code == vk).map_or_else(
            || format!("VK_{vk:02X}"),
            |(_, text)| text[language].to_owned(),
        ),
    };
    if extended != default_extended(vk) {
        name.push_str(if extended {
            EXTENDED[language]
        } else {
            STANDARD[language]
        });
    }
    name
}

fn default_extended(vk: u16) -> bool {
    matches!(
        vk,
        VK_RCONTROL
            | VK_RMENU
            | VK_LWIN
            | VK_RWIN
            | VK_APPS
            | VK_DIVIDE
            | VK_NUMLOCK
            | VK_INSERT
            | VK_DELETE
            | VK_HOME
            | VK_END
            | VK_PRIOR
            | VK_NEXT
            | VK_LEFT
            | VK_RIGHT
            | VK_UP
            | VK_DOWN
            | VK_SNAPSHOT
    )
}

fn parse_key(name: &str) -> Option<(u16, bool)> {
    if NUMPAD_ENTER.contains(&name) {
        return Some((VK_RETURN, true));
    }
    let (name, extended) =
        if let Some(base) = EXTENDED.iter().find_map(|suffix| name.strip_suffix(suffix)) {
            (base, Some(true))
        } else if let Some(base) = STANDARD.iter().find_map(|suffix| name.strip_suffix(suffix)) {
            (base, Some(false))
        } else {
            (name, None)
        };
    let vk = if let [key @ (b'A'..=b'Z' | b'0'..=b'9')] = name.as_bytes() {
        u16::from(*key)
    } else if let Some((code, _)) = KEY_NAMES.iter().find(|(_, names)| names.contains(&name)) {
        *code
    } else if let Some(function) = name.strip_prefix('F') {
        VK_F1
            + function
                .parse::<u16>()
                .ok()
                .filter(|n| (1..=24).contains(n))?
            - 1
    } else if let Some(number) = ["Ziffernblock ", "Numpad "]
        .iter()
        .find_map(|prefix| name.strip_prefix(prefix))
    {
        VK_NUMPAD0 + number.parse::<u16>().ok().filter(|n| *n <= 9)?
    } else {
        u16::from_str_radix(name.strip_prefix("VK_")?, 16)
            .ok()
            .filter(|n| (1..=254).contains(n))?
    };
    Some((vk, extended.unwrap_or_else(|| default_extended(vk))))
}

fn split_comment(line: &str) -> (&str, &str) {
    let offset = [line.find('#'), line.find("//")]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or(line.len());
    line.split_at(offset)
}

pub(super) fn parse_script(text: &str) -> Result<Vec<(usize, Action)>, usize> {
    let mut actions = Vec::new();
    let mut saw_statement = false;
    for (index, line) in text.lines().enumerate() {
        let line = split_comment(line).0.trim();
        if line.is_empty() {
            continue;
        }
        let first = !std::mem::replace(&mut saw_statement, true);
        if first && (line == OLD_HEADER || HEADER.contains(&line)) {
            continue;
        }
        if actions.len() == MAX_ACTIONS {
            return Err(index + 1);
        }
        let action = parse_named_action(line)
            .map(|(action, _)| action)
            .or_else(|| parse_old_action(line))
            .ok_or(index + 1)?;
        actions.push((index + 1, action));
    }
    Ok(actions)
}

fn split_named_delay(line: &str) -> Option<(&str, &str)> {
    let (fields, last) = line.rsplit_once(',')?;
    if named_unit(last.trim()).is_some() {
        let (fields, _) = fields.rsplit_once(',')?;
        Some((fields, &line[fields.len() + 1..]))
    } else {
        Some((fields, last))
    }
}

fn parse_named_action(line: &str) -> Option<(Action, Delay)> {
    let (fields, raw_delay) = split_named_delay(line)?;
    let delay = Delay::parse(raw_delay)?;
    let mut fields = fields.split(',').map(str::trim);
    let name = fields.next()?;
    let input = if let Some(event) = key_event(name) {
        let (code, extended) = parse_key(fields.next()?)?;
        Input::Key {
            code,
            extended,
            pressed: event == KEY_DOWN,
        }
    } else {
        let x = fields.next()?.strip_prefix("X=")?.trim().parse().ok()?;
        let y = fields.next()?.strip_prefix("Y=")?.trim().parse().ok()?;
        let action = if VERTICAL_SCROLL.contains(&name) || HORIZONTAL_SCROLL.contains(&name) {
            MouseAction::Scroll {
                horizontal: HORIZONTAL_SCROLL.contains(&name),
                delta: fields.next()?.strip_prefix("Δ=")?.trim().parse().ok()?,
            }
        } else {
            MOUSE_NAMES
                .iter()
                .find(|(_, _, _, names)| names.contains(&name))?
                .0
        };
        Input::Mouse { x, y, action }
    };
    fields.next().is_none().then_some((
        Action {
            delay: delay.milliseconds,
            input,
        },
        delay,
    ))
}

fn parse_old_action(line: &str) -> Option<Action> {
    let mut fields = line.split_ascii_whitespace();
    let delay = fields.next()?.parse().ok()?;
    let input = match fields.next()? {
        "K" => {
            let code = fields.next()?.parse().ok()?;
            let flags: u32 = fields.next()?.parse().ok()?;
            if !(1..=254).contains(&code) || flags & !(LEGACY_KEY_EXTENDED | LEGACY_KEY_UP) != 0 {
                return None;
            }
            Input::Key {
                code,
                extended: flags & LEGACY_KEY_EXTENDED != 0,
                pressed: flags & LEGACY_KEY_UP == 0,
            }
        }
        "M" => {
            let x = fields.next()?.parse().ok()?;
            let y = fields.next()?.parse().ok()?;
            let flags = fields.next()?.parse().ok()?;
            let data: u32 = fields.next()?.parse().ok()?;
            let action = if matches!(flags, LEGACY_WHEEL | LEGACY_HORIZONTAL_WHEEL) {
                MouseAction::Scroll {
                    horizontal: flags == LEGACY_HORIZONTAL_WHEEL,
                    delta: data as i32,
                }
            } else {
                MOUSE_NAMES
                    .iter()
                    .find(|(_, bits, value, _)| (*bits, *value) == (flags, data))?
                    .0
            };
            Input::Mouse { x, y, action }
        }
        _ => return None,
    };
    fields.next().is_none().then_some(Action { delay, input })
}

pub(super) fn upgrade_legacy_text(text: &str, language: usize) -> String {
    let mut result = String::with_capacity(text.len());
    let mut saw_statement = false;
    for row in text.split_inclusive('\n') {
        let body = row.trim_end_matches(['\r', '\n']);
        let (code, comment) = split_comment(body);
        let line = code.trim();
        let first = !line.is_empty() && !std::mem::replace(&mut saw_statement, true);
        if first && line == OLD_HEADER {
            result.push_str(HEADER[language]);
        } else if let Some((action, delay)) = parse_named_action(line) {
            // Previous releases printed an implicit " ms". An explicitly entered ",ms" remains.
            let delay =
                if delay.unit == Some("ms") && !split_named_delay(line).unwrap().1.contains(',') {
                    Delay::from_milliseconds(delay.milliseconds)
                } else {
                    delay
                };
            result.push_str(&format_action(action.input, language, delay));
        } else if let Some(action) = parse_old_action(line) {
            result.push_str(&format_action(
                action.input,
                language,
                Delay::from_milliseconds(action.delay),
            ));
        } else {
            result.push_str(row);
            continue;
        }
        append_inline_comment(&mut result, comment);
        result.push_str(&row[body.len()..]);
    }
    align_actions(&result)
}

fn append_inline_comment(text: &mut String, comment: &str) {
    if !comment.is_empty() {
        text.push_str("  ");
        text.push_str(comment);
    }
}

fn align_actions(text: &str) -> String {
    align_with_columns(text, &mut ScriptColumns::default())
}

fn align_with_columns(text: &str, widths: &mut ScriptColumns) -> String {
    let rows: Vec<_> = text
        .split_inclusive('\n')
        .map(|row| {
            let body = row.trim_end_matches(['\r', '\n']);
            let (code, comment) = split_comment(body);
            let line = code.trim();
            let columns = parse_named_action(line).and_then(|(_, delay)| {
                let (fields, _) = split_named_delay(line)?;
                let (command, target) = fields.split_once(',')?;
                Some((command.trim(), target.trim(), delay))
            });
            if let Some((command, target, delay)) = columns {
                widths.command = widths.command.max(command.chars().count());
                widths.target = widths.target.max(target.chars().count());
                widths.delay = widths
                    .delay
                    .max(delay.amount.checked_ilog10().unwrap_or(0) as usize + 1);
            }
            (row, comment, &row[body.len()..], columns)
        })
        .collect();
    let mut aligned = String::with_capacity(text.len());
    for (row, comment, line_ending, columns) in rows {
        if let Some((command, target, delay)) = columns {
            let command_gap = widths.command - command.chars().count() + 2;
            let target_gap = widths.target - target.chars().count() + 2;
            let delay_width = widths.delay;
            let _ = write!(
                aligned,
                "{command},{:command_gap$}{target},{:target_gap$}{:>delay_width$}",
                "", "", delay.amount,
            );
            if let Some(unit) = delay.unit {
                let _ = write!(aligned, ",{unit}");
            }
            append_inline_comment(&mut aligned, comment);
            aligned.push_str(line_ending);
        } else {
            aligned.push_str(row);
        }
    }
    aligned
}

pub(super) fn replace_delay(line: &mut String, delay: Delay) {
    let code = split_comment(line).0.trim_end();
    let end = code.len();
    if let Some((fields, value)) = split_named_delay(code) {
        let begin = fields.len() + 1 + (value.len() - value.trim_start().len());
        line.replace_range(begin..end, &delay.to_string());
    } else {
        let leading = code.len() - code.trim_start().len();
        let token = &code[leading..];
        let end = leading + token.find(char::is_whitespace).unwrap_or(token.len());
        line.replace_range(leading..end, &delay.milliseconds.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_languages_round_trip_keys_and_mouse_actions() {
        let actions = [
            Action {
                delay: 0,
                input: Input::Key {
                    code: 87,
                    extended: false,
                    pressed: true,
                },
            },
            Action {
                delay: 65,
                input: Input::Key {
                    code: 87,
                    extended: false,
                    pressed: false,
                },
            },
            Action {
                delay: 30,
                input: Input::Key {
                    code: VK_RIGHT,
                    extended: true,
                    pressed: true,
                },
            },
            Action {
                delay: 15,
                input: Input::Key {
                    code: VK_RETURN,
                    extended: true,
                    pressed: false,
                },
            },
            Action {
                delay: 25,
                input: Input::Mouse {
                    x: -1536,
                    y: 792,
                    action: MouseAction::Button(MouseButton::Left, true),
                },
            },
            Action {
                delay: 7,
                input: Input::Mouse {
                    x: -1536,
                    y: 792,
                    action: MouseAction::Scroll {
                        horizontal: false,
                        delta: -120,
                    },
                },
            },
        ];
        for language in [0, 1] {
            let text = format_script(&actions, language);
            assert!(
                text.lines()
                    .any(|line| line.starts_with("keyd,") && line.ends_with(" 0"))
            );
            let parsed: Vec<_> = parse_script(&text)
                .unwrap()
                .into_iter()
                .map(|(_, action)| action)
                .collect();
            assert_eq!(parsed, actions);
        }
    }

    #[test]
    fn recording_updates_append_rows_and_realign_when_a_column_widens() {
        let actions = [
            Action {
                delay: 0,
                input: Input::Key {
                    code: 87,
                    extended: false,
                    pressed: true,
                },
            },
            Action {
                delay: 5,
                input: Input::Key {
                    code: 87,
                    extended: false,
                    pressed: false,
                },
            },
            Action {
                delay: 25,
                input: Input::Mouse {
                    x: 123,
                    y: 456,
                    action: MouseAction::Move,
                },
            },
        ];
        let mut columns = ScriptColumns::default();
        let (first, replace) = format_recording_update(&actions[..1], 0, &mut columns, 0);
        assert!(replace);
        assert!(first.contains("keyd"));
        let (next, replace) = format_recording_update(&actions[..2], 1, &mut columns, 0);
        assert!(!replace);
        assert_eq!(first + &next, format_script(&actions[..2], 0));
        let (wider, replace) = format_recording_update(&actions, 2, &mut columns, 0);
        assert!(replace);
        assert_eq!(wider, format_script(&actions, 0));
    }

    #[test]
    fn legacy_scripts_upgrade_without_removing_comments_or_drafts() {
        let old = "AutoClicker NG 1\r\n0 K 87 0\r\n# Keep me\r\nTaste loslassen, W, 65 ms\r\nDraft";
        let readable = upgrade_legacy_text(old, 0);
        assert!(readable.contains("keyd,  W,   0"));
        assert!(readable.contains("keyu,  W,  65"));
        assert!(readable.contains("# Keep me\r\n"));
        assert!(readable.ends_with("Draft"));
        assert_eq!(parse_script(&readable), Err(5));
        assert_eq!(
            parse_script(&readable[..readable.len() - 5]),
            parse_script(&old[..old.len() - 5])
        );
    }

    #[test]
    fn command_and_delay_columns_align_across_short_and_long_key_names() {
        let aligned = upgrade_legacy_text("keyd, W, 0 ms\nkeyu, Strg links, 65 ms", 0);
        let rows: Vec<_> = aligned.lines().collect();
        assert_eq!(rows, ["keyd,  W,            0", "keyu,  Strg links,  65"]);
        assert_eq!(rows[0].len(), rows[1].len());
    }

    #[test]
    fn script_accepts_units_and_keeps_explicit_units_on_open() {
        let text =
            "keyd, W, 38,ms\nkeyu, W, 39,s\nMaus bewegen, X=1, Y=2, 1,m\nkeyu, A, 1,h\nkeyd, A, 38";
        let opened = upgrade_legacy_text(text, 0);
        for ending in ["38,ms", "39,s", "1,m", "1,h"] {
            assert!(opened.lines().any(|line| line.ends_with(ending)));
        }
        let delays: Vec<_> = parse_script(&opened)
            .unwrap()
            .into_iter()
            .map(|(_, action)| action.delay)
            .collect();
        assert_eq!(delays, [38, 39_000, 60_000, 3_600_000, 38]);
    }

    #[test]
    fn both_comment_markers_work_before_headers_and_after_actions() {
        let text = concat!(
            "  // note before header\r\n",
            "AutoClicker NG 1 # header note\r\n",
            "0 K 87 0 // pin # and commas, here\r\n",
            "# standalone // comment\r\n",
            "keyu, W, 39,s # keep // trailing text",
        );
        let opened = upgrade_legacy_text(text, 0);
        assert!(
            opened.starts_with("  // note before header\r\nAutoClicker NG Skript  # header note")
        );
        assert!(opened.contains("// pin # and commas, here\r\n# standalone // comment\r\n"));
        assert!(opened.ends_with("# keep // trailing text"));
        let actions = parse_script(&opened).unwrap();
        assert_eq!(actions, parse_script(text).unwrap());
        assert_eq!(
            actions
                .iter()
                .map(|(line, action)| (*line, action.delay))
                .collect::<Vec<_>>(),
            [(3, 0), (5, 39_000)]
        );

        let mut lines: Vec<String> = opened.lines().map(str::to_owned).collect();
        for (line, _) in actions {
            replace_delay(&mut lines[line - 1], Delay::parse("1,m").unwrap());
        }
        let edited = upgrade_legacy_text(&lines.join("\n"), 0);
        assert!(edited.contains("1,m  // pin # and commas, here"));
        assert!(edited.contains("1,m  # keep // trailing text"));
        assert_eq!(parse_script(&(edited + "\nwrong # comment")), Err(6));
    }

    #[test]
    fn editing_delay_leaves_action_and_spacing_intact() {
        for (original, expected) in [
            ("  +25 K 87 2\r", "  80 K 87 2\r"),
            ("keyu,  W,  +25 ms\r", "keyu,  W,  80\r"),
            ("keyu,  W,  1,h\r", "keyu,  W,  80\r"),
        ] {
            let mut line = original.to_owned();
            replace_delay(&mut line, Delay::from_milliseconds(80));
            assert_eq!(line, expected);
        }
    }
}
