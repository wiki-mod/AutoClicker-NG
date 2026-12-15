// SPDX-License-Identifier: AGPL-3.0-or-later

use std::os::windows::ffi::OsStringExt;
use std::{
    cell::RefCell,
    collections::HashMap,
    ffi::OsString,
    fs,
    mem::size_of,
    num::NonZeroU32,
    path::PathBuf,
    ptr::{null, null_mut},
    time::Instant,
};

use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::{ANSI_FIXED_FONT, COLOR_BTNFACE, DEFAULT_GUI_FONT, GetStockObject},
    System::LibraryLoader::{GetModuleHandleW, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
    System::SystemServices::{SS_CENTERIMAGE, SS_ENDELLIPSIS},
    UI::{
        Controls::{
            Dialogs::*, EM_REPLACESEL, EM_SCROLLCARET, EM_SETLIMITTEXT, EM_SETMARGINS,
            EM_SETREADONLY, EM_SETSEL, ICC_TAB_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx,
            NMHDR, TCIF_TEXT, TCITEMW, TCM_GETCURSEL, TCM_INSERTITEMW, TCM_SETCURSEL, TCM_SETITEMW,
            TCN_SELCHANGE,
        },
        HiDpi::*,
        Input::KeyboardAndMouse::*,
        WindowsAndMessaging::*,
    },
};

#[path = "macro_settings.rs"]
mod macro_settings;
use crate::actions::{Action, HeldInput, Input, MAX_ACTIONS, MouseAction, MouseButton, Text};
use crate::duration_text::Delay;
use crate::interval_clicker;
use crate::playback::{AfterAction, Playback};
use crate::script_text::{
    ScriptColumns, format_recording_update, format_script, parse_script, replace_delay,
    upgrade_legacy_text,
};
use crate::window_layout::{children, minimum_client_size};
use crate::windows_input;
use macro_settings::{
    AUTO_RUN_BASE, Binding, HOTKEY_COMMANDS, Hotkey, HotkeySettings, MACRO_HOTKEY_BASE, Options,
};

const RECORD: usize = 1;
const PLAY: usize = 2;
const STOP: usize = 3;
const OPEN: usize = 4;
const SAVE: usize = 5;
const CLEAR: usize = 6;
const OPTIONS: usize = 7;
const SHORTCUTS: usize = 9;
const CHANGE_DELAY: usize = 10;
const EDITOR: usize = 11;
const HELP: usize = 12;
const LOOP: usize = 13;
const AUTO_RUN: usize = 14;
const CURSOR_ON: usize = 15;
const CURSOR_OFF: usize = 16;
const LOOP_ON: usize = 17;
const LOOP_OFF: usize = 18;
const CLICK_LEFT: usize = 19;
const CLICK_RIGHT: usize = 20;
const CLICK_DOUBLE: usize = 21;
const ENDLESS: usize = 22;
const TABS: usize = 23;

const MARGIN: i32 = 12;
const CONTROLS_WIDTH: i32 = 112;
const EDITOR_LEFT: i32 = MARGIN + CONTROLS_WIDTH + 8;
const EDITOR_WIDTH: i32 = 258;
const TAB_HEIGHT: i32 = 30;
const CLIENT_WIDTH: i32 = interval_clicker::PANEL_WIDTH;
const CONTENT_HEIGHT: i32 = 434;
const CLIENT_HEIGHT: i32 = CONTENT_HEIGHT + TAB_HEIGHT;
const BUTTON_HEIGHT: i32 = 22;
const FILE_BUTTON_WIDTH: i32 = 82;
const FILE_BUTTON_GAP: i32 = 6;
const FILE_ROW: i32 = 384;
const MAX_SCRIPT_BYTES: usize = 32 * 1024 * 1024;
const TIMER: usize = 1;

// Rich Edit messages and flags from Richedit.h.
const EM_EXLIMITTEXT: u32 = WM_USER + 53;
const EM_SETEVENTMASK: u32 = WM_USER + 69;
const EM_SETTEXTMODE: u32 = WM_USER + 89;
const ENM_CHANGE: isize = 1;
const TM_PLAINTEXT: usize = 1;
struct Recording {
    keyboard: HHOOK,
    mouse: HHOOK,
    last: Option<Instant>,
    moves: bool,
    pressed_keys: [bool; 256],
    displayed: usize,
    columns: ScriptColumns,
}

impl Drop for Recording {
    fn drop(&mut self) {
        unsafe {
            UnhookWindowsHookEx(self.keyboard);
            UnhookWindowsHookEx(self.mouse);
        }
    }
}

struct RunningPlayback {
    timeline: Playback,
    held: HashMap<HeldInput, Input>,
}

impl RunningPlayback {
    fn release_held_inputs(&mut self) {
        for (_, input) in self.held.drain() {
            windows_input::release(input);
        }
    }
}

impl Drop for RunningPlayback {
    fn drop(&mut self) {
        self.release_held_inputs();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    Script = 0,
    Clicker = 1,
}

const TAB_LABELS: [Text; 2] = [["Skript", "Script"], ["Autoklicker", "Auto Clicker"]];

struct App {
    hwnd: HWND,
    sequence: HWND,
    status: HWND,
    loop_toggle: HWND,
    endless: HWND,
    loops: HWND,
    delay: HWND,
    moves: HWND,
    tab_control: HWND,
    script_controls: Vec<HWND>,
    clicker_page: HWND,
    labels: Vec<(HWND, Text)>,
    command_buttons: Vec<(usize, HWND)>,
    language: usize,
    bindings: Vec<Binding>,
    registered_keys: Vec<u8>,
    hotkeys: HotkeySettings,
    registered_hotkeys: Vec<Hotkey>,
    message: Text,
    script: Vec<Action>,
    recording: Option<Recording>,
    playback: Option<RunningPlayback>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn label(hwnd: HWND, text: &str) {
    unsafe { SetWindowTextW(hwnd, wide(text).as_ptr()) };
}

fn read_text(hwnd: HWND) -> String {
    let mut buffer = vec![0; unsafe { GetWindowTextLengthW(hwnd) } as usize + 1];
    let length = unsafe { GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };
    String::from_utf16_lossy(&buffer[..length as usize])
}

struct Layout(HWND, i32, i32);

impl Layout {
    fn control(&self, class: &str, title: &str, style: u32, id: usize, rect: [i32; 4]) -> HWND {
        let [x, y, w, h] = [rect[0], rect[1] + self.2, rect[2], rect[3]].map(|n| n * self.1 / 96);
        unsafe {
            let hwnd = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(title).as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                x,
                y,
                w,
                h,
                self.0,
                id as HMENU,
                null_mut(),
                null(),
            );
            SendMessageW(
                hwnd,
                WM_SETFONT,
                GetStockObject(DEFAULT_GUI_FONT) as usize,
                1,
            );
            hwnd
        }
    }
}

impl App {
    fn new(hwnd: HWND) -> Self {
        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96) as i32;
        let ui = Layout(hwnd, dpi, TAB_HEIGHT);
        let mut labels = Vec::new();
        let mut command_buttons = Vec::new();
        let editor_rect = [EDITOR_LEFT, 14, EDITOR_WIDTH, 358];
        let editor_style = WS_TABSTOP
            | WS_BORDER
            | WS_VSCROLL
            | WS_HSCROLL
            | (ES_MULTILINE | ES_AUTOVSCROLL | ES_AUTOHSCROLL | ES_WANTRETURN) as u32;
        let rich_editor = ui.control("RICHEDIT50W", "", editor_style, EDITOR, editor_rect);
        let sequence = if rich_editor.is_null() {
            let edit = ui.control("EDIT", "", editor_style, EDITOR, editor_rect);
            unsafe { SendMessageW(edit, EM_SETLIMITTEXT, MAX_SCRIPT_BYTES, 0) };
            edit
        } else {
            unsafe {
                SendMessageW(rich_editor, EM_SETTEXTMODE, TM_PLAINTEXT, 0);
                SendMessageW(rich_editor, EM_EXLIMITTEXT, 0, MAX_SCRIPT_BYTES as isize);
                SendMessageW(rich_editor, EM_SETEVENTMASK, 0, ENM_CHANGE);
            }
            rich_editor
        };
        let margin = 6 * ui.1 / 96;
        unsafe {
            SendMessageW(
                sequence,
                WM_SETFONT,
                GetStockObject(ANSI_FIXED_FONT) as usize,
                1,
            );
            SendMessageW(
                sequence,
                EM_SETMARGINS,
                (EC_LEFTMARGIN | EC_RIGHTMARGIN) as usize,
                (margin | (margin << 16)) as isize,
            );
        }
        let panel_button = |y| [MARGIN, y, CONTROLS_WIDTH, BUTTON_HEIGHT];
        let file_button = |index| {
            [
                EDITOR_LEFT + index * (FILE_BUTTON_WIDTH + FILE_BUTTON_GAP),
                FILE_ROW,
                FILE_BUTTON_WIDTH,
                BUTTON_HEIGHT,
            ]
        };
        for (id, text, rect) in [
            (RECORD, ["Aufnehmen", "Record"], panel_button(14)),
            (PLAY, ["Abspielen", "Play"], panel_button(82)),
            (STOP, ["Stopp", "Stop"], panel_button(167)),
            (SHORTCUTS, ["Tastenkürzel", "Hot Keys"], panel_button(208)),
            (
                AUTO_RUN,
                ["Skriptkürzel", "Auto Run Keys"],
                panel_button(236),
            ),
            (OPTIONS, ["Optionen", "Options"], panel_button(264)),
            (
                CHANGE_DELAY,
                ["Verzögerung ändern", "Change Delay"],
                panel_button(350),
            ),
            (HELP, ["Hilfe", "Help"], panel_button(FILE_ROW)),
            (OPEN, ["Öffnen…", "Open…"], file_button(0)),
            (SAVE, ["Speichern…", "Save…"], file_button(1)),
            (CLEAR, ["Leeren", "Clear"], file_button(2)),
        ] {
            let control = ui.control("BUTTON", "", WS_TABSTOP, id, rect);
            labels.push((control, text));
            command_buttons.push((id, control));
        }
        let moves = ui.control(
            "BUTTON",
            "",
            WS_TABSTOP | BS_AUTOCHECKBOX as u32,
            0,
            [MARGIN, 43, CONTROLS_WIDTH, 22],
        );
        labels.push((moves, ["Cursor erfassen", "Record cursor"]));
        let loop_toggle = ui.control(
            "BUTTON",
            "",
            WS_TABSTOP | BS_AUTOCHECKBOX as u32,
            LOOP,
            [MARGIN, 111, 53, 22],
        );
        labels.push((loop_toggle, ["Schleife", "Loop"]));
        let loops = ui.control(
            "EDIT",
            "2",
            WS_TABSTOP | WS_BORDER | (ES_NUMBER | ES_RIGHT | ES_AUTOHSCROLL) as u32,
            0,
            [MARGIN + 56, 111, CONTROLS_WIDTH - 56, 22],
        );
        let endless = ui.control(
            "BUTTON",
            "",
            WS_TABSTOP | BS_AUTOCHECKBOX as u32,
            ENDLESS,
            [MARGIN, 136, CONTROLS_WIDTH, 22],
        );
        labels.push((endless, ["Endlos", "Endless"]));
        let hotkeys = HotkeySettings::load();
        let delay = ui.control(
            "EDIT",
            &hotkeys.default_delay.to_string(),
            WS_TABSTOP | WS_BORDER | (ES_AUTOHSCROLL | ES_CENTER) as u32,
            0,
            [MARGIN, 323, CONTROLS_WIDTH, 22],
        );
        let status = ui.control(
            "STATIC",
            "",
            SS_CENTERIMAGE | SS_ENDELLIPSIS,
            0,
            [MARGIN, 412, CLIENT_WIDTH - 2 * MARGIN, 17],
        );
        let registered_hotkeys: Vec<_> = hotkeys
            .keys
            .into_iter()
            .flatten()
            .filter(|&key| key.register(hwnd))
            .collect();
        let mut all_registered = registered_hotkeys.len() == hotkeys.keys.iter().flatten().count();
        let bindings = macro_settings::load_bindings();
        let registered_keys: Vec<_> = bindings
            .iter()
            .filter_map(|binding| {
                macro_settings::register_binding(hwnd, binding.key).then_some(binding.key)
            })
            .collect();
        all_registered &= registered_keys.len() == bindings.len();
        let script_controls = children(hwnd).collect();
        let tab_control = Layout(hwnd, dpi, 0).control(
            "SysTabControl32",
            "",
            WS_TABSTOP | WS_CLIPSIBLINGS,
            TABS,
            [0, 0, CLIENT_WIDTH, TAB_HEIGHT],
        );
        for index in 0..TAB_LABELS.len() {
            let mut item = TCITEMW {
                mask: TCIF_TEXT,
                pszText: null_mut(),
                ..Default::default()
            };
            let mut text = wide(TAB_LABELS[index][0]);
            item.pszText = text.as_mut_ptr();
            unsafe {
                SendMessageW(
                    tab_control,
                    TCM_INSERTITEMW,
                    index,
                    &item as *const TCITEMW as isize,
                )
            };
        }
        let mut app = Self {
            hwnd,
            sequence,
            status,
            loop_toggle,
            endless,
            loops,
            delay,
            moves,
            tab_control,
            script_controls,
            clicker_page: null_mut(),
            labels,
            command_buttons,
            language: Options::load().language,
            bindings,
            registered_keys,
            hotkeys,
            registered_hotkeys,
            message: ["Bereit", "Ready"],
            script: Vec::new(),
            recording: None,
            playback: None,
        };
        if !all_registered {
            app.message = [
                "Mindestens ein globales Tastenkürzel ist belegt.",
                "At least one global shortcut is already in use.",
            ];
        }
        app.localize();
        app
    }

    fn select_tab(&mut self, tab: Tab) {
        if tab == Tab::Clicker && self.clicker_page.is_null() {
            self.clicker_page = interval_clicker::create_page(self.hwnd, self.language);
            if self.clicker_page.is_null() {
                unsafe { SendMessageW(self.tab_control, TCM_SETCURSEL, Tab::Script as usize, 0) };
                self.state([
                    "Autoklicker konnte nicht geöffnet werden.",
                    "Could not open the auto clicker.",
                ]);
                return;
            }
        }
        unsafe {
            SendMessageW(self.tab_control, TCM_SETCURSEL, tab as usize, 0);
            for &control in &self.script_controls {
                ShowWindow(
                    control,
                    if tab == Tab::Script {
                        SW_SHOWNA
                    } else {
                        SW_HIDE
                    },
                );
            }
            if !self.clicker_page.is_null() {
                ShowWindow(
                    self.clicker_page,
                    if tab == Tab::Clicker {
                        SW_SHOWNA
                    } else {
                        SW_HIDE
                    },
                );
            }
        }
        self.resize();
    }

    fn resize(&self) {
        unsafe {
            let mut client = RECT::default();
            if GetClientRect(self.hwnd, &mut client) == 0 || client.right == 0 || client.bottom == 0
            {
                return;
            }
            let dpi = GetDpiForWindow(self.hwnd).max(96) as i32;
            let scale = |size| size * dpi / 96;
            let width = client.right.max(scale(CLIENT_WIDTH));
            let height = client.bottom.max(scale(CLIENT_HEIGHT));
            let tabs = scale(TAB_HEIGHT);
            let left = scale(EDITOR_LEFT);
            let right = width - scale(MARGIN);
            let editor_top = scale(TAB_HEIGHT + 14);
            let file_row = height - scale(CONTENT_HEIGHT - FILE_ROW);
            let gap = scale(FILE_BUTTON_GAP);
            let file_width = (right - left - 2 * gap) / 3;
            MoveWindow(self.tab_control, 0, 0, width, tabs, 1);
            MoveWindow(
                self.sequence,
                left,
                editor_top,
                right - left,
                file_row - scale(12) - editor_top,
                1,
            );
            MoveWindow(
                GetDlgItem(self.hwnd, HELP as i32),
                scale(MARGIN),
                file_row,
                scale(CONTROLS_WIDTH),
                scale(BUTTON_HEIGHT),
                1,
            );
            for (index, id) in [OPEN, SAVE, CLEAR].into_iter().enumerate() {
                let x = left + index as i32 * (file_width + gap);
                let width = if id == CLEAR { right - x } else { file_width };
                MoveWindow(
                    GetDlgItem(self.hwnd, id as i32),
                    x,
                    file_row,
                    width,
                    scale(BUTTON_HEIGHT),
                    1,
                );
            }
            MoveWindow(
                self.status,
                scale(MARGIN),
                height - scale(22),
                width - scale(2 * MARGIN),
                scale(17),
                1,
            );
            if !self.clicker_page.is_null() {
                MoveWindow(self.clicker_page, 0, tabs, width, height - tabs, 1);
            }
        }
    }

    fn localize(&mut self) {
        for &(control, text) in &self.labels {
            label(control, text[self.language]);
        }
        for (index, text) in TAB_LABELS.into_iter().enumerate() {
            let mut title = wide(text[self.language]);
            let item = TCITEMW {
                mask: TCIF_TEXT,
                pszText: title.as_mut_ptr(),
                ..Default::default()
            };
            unsafe {
                SendMessageW(
                    self.tab_control,
                    TCM_SETITEMW,
                    index,
                    &item as *const TCITEMW as isize,
                )
            };
        }
        self.state(self.message);
    }

    fn state(&mut self, message: Text) {
        self.message = message;
        label(self.status, message[self.language]);
        let busy = self.recording.is_some() || self.playback.is_some();
        unsafe { SendMessageW(self.sequence, EM_SETREADONLY, usize::from(busy), 0) };
        self.update_controls();
    }

    fn update_controls(&self) {
        let idle = self.recording.is_none() && self.playback.is_none();
        let has_text = unsafe { GetWindowTextLengthW(self.sequence) } > 0;
        unsafe {
            let finite = idle && !self.endless_enabled();
            EnableWindow(self.loops, i32::from(finite && self.loop_enabled()));
            EnableWindow(self.loop_toggle, i32::from(finite));
            EnableWindow(self.endless, i32::from(idle));
            EnableWindow(self.moves, i32::from(idle));
            EnableWindow(self.delay, i32::from(idle));
        }
        for &(id, control) in &self.command_buttons {
            let enabled = match id {
                STOP => !idle,
                PLAY | SAVE | CLEAR | CHANGE_DELAY => idle && has_text,
                _ => idle,
            };
            unsafe { EnableWindow(control, i32::from(enabled)) };
        }
    }

    fn set_script_text(&self, text: &str) {
        let crlf = text.replace("\r\n", "\n").replace('\n', "\r\n");
        label(self.sequence, &crlf);
    }

    fn read_actions(&mut self) -> Option<Vec<(usize, Action)>> {
        match parse_script(&read_text(self.sequence)) {
            Ok(actions) if !actions.is_empty() => Some(actions),
            Ok(_) => {
                self.state([
                    "Das Skript enthält keine Aktionen.",
                    "The script contains no actions.",
                ]);
                None
            }
            Err(line) => {
                self.state([
                    "Das Skript enthält einen Fehler.",
                    "The script contains an error.",
                ]);
                label(
                    self.status,
                    &format!(
                        "{} {line}",
                        ["Ungültige Aktion in Zeile", "Invalid action on line"][self.language],
                    ),
                );
                None
            }
        }
    }

    fn record(&mut self) {
        let instance = unsafe { GetModuleHandleW(null()) };
        let keyboard = unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_hook), instance, 0) };
        let mouse = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), instance, 0) };
        let recording = Recording {
            keyboard,
            mouse,
            last: None,
            moves: unsafe { SendMessageW(self.moves, BM_GETCHECK, 0, 0) } == 1,
            pressed_keys: [false; 256],
            displayed: 0,
            columns: ScriptColumns::default(),
        };
        if keyboard.is_null()
            || mouse.is_null()
            || unsafe { SetTimer(self.hwnd, TIMER, 40, None) } == 0
        {
            self.state([
                "Aufnahme konnte nicht gestartet werden.",
                "Could not start recording.",
            ]);
            return;
        }
        self.script.clear();
        self.recording = Some(recording);
        self.state([
            "Aufnahme läuft. Mit Stopp beenden.",
            "Recording. Use Stop to finish.",
        ]);
    }

    fn append(&mut self, input: Input) {
        let Some(recording) = &mut self.recording else {
            return;
        };
        if self.script.len() == MAX_ACTIONS {
            unsafe { PostMessageW(self.hwnd, WM_APP, 0, 0) };
            return;
        }
        let now = Instant::now();
        let delay = recording.last.replace(now).map_or(0, |previous| {
            now.duration_since(previous)
                .as_millis()
                .min(u32::MAX as u128) as u32
        });
        self.script.push(Action { delay, input });
    }

    fn refresh_recording(&mut self) {
        let Some(recording) = &mut self.recording else {
            return;
        };
        if recording.displayed == self.script.len() {
            return;
        }
        let (text, replace) = format_recording_update(
            &self.script,
            recording.displayed,
            &mut recording.columns,
            self.language,
        );
        recording.displayed = self.script.len();
        if replace {
            self.set_script_text(&text);
        } else {
            let text = wide(&text.replace('\n', "\r\n"));
            unsafe {
                SendMessageW(self.sequence, EM_SETREADONLY, 0, 0);
                let end = GetWindowTextLengthW(self.sequence);
                SendMessageW(self.sequence, EM_SETSEL, end as usize, end as isize);
                SendMessageW(self.sequence, EM_REPLACESEL, 0, text.as_ptr() as isize);
                SendMessageW(self.sequence, EM_SETREADONLY, 1, 0);
            }
        }
        unsafe {
            let end = GetWindowTextLengthW(self.sequence);
            SendMessageW(self.sequence, EM_SETSEL, end as usize, end as isize);
            SendMessageW(self.sequence, EM_SCROLLCARET, 0, 0);
        }
    }

    fn stop(&mut self, text: Text) {
        let text = if self.recording.take().is_some() {
            if self.script.is_empty() {
                ["Keine Aktionen aufgenommen.", "No actions recorded."]
            } else {
                self.set_script_text(&format_script(&self.script, self.language));
                text
            }
        } else {
            text
        };
        self.playback = None;
        self.script.clear();
        unsafe { KillTimer(self.hwnd, TIMER) };
        self.state(text);
    }

    fn play(&mut self) {
        let Some(actions) = self.read_actions() else {
            return;
        };
        self.start_playback(actions.into_iter().map(|(_, action)| action).collect());
    }

    fn start_playback(&mut self, actions: Vec<Action>) {
        if actions.is_empty() {
            self.state([
                "Das Skript enthält keine Aktionen.",
                "The script contains no actions.",
            ]);
            return;
        };
        let loops = if self.endless_enabled() {
            None
        } else if self.loop_enabled() {
            let Some(loops) = read_text(self.loops).trim().parse::<NonZeroU32>().ok() else {
                self.state([
                    "Mindestens einen Durchlauf eingeben.",
                    "Enter at least one loop.",
                ]);
                return;
            };
            Some(loops)
        } else {
            Some(NonZeroU32::MIN)
        };
        let Some(timeline) = Playback::new(actions, loops, Instant::now()) else {
            return;
        };
        if unsafe { SetTimer(self.hwnd, TIMER, 10, None) } == 0 {
            self.state([
                "Wiedergabe konnte nicht gestartet werden.",
                "Could not start playback.",
            ]);
            return;
        }
        self.playback = Some(RunningPlayback {
            timeline,
            held: HashMap::new(),
        });
        self.state([
            "Wiedergabe läuft. Mit Stopp beenden.",
            "Playing. Use Stop to finish.",
        ]);
    }

    fn tick(&mut self) {
        let Some(play) = &mut self.playback else {
            return;
        };
        // Yield to stop commands even when a script contains many simultaneous actions.
        for _ in 0..64 {
            let Some((input, after)) = play.timeline.next(Instant::now()) else {
                return;
            };
            if !windows_input::send(input) {
                return self.stop([
                    "Windows konnte die Aktion nicht senden.",
                    "Windows could not send the action.",
                ]);
            }
            if let Some((id, release)) = input.held_state() {
                if let Some(release) = release {
                    play.held.insert(id, release);
                } else {
                    play.held.remove(&id);
                }
            }
            match after {
                AfterAction::Continue => {}
                AfterAction::NextLoop => play.release_held_inputs(),
                AfterAction::Finished => {
                    return self.stop(["Wiedergabe beendet.", "Playback finished."]);
                }
            }
        }
    }

    fn endless_enabled(&self) -> bool {
        unsafe { SendMessageW(self.endless, BM_GETCHECK, 0, 0) == 1 }
    }

    fn loop_enabled(&self) -> bool {
        unsafe { SendMessageW(self.loop_toggle, BM_GETCHECK, 0, 0) == 1 }
    }

    fn options(&mut self) {
        let previous = Options::load();
        let Some(options) = macro_settings::options_dialog(self.hwnd, previous) else {
            return;
        };
        let result = options.save(previous);
        self.set_language(Options::load().language);
        if result.is_err() {
            self.state([
                "Optionen konnten nicht vollständig gespeichert werden.",
                "Could not save all options.",
            ]);
        }
    }

    fn set_language(&mut self, language: usize) {
        if self.language != language {
            self.language = language;
            self.localize();
            if let Some(recording) = &mut self.recording {
                recording.displayed = 0;
                recording.columns = ScriptColumns::default();
                self.refresh_recording();
            }
        }
        interval_clicker::set_language(language);
    }

    fn save_language(&mut self, language: usize) {
        let previous = Options::load();
        if (Options {
            language,
            ..previous
        })
        .save(previous)
        .is_ok()
        {
            self.set_language(language);
        } else {
            self.set_language(previous.language);
            self.state([
                "Sprache konnte nicht gespeichert werden.",
                "Could not save the language.",
            ]);
        }
    }

    fn configure_hotkeys(&mut self) {
        let Some(settings) = macro_settings::hotkeys_dialog(self.hwnd, self.language, self.hotkeys)
        else {
            return;
        };
        let mut added = Vec::new();
        for key in settings.keys.into_iter().flatten() {
            if self.registered_hotkeys.contains(&key) {
                continue;
            }
            if !key.register(self.hwnd) {
                for key in added {
                    Hotkey::unregister(key, self.hwnd);
                }
                self.state([
                    "Ein Tastenkürzel ist nicht verfügbar.",
                    "A shortcut is unavailable.",
                ]);
                return;
            }
            added.push(key);
        }
        if settings.save().is_err() {
            for key in added {
                key.unregister(self.hwnd);
            }
            self.state([
                "Tastenkürzel konnten nicht gespeichert werden.",
                "Could not save hotkeys.",
            ]);
            return;
        }
        for &key in &self.registered_hotkeys {
            if !settings.keys.contains(&Some(key)) {
                key.unregister(self.hwnd);
            }
        }
        if settings.default_delay.to_string() != self.hotkeys.default_delay.to_string() {
            label(self.delay, &settings.default_delay.to_string());
        }
        self.hotkeys = settings;
        self.registered_hotkeys = settings.keys.into_iter().flatten().collect();
        self.state(["Tastenkürzel gespeichert.", "Hotkeys saved."]);
    }

    fn trigger_hotkey(&mut self, id: usize) {
        for (command, key) in HOTKEY_COMMANDS.into_iter().zip(self.hotkeys.keys) {
            if let Some(key) = key
                && key.id() == id
                && self.registered_hotkeys.contains(&key)
            {
                self.command(command);
                return;
            }
        }
    }

    fn auto_run_settings(&mut self) {
        let Some(bindings) =
            macro_settings::auto_run_dialog(self.hwnd, self.language, &self.bindings)
        else {
            return;
        };
        let mut added = Vec::new();
        for binding in &bindings {
            if self.registered_keys.contains(&binding.key) {
                continue;
            }
            if !macro_settings::register_binding(self.hwnd, binding.key) {
                for key in added {
                    macro_settings::unregister_binding(self.hwnd, key);
                }
                self.state([
                    "Ein Skriptkürzel ist bereits belegt.",
                    "A script shortcut is already in use.",
                ]);
                label(
                    self.status,
                    &format!(
                        "{} {}",
                        ["Tastenkürzel bereits belegt:", "Shortcut already in use:"][self.language],
                        char::from(binding.key)
                    ),
                );
                return;
            }
            added.push(binding.key);
        }
        if macro_settings::save_bindings(&bindings).is_err() {
            for key in added {
                macro_settings::unregister_binding(self.hwnd, key);
            }
            self.state([
                "Skriptkürzel konnten nicht gespeichert werden.",
                "Could not save script shortcuts.",
            ]);
            return;
        }
        for &key in &self.registered_keys {
            if !bindings.iter().any(|binding| binding.key == key) {
                macro_settings::unregister_binding(self.hwnd, key);
            }
        }
        self.registered_keys = bindings.iter().map(|binding| binding.key).collect();
        self.bindings = bindings;
        self.state(["Skriptkürzel gespeichert.", "Script shortcuts saved."]);
    }

    fn auto_run(&mut self, id: usize) {
        if self.recording.is_some() || self.playback.is_some() {
            return;
        }
        let Some(binding) = self
            .bindings
            .iter()
            .find(|binding| AUTO_RUN_BASE + binding.key as usize == id)
        else {
            return;
        };
        let Some(text) = load_script_text(&binding.path) else {
            self.state([
                "Skriptdatei konnte nicht gelesen werden.",
                "Could not read the script file.",
            ]);
            return;
        };
        match parse_script(&text) {
            Ok(actions) => {
                self.start_playback(actions.into_iter().map(|(_, action)| action).collect())
            }
            Err(line) => {
                self.state([
                    "Das zugeordnete Skript enthält einen Fehler.",
                    "The assigned script contains an error.",
                ]);
                label(
                    self.status,
                    &format!(
                        "{} {line}",
                        [
                            "Ungültige Aktion im zugeordneten Skript, Zeile",
                            "Invalid action in assigned script, line"
                        ][self.language]
                    ),
                );
            }
        }
    }

    fn open_associated(&mut self, path: &std::path::Path) {
        if !self.open_script(path) {
            return;
        }
        if Options::load().confirm {
            let question = format!(
                "{}\n{}",
                ["Dieses Skript ausführen?", "Run this script?"][self.language],
                path.display()
            );
            let response = unsafe {
                MessageBoxW(
                    self.hwnd,
                    wide(&question).as_ptr(),
                    wide("AutoClicker NG").as_ptr(),
                    MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
                )
            };
            if response != IDYES {
                return;
            }
            unsafe { ShowWindow(self.hwnd, SW_MINIMIZE) };
        }
        self.play();
    }

    fn command(&mut self, id: usize) {
        if id == STOP && (self.recording.is_some() || self.playback.is_some()) {
            self.stop(["Gestoppt.", "Stopped."]);
            return;
        }
        match id {
            CURSOR_ON | CURSOR_OFF => {
                let enabled = id == CURSOR_ON;
                unsafe { SendMessageW(self.moves, BM_SETCHECK, usize::from(enabled), 0) };
                if let Some(recording) = &mut self.recording {
                    recording.moves = enabled;
                }
                return;
            }
            LOOP_ON | LOOP_OFF => {
                unsafe {
                    SendMessageW(self.loop_toggle, BM_SETCHECK, usize::from(id == LOOP_ON), 0);
                    if id == LOOP_OFF {
                        SendMessageW(self.endless, BM_SETCHECK, 0, 0);
                    }
                };
                self.update_controls();
                return;
            }
            _ => {}
        }
        if self.recording.is_some() || self.playback.is_some() {
            return;
        }
        match id {
            RECORD => self.record(),
            PLAY => self.play(),
            CLICK_LEFT | CLICK_RIGHT | CLICK_DOUBLE => {
                let (down, up) = if id == CLICK_RIGHT {
                    (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP)
                } else {
                    (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP)
                };
                if !windows_input::click_at_cursor(down, up, 1 + usize::from(id == CLICK_DOUBLE)) {
                    self.state([
                        "Windows konnte den Klick nicht senden.",
                        "Windows could not send the click.",
                    ]);
                }
            }
            CLEAR => {
                self.set_script_text("");
                self.state(["Makro geleert.", "Macro cleared."]);
            }
            CHANGE_DELAY => {
                let Some(delay) = Delay::parse(&read_text(self.delay)) else {
                    self.state(["Gültige Verzögerung eingeben.", "Enter a valid delay."]);
                    return;
                };
                let Some(actions) = self.read_actions() else {
                    return;
                };
                let original = read_text(self.sequence);
                let mut lines: Vec<String> = original.split('\n').map(str::to_owned).collect();
                for (line, _) in actions {
                    replace_delay(&mut lines[line - 1], delay);
                }
                self.set_script_text(&upgrade_legacy_text(&lines.join("\n"), self.language));
                self.state(["Verzögerungen aktualisiert.", "Delays updated."]);
            }
            OPEN => self.open(),
            SAVE => self.save(),
            SHORTCUTS => self.configure_hotkeys(),
            LOOP | ENDLESS => self.update_controls(),
            AUTO_RUN => self.auto_run_settings(),
            OPTIONS => self.options(),
            HELP => unsafe {
                MessageBoxW(
                    self.hwnd,
                    wide([
                        "Aufnehmen startet die Aufnahme. Stopp schreibt die Aktionen ins Skriptfeld.\n\nDas Skriptfeld lässt sich frei bearbeiten. Abspielen verwendet den aktuellen Text. # und // beginnen Kommentare, auch hinter einer Aktion.",
                        "Record starts recording. Stop writes the actions to the script editor.\n\nYou can edit the script directly. Play uses the current text. # and // start comments, including after an action.",
                    ][self.language]).as_ptr(),
                    wide(["Hilfe", "Help"][self.language]).as_ptr(),
                    MB_OK | MB_ICONINFORMATION,
                );
            },
            _ => {}
        }
    }

    fn open(&mut self) {
        let Some(path) = choose_script_file(self.hwnd, false) else {
            return;
        };
        self.open_script(&path);
    }

    fn open_script(&mut self, path: &std::path::Path) -> bool {
        if let Some(text) = load_script_text(path) {
            self.set_script_text(&upgrade_legacy_text(&text, self.language));
            self.state(["Makro geöffnet.", "Macro opened."]);
            true
        } else {
            self.state([
                "Makrodatei konnte nicht gelesen werden.",
                "Could not read the macro file.",
            ]);
            false
        }
    }

    fn save(&mut self) {
        let Some(path) = choose_script_file(self.hwnd, true) else {
            return;
        };
        let text = read_text(self.sequence).replace("\r\n", "\n");
        if text.len() <= MAX_SCRIPT_BYTES && fs::write(path, text).is_ok() {
            self.state(["Makro gespeichert.", "Macro saved."]);
        } else {
            self.state([
                "Makro konnte nicht gespeichert werden.",
                "Could not save the macro.",
            ]);
        }
    }
}

fn load_script_text(path: &std::path::Path) -> Option<String> {
    fs::metadata(path)
        .ok()
        .filter(|info| info.len() <= MAX_SCRIPT_BYTES as u64)
        .and_then(|_| fs::read_to_string(path).ok())
        .filter(|text| !text.contains('\0'))
}

fn choose_script_file(hwnd: HWND, save: bool) -> Option<PathBuf> {
    let mut buffer = [0u16; 32768];
    let filter = wide("AutoClicker NG (*.acng)\0*.acng\0");
    let extension = wide("acng");
    let flags = OFN_EXPLORER
        | OFN_NOCHANGEDIR
        | OFN_PATHMUSTEXIST
        | if save {
            OFN_OVERWRITEPROMPT
        } else {
            OFN_FILEMUSTEXIST
        };
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFile: buffer.as_mut_ptr(),
        nMaxFile: buffer.len() as u32,
        lpstrFilter: filter.as_ptr(),
        lpstrDefExt: extension.as_ptr(),
        Flags: flags,
        ..Default::default()
    };
    let selected = unsafe {
        if save {
            GetSaveFileNameW(&mut dialog)
        } else {
            GetOpenFileNameW(&mut dialog)
        }
    };
    if selected == 0 {
        return None;
    }
    let name = &buffer[..buffer.iter().position(|&unit| unit == 0)?];
    Some(OsString::from_wide(name).into())
}

fn with_app(action: impl FnOnce(&mut App)) {
    APP.with(|state| {
        if let Ok(mut state) = state.try_borrow_mut() {
            if let Some(app) = state.as_mut() {
                action(app);
            }
        }
    });
}

unsafe extern "system" fn key_hook(code: i32, msg: WPARAM, data: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let key = unsafe { &*(data as *const KBDLLHOOKSTRUCT) };
        with_app(|app| {
            let Some(recording) = &mut app.recording else {
                return;
            };
            let Some(pressed) = recording.pressed_keys.get_mut(key.vkCode as usize) else {
                return;
            };
            let vk = key.vkCode as u16;
            let up = matches!(msg as u32, WM_KEYUP | WM_SYSKEYUP);
            if up {
                if !std::mem::take(pressed) {
                    return;
                }
            } else {
                let modifiers = macro_settings::keyboard_modifiers();
                if app
                    .registered_hotkeys
                    .iter()
                    .any(|shortcut| shortcut.matches(vk, modifiers))
                {
                    return;
                }
                *pressed = true;
            }
            app.append(Input::Key {
                code: vk,
                extended: key.flags & LLKHF_EXTENDED != 0,
                pressed: !up,
            });
        });
    }
    unsafe { CallNextHookEx(null_mut(), code, msg, data) }
}

unsafe extern "system" fn mouse_hook(code: i32, msg: WPARAM, data: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let mouse = unsafe { &*(data as *const MSLLHOOKSTRUCT) };
        if mouse.flags & LLMHF_INJECTED == 0 {
            with_app(|app| {
                let Some(recording) = &app.recording else {
                    return;
                };
                let hovered = unsafe { WindowFromPoint(mouse.pt) };
                if unsafe { GetAncestor(hovered, GA_ROOT) } == app.hwnd {
                    return;
                }
                let action = match msg as u32 {
                    WM_MOUSEMOVE if recording.moves => MouseAction::Move,
                    WM_LBUTTONDOWN => MouseAction::Button(MouseButton::Left, true),
                    WM_LBUTTONUP => MouseAction::Button(MouseButton::Left, false),
                    WM_RBUTTONDOWN => MouseAction::Button(MouseButton::Right, true),
                    WM_RBUTTONUP => MouseAction::Button(MouseButton::Right, false),
                    WM_MBUTTONDOWN => MouseAction::Button(MouseButton::Middle, true),
                    WM_MBUTTONUP => MouseAction::Button(MouseButton::Middle, false),
                    WM_MOUSEWHEEL | WM_MOUSEHWHEEL => MouseAction::Scroll {
                        horizontal: msg as u32 == WM_MOUSEHWHEEL,
                        delta: i32::from((mouse.mouseData >> 16) as i16),
                    },
                    WM_XBUTTONDOWN | WM_XBUTTONUP => {
                        let button = match mouse.mouseData >> 16 {
                            1 => MouseButton::Side1,
                            2 => MouseButton::Side2,
                            _ => return,
                        };
                        MouseAction::Button(button, msg as u32 == WM_XBUTTONDOWN)
                    }
                    _ => return,
                };
                app.append(Input::Mouse {
                    x: mouse.pt.x,
                    y: mouse.pt.y,
                    action,
                });
            });
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, msg, data) }
}

unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match message {
        WM_CREATE => {
            let app = App::new(hwnd);
            APP.with_borrow_mut(|state| *state = Some(app));
        }
        WM_COMMAND => {
            let id = wp & 0xffff;
            let notification = wp >> 16;
            if id == EDITOR && notification == EN_CHANGE as usize {
                with_app(|app| app.update_controls());
            } else if notification == BN_CLICKED as usize && id != 0 {
                with_app(|app| app.command(id));
            }
        }
        WM_GETMINMAXINFO => unsafe {
            minimum_client_size(
                hwnd,
                &mut *(lp as *mut MINMAXINFO),
                CLIENT_WIDTH,
                CLIENT_HEIGHT,
            );
        },
        WM_SIZE if wp != SIZE_MINIMIZED as usize => with_app(|app| app.resize()),
        WM_NOTIFY if wp == TABS => {
            let notification = unsafe { &*(lp as *const NMHDR) };
            if notification.code == TCN_SELCHANGE {
                with_app(|app| {
                    let tab = if unsafe { SendMessageW(app.tab_control, TCM_GETCURSEL, 0, 0) }
                        == Tab::Clicker as isize
                    {
                        Tab::Clicker
                    } else {
                        Tab::Script
                    };
                    app.select_tab(tab);
                });
            }
        }
        WM_HOTKEY if wp >= MACRO_HOTKEY_BASE => with_app(|app| app.trigger_hotkey(wp)),
        WM_HOTKEY if wp >= AUTO_RUN_BASE => with_app(|app| app.auto_run(wp)),
        interval_clicker::LANGUAGE_CHANGED if wp < 2 => with_app(|app| app.save_language(wp)),
        WM_TIMER if wp == TIMER => with_app(|app| {
            if app.recording.is_some() {
                app.refresh_recording();
            } else {
                app.tick();
            }
        }),
        WM_APP => with_app(|app| {
            if app.recording.is_some() {
                app.stop(["Aufnahmelimit erreicht.", "Recording limit reached."]);
            }
        }),
        WM_DESTROY => unsafe {
            with_app(|app| {
                app.stop(["Gestoppt.", "Stopped."]);
                for &key in &app.registered_hotkeys {
                    key.unregister(hwnd);
                }
                for &key in &app.registered_keys {
                    macro_settings::unregister_binding(hwnd, key);
                }
            });
            KillTimer(hwnd, TIMER);
            PostQuitMessage(0);
        },
        _ => return unsafe { DefWindowProcW(hwnd, message, wp, lp) },
    }
    0
}

pub fn run(script: Option<PathBuf>, play_on_open: bool, tab: Tab) {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
        LoadLibraryExW(
            wide("Msftedit.dll").as_ptr(),
            null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_TAB_CLASSES,
        });
        let instance = GetModuleHandleW(null());
        let title = wide("AutoClicker NG");
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: title.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_BTNFACE + 1) as _,
            ..core::mem::zeroed()
        };
        let style = WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN;
        let dpi = GetDpiForSystem().max(96) as i32;
        let mut rect = RECT {
            right: CLIENT_WIDTH * dpi / 96,
            bottom: CLIENT_HEIGHT * dpi / 96,
            ..Default::default()
        };
        AdjustWindowRectExForDpi(&mut rect, style, 0, 0, dpi as u32);
        let hwnd = if RegisterClassW(&class) == 0 {
            null_mut()
        } else {
            CreateWindowExW(
                0,
                title.as_ptr(),
                title.as_ptr(),
                style,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                rect.right - rect.left,
                rect.bottom - rect.top,
                null_mut(),
                null_mut(),
                instance,
                null(),
            )
        };
        if hwnd.is_null() {
            MessageBoxW(
                null_mut(),
                wide("Fenster konnte nicht geöffnet werden.\nCould not open the window.").as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
            return;
        }
        with_app(|app| app.select_tab(tab));
        ShowWindow(
            hwnd,
            if play_on_open {
                SW_SHOWNOACTIVATE
            } else {
                SW_SHOW
            },
        );
        if let Some(path) = script {
            with_app(|app| {
                if play_on_open {
                    app.open_associated(&path);
                } else {
                    app.open_script(&path);
                }
            });
        }
        let mut message = MSG::default();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            if message.message == WM_KEYDOWN
                && message.wParam == VK_TAB as usize
                && GetKeyState(VK_CONTROL as i32) < 0
            {
                with_app(|app| {
                    let current = SendMessageW(app.tab_control, TCM_GETCURSEL, 0, 0);
                    app.select_tab(if current == Tab::Script as isize {
                        Tab::Clicker
                    } else {
                        Tab::Script
                    });
                    SetFocus(app.tab_control);
                });
                continue;
            }
            if message.message == WM_KEYDOWN
                && message.wParam == usize::from(b'A')
                && GetKeyState(VK_CONTROL as i32) < 0
                && GetKeyState(VK_MENU as i32) >= 0
                && GetDlgCtrlID(message.hwnd) == EDITOR as i32
            {
                SendMessageW(message.hwnd, EM_SETSEL, 0, -1);
                continue;
            }
            if IsDialogMessageW(hwnd, &message) == 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
}
