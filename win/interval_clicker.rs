// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::duration_text::Delay;
use crate::window_layout::{child_origin, children};
use crate::windows_input::{click_inputs, send_clicks};
use std::cell::RefCell;
use std::mem::zeroed;
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::{COLOR_BTNFACE, DEFAULT_GUI_FONT, GetStockObject},
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

const START: usize = 1;
const STOP: usize = 2;
const LANGUAGE: usize = 3;
const CLICK_KEY: usize = 4;
const CLICK_MODE: usize = 5;
const ENDLESS: usize = 6;
pub(crate) const PANEL_WIDTH: i32 = 466;
pub(crate) const PANEL_HEIGHT: i32 = 407;
pub(crate) const LANGUAGE_CHANGED: u32 = WM_APP + 1;

type Translation = [&'static str; 2];
const READY: Translation = ["Bereit", "Ready"];
const STOPPED: Translation = ["Gestoppt.", "Stopped."];
const BUTTON_NAMES: [Translation; 3] =
    [["Links", "Left"], ["Rechts", "Right"], ["Mitte", "Middle"]];
const CLICK_NAMES: [Translation; 2] = [["Einfach", "Single"], ["Doppelt", "Double"]];
const CLICK_HOTKEY: usize = 10;
const REPLACEMENT_CLICK_HOTKEY: usize = 12;
const CAPTURE_HOTKEY: usize = 11;
const CLICK_TIMER: usize = 1;
const RELEASE_TIMER: usize = 2;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

struct App {
    interval: HWND,
    button: HWND,
    kind: HWND,
    count: HWND,
    endless: HWND,
    fixed: HWND,
    x: HWND,
    y: HWND,
    start: HWND,
    stop: HWND,
    status: HWND,
    language_selector: HWND,
    key_selector: HWND,
    mode_selector: HWND,
    hotkey: Option<(usize, VIRTUAL_KEY)>,
    language: usize,
    message: Translation,
    captions: [(HWND, Translation); 10],
    controls: Vec<(HWND, POINT)>,
    run: Option<ClickRun>,
}

struct ClickRun {
    position: Option<(i32, i32)>,
    remaining: Option<u32>,
    inputs: Vec<INPUT>,
    held_key: Option<VIRTUAL_KEY>,
}

#[derive(Clone, Copy)]
enum Trigger {
    StartButton,
    HotkeyToggle,
    HeldKey(VIRTUAL_KEY),
}

fn click_keys() -> impl Iterator<Item = VIRTUAL_KEY> {
    std::iter::once(0)
        .chain((VK_F1..=VK_F11).filter(|&key| key != VK_F7))
        .chain(0x41..=0x5a)
        .chain(0x30..=0x39)
}

fn click_key_index(key: VIRTUAL_KEY) -> usize {
    click_keys().position(|item| item == key).unwrap_or(0)
}

fn click_key_name(key: VIRTUAL_KEY, language: usize) -> String {
    match key {
        0 => ["Aus", "Off"][language].to_owned(),
        VK_F1..=VK_F11 => format!("F{}", key - VK_F1 + 1),
        _ => char::from(key as u8).to_string(),
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn label(hwnd: HWND, text: &str) {
    unsafe { SetWindowTextW(hwnd, wide(text).as_ptr()) };
}

fn value(hwnd: HWND) -> String {
    let mut buffer = vec![0; unsafe { GetWindowTextLengthW(hwnd) } as usize + 1];
    let length = unsafe { GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };
    String::from_utf16_lossy(&buffer[..length as usize])
}

struct Layout {
    parent: HWND,
    scale: u32,
}

impl Layout {
    fn control(&self, class: &str, text: &str, styles: u32, id: usize, rect: [i32; 4]) -> HWND {
        let [x, y, width, height] = rect.map(|v| v * self.scale as i32 / 96);
        unsafe {
            let hwnd = CreateWindowExW(
                if class == "EDIT" { WS_EX_CLIENTEDGE } else { 0 },
                wide(class).as_ptr(),
                wide(text).as_ptr(),
                WS_CHILD | WS_VISIBLE | styles,
                x,
                y,
                width,
                height,
                self.parent,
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

    fn caption(&self, text: &str, x: i32, y: i32, width: i32) -> HWND {
        self.control("STATIC", text, 0, 0, [x, y, width, 23])
    }

    fn field(&self, text: &str, x: i32, y: i32, width: i32) -> HWND {
        self.control(
            "EDIT",
            text,
            WS_TABSTOP | ES_AUTOHSCROLL as u32,
            0,
            [x, y, width, 25],
        )
    }

    fn combo(&self, id: usize, x: i32, y: i32, width: i32) -> HWND {
        let hwnd = self.control(
            "COMBOBOX",
            "",
            WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32,
            id,
            [x, y, width, 140],
        );
        hwnd
    }
}

impl App {
    fn new(parent: HWND, language: usize) -> Self {
        let ui = Layout {
            parent,
            scale: unsafe { GetDpiForWindow(parent) }.max(96),
        };
        let interval_caption = ui.caption("", 20, 23, 194);
        let count_caption = ui.caption("", 226, 23, 230);
        let interval = ui.field("100", 20, 45, 190);
        let count = ui.field("1", 226, 45, 120);
        let endless = ui.control(
            "BUTTON",
            "",
            WS_TABSTOP | BS_AUTOCHECKBOX as u32,
            ENDLESS,
            [356, 45, 90, 25],
        );
        unsafe { SendMessageW(endless, BM_SETCHECK, 1, 0) };
        let button_caption = ui.caption("", 20, 89, 190);
        let kind_caption = ui.caption("", 226, 89, 220);
        let button = ui.combo(0, 20, 110, 190);
        let kind = ui.combo(0, 226, 110, 220);

        let fixed = ui.control(
            "BUTTON",
            "Feste Klickposition",
            WS_TABSTOP | BS_AUTOCHECKBOX as u32,
            0,
            [20, 155, 425, 25],
        );
        ui.caption("X", 20, 194, 15);
        ui.caption("Y", 117, 194, 15);
        let x = ui.field("0", 38, 190, 65);
        let y = ui.field("0", 135, 190, 65);
        let capture_caption = ui.caption("", 218, 194, 228);

        let key_caption = ui.caption("", 20, 237, 190);
        let mode_caption = ui.caption("", 226, 237, 220);
        let key_selector = ui.combo(CLICK_KEY, 20, 258, 190);
        let mode_selector = ui.combo(CLICK_MODE, 226, 258, 220);
        let start = ui.control("BUTTON", "Start", WS_TABSTOP, START, [20, 305, 190, 34]);
        let stop = ui.control("BUTTON", "Stopp", WS_TABSTOP, STOP, [226, 305, 220, 34]);
        let language_selector = ui.combo(LANGUAGE, 316, 354, 130);
        set_combo_items(language_selector, ["Deutsch", "English"]);
        let status = ui.control("STATIC", "", 0, 0, [20, 354, 285, 43]);
        unsafe { EnableWindow(stop, 0) };
        let mut app = Self {
            interval,
            button,
            kind,
            count,
            endless,
            fixed,
            x,
            y,
            start,
            stop,
            status,
            language_selector,
            key_selector,
            mode_selector,
            hotkey: None,
            language: 0,
            message: READY,
            captions: [
                (
                    interval_caption,
                    ["Klickintervall (ms)", "Click interval (ms)"],
                ),
                (
                    count_caption,
                    [
                        "Wiederholungen (0 = unbegrenzt)",
                        "Repetitions (0 = unlimited)",
                    ],
                ),
                (endless, ["Endlos", "Endless"]),
                (button_caption, ["Maustaste", "Mouse button"]),
                (kind_caption, ["Klickart", "Click type"]),
                (fixed, ["Feste Klickposition", "Fixed click position"]),
                (
                    capture_caption,
                    [
                        "Mausposition mit F7 übernehmen",
                        "Press F7 to capture cursor position",
                    ],
                ),
                (stop, ["Stopp", "Stop"]),
                (key_caption, ["Globale Klicktaste", "Global click key"]),
                (mode_caption, ["Tastenmodus", "Key mode"]),
            ],
            controls: children(parent)
                .map(|child| (child, child_origin(parent, child)))
                .collect(),
            run: None,
        };
        app.set_language(language);
        app.update_controls();
        unsafe { SendMessageW(app.key_selector, CB_SETCURSEL, click_key_index(VK_F6), 0) };
        app.change_hotkey(parent);
        app
    }

    fn set_language(&mut self, language: usize) {
        self.language = language;
        unsafe { SendMessageW(self.language_selector, CB_SETCURSEL, language, 0) };
        for (hwnd, text) in self.captions {
            label(hwnd, text[self.language]);
        }
        set_combo_items(self.button, BUTTON_NAMES.map(|text| text[self.language]));
        set_combo_items(self.kind, CLICK_NAMES.map(|text| text[self.language]));
        set_combo_items(
            self.key_selector,
            click_keys().map(|key| click_key_name(key, self.language)),
        );
        set_combo_items(
            self.mode_selector,
            [["Halten", "Hold"], ["Umschalten", "Toggle"]].map(|text| text[self.language]),
        );
        label(self.status, self.message[self.language]);
    }

    fn report(&mut self, message: Translation) {
        self.message = message;
        label(self.status, message[self.language]);
    }

    fn change_hotkey(&mut self, hwnd: HWND) {
        let selection =
            unsafe { SendMessageW(self.key_selector, CB_GETCURSEL, 0, 0) }.max(0) as usize;
        let key = click_keys().nth(selection).unwrap_or(0);
        let previous_key = self.hotkey.map_or(0, |(_, key)| key);
        if key == previous_key {
            return;
        }

        let next_id = match self.hotkey {
            Some((CLICK_HOTKEY, _)) => REPLACEMENT_CLICK_HOTKEY,
            _ => CLICK_HOTKEY,
        };
        if key != 0
            && unsafe { RegisterHotKey(hwnd, next_id as i32, MOD_NOREPEAT, u32::from(key)) } == 0
        {
            unsafe {
                SendMessageW(
                    self.key_selector,
                    CB_SETCURSEL,
                    click_key_index(previous_key),
                    0,
                )
            };
            self.report([
                "Die gewählte Klicktaste ist belegt.",
                "The selected click key is already in use.",
            ]);
            return;
        }
        if let Some((id, _)) = self.hotkey {
            unsafe { UnregisterHotKey(hwnd, id as i32) };
        }
        self.hotkey = (key != 0).then_some((next_id, key));
        self.report(READY);
    }

    fn trigger_hotkey(&mut self, hwnd: HWND, key: VIRTUAL_KEY) {
        if unsafe { SendMessageW(self.mode_selector, CB_GETCURSEL, 0, 0) } == 1 {
            if self.run.is_some() {
                self.stop(hwnd, STOPPED);
            } else {
                self.start(hwnd, Trigger::HotkeyToggle);
            }
        } else {
            if self.run.is_some() {
                self.stop(hwnd, STOPPED);
            }
            self.start(hwnd, Trigger::HeldKey(key));
        }
    }

    fn check_release(&mut self, hwnd: HWND) {
        if let Some(key) = self.run.as_ref().and_then(|run| run.held_key)
            && unsafe { GetAsyncKeyState(i32::from(key)) } >= 0
        {
            self.stop(hwnd, STOPPED);
        }
    }

    fn settings(&self) -> Result<(u32, ClickRun), Translation> {
        let interval = Delay::parse(&value(self.interval))
            .map(|delay| delay.milliseconds)
            .filter(|value| (10..=2_147_483_647).contains(value))
            .ok_or([
                "Intervall eingeben (10 bis 2.147.483.647 ms).",
                "Enter an interval from 10 to 2,147,483,647 ms.",
            ])?;
        let count = if self.endless_enabled() {
            0
        } else {
            value(self.count).trim().parse::<u32>().map_err(|_| {
                [
                    "Eine gültige Anzahl Wiederholungen eingeben.",
                    "Enter a valid number of repetitions.",
                ]
            })?
        };
        let position = if unsafe { SendMessageW(self.fixed, BM_GETCHECK, 0, 0) } == 1 {
            let x = value(self.x).trim().parse().map_err(|_| {
                [
                    "Eine gültige X-Koordinate eingeben.",
                    "Enter a valid X coordinate.",
                ]
            })?;
            let y = value(self.y).trim().parse().map_err(|_| {
                [
                    "Eine gültige Y-Koordinate eingeben.",
                    "Enter a valid Y coordinate.",
                ]
            })?;
            Some((x, y))
        } else {
            None
        };
        let (down, up) = match unsafe { SendMessageW(self.button, CB_GETCURSEL, 0, 0) } {
            1 => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
            2 => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
            _ => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
        };
        let pairs = if unsafe { SendMessageW(self.kind, CB_GETCURSEL, 0, 0) } == 1 {
            2
        } else {
            1
        };
        let inputs = click_inputs(down, up, pairs);
        Ok((
            interval,
            ClickRun {
                position,
                remaining: (count != 0).then_some(count),
                inputs,
                held_key: None,
            },
        ))
    }

    fn start(&mut self, hwnd: HWND, trigger: Trigger) {
        if self.run.is_some() {
            return;
        }
        let (interval, mut run) = match self.settings() {
            Ok(settings) => settings,
            Err(error) => return self.report(error),
        };
        if unsafe { SetTimer(hwnd, CLICK_TIMER, interval, None) } == 0 {
            return self.report([
                "Der Klicktimer konnte nicht gestartet werden.",
                "Could not start the click timer.",
            ]);
        }
        if let Trigger::HeldKey(key) = trigger {
            if unsafe { SetTimer(hwnd, RELEASE_TIMER, 10, None) } == 0 {
                unsafe { KillTimer(hwnd, CLICK_TIMER) };
                return self.report([
                    "Die Taste konnte nicht überwacht werden.",
                    "Could not track the click key.",
                ]);
            }
            run.held_key = Some(key);
        }
        self.run = Some(run);
        self.update_controls();
        self.report(match trigger {
            Trigger::HeldKey(_) => [
                "Läuft. Zum Stoppen Taste loslassen.",
                "Running. Release the key to stop.",
            ],
            Trigger::HotkeyToggle => [
                "Läuft. Zum Stoppen Klicktaste drücken.",
                "Running. Press the click key to stop.",
            ],
            Trigger::StartButton => [
                "Läuft. Zum Anhalten Stopp drücken.",
                "Running. Press Stop to end.",
            ],
        });
        if !matches!(trigger, Trigger::StartButton) {
            self.tick(hwnd);
            self.check_release(hwnd);
        }
    }

    fn endless_enabled(&self) -> bool {
        unsafe { SendMessageW(self.endless, BM_GETCHECK, 0, 0) == 1 }
    }

    fn center_controls(&self, hwnd: HWND) {
        unsafe {
            let mut client = RECT::default();
            GetClientRect(hwnd, &mut client);
            let dpi = GetDpiForWindow(hwnd).max(96) as i32;
            let x = (client.right - PANEL_WIDTH * dpi / 96).max(0) / 2;
            let y = (client.bottom - PANEL_HEIGHT * dpi / 96).max(0) / 2;
            for &(child, origin) in &self.controls {
                SetWindowPos(
                    child,
                    null_mut(),
                    origin.x + x,
                    origin.y + y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
    }

    fn update_controls(&self) {
        let idle = self.run.is_none();
        unsafe {
            EnableWindow(self.start, i32::from(idle));
            EnableWindow(self.stop, i32::from(!idle));
            EnableWindow(self.key_selector, i32::from(idle));
            EnableWindow(self.mode_selector, i32::from(idle));
            EnableWindow(self.endless, i32::from(idle));
            EnableWindow(self.count, i32::from(idle && !self.endless_enabled()));
        }
    }

    fn stop(&mut self, hwnd: HWND, message: Translation) {
        unsafe {
            KillTimer(hwnd, CLICK_TIMER);
            KillTimer(hwnd, RELEASE_TIMER);
        }
        self.run = None;
        self.update_controls();
        self.report(message);
    }

    fn tick(&mut self, hwnd: HWND) {
        let Some(run) = &mut self.run else { return };
        if let Some((x, y)) = run.position {
            if unsafe { SetCursorPos(x, y) } == 0 {
                return self.stop(
                    hwnd,
                    [
                        "Mausposition konnte nicht gesetzt werden.",
                        "Could not set the cursor position.",
                    ],
                );
            }
        }
        if !send_clicks(&run.inputs) {
            return self.stop(
                hwnd,
                [
                    "Windows konnte die Klickfolge nicht vollständig senden.",
                    "Windows could not send the full click sequence.",
                ],
            );
        }
        if let Some(remaining) = &mut run.remaining {
            *remaining -= 1;
            if *remaining == 0 {
                self.stop(hwnd, ["Fertig.", "Finished."]);
            }
        }
    }

    fn capture(&mut self) {
        if self.run.is_some() {
            return;
        }
        let mut point = POINT::default();
        if unsafe { GetCursorPos(&mut point) } == 0 {
            return self.report([
                "Mausposition konnte nicht gelesen werden.",
                "Could not read the cursor position.",
            ]);
        }
        label(self.x, &point.x.to_string());
        label(self.y, &point.y.to_string());
        unsafe { SendMessageW(self.fixed, BM_SETCHECK, 1, 0) };
        self.report(["Mausposition übernommen.", "Cursor position captured."]);
    }
}

fn set_combo_items<S: AsRef<str>>(hwnd: HWND, items: impl IntoIterator<Item = S>) {
    unsafe {
        let selection = SendMessageW(hwnd, CB_GETCURSEL, 0, 0).max(0) as usize;
        SendMessageW(hwnd, CB_RESETCONTENT, 0, 0);
        for item in items {
            SendMessageW(hwnd, CB_ADDSTRING, 0, wide(item.as_ref()).as_ptr() as isize);
        }
        SendMessageW(hwnd, CB_SETCURSEL, selection, 0);
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            let create = unsafe { &*(lp as *const CREATESTRUCTW) };
            let mut app = App::new(hwnd, create.lpCreateParams as usize);
            if unsafe { RegisterHotKey(hwnd, CAPTURE_HOTKEY as i32, MOD_NOREPEAT, VK_F7 as u32) }
                == 0
            {
                app.report(["F7 ist nicht verfügbar.", "F7 is unavailable."]);
            }
            APP.with_borrow_mut(|state| *state = Some(app));
        }
        WM_COMMAND | WM_TIMER | WM_HOTKEY | WM_SIZE => {
            // Updating a control can synchronously send a notification to its parent.
            APP.with(|state| {
                let Ok(mut state) = state.try_borrow_mut() else {
                    return;
                };
                let Some(app) = state.as_mut() else { return };
                match (msg, wp) {
                    (WM_COMMAND, command)
                        if command & 0xffff == LANGUAGE
                            && (command >> 16) & 0xffff == CBN_SELCHANGE as usize =>
                    unsafe {
                        let selected = SendMessageW(app.language_selector, CB_GETCURSEL, 0, 0);
                        PostMessageW(
                            GetParent(hwnd),
                            LANGUAGE_CHANGED,
                            usize::from(selected == 1),
                            0,
                        );
                    },
                    (WM_COMMAND, command)
                        if command & 0xffff == CLICK_KEY
                            && (command >> 16) & 0xffff == CBN_SELCHANGE as usize =>
                    {
                        app.change_hotkey(hwnd);
                    }
                    (WM_COMMAND, START) => app.start(hwnd, Trigger::StartButton),
                    (WM_COMMAND, STOP) => app.stop(hwnd, STOPPED),
                    (WM_COMMAND, ENDLESS) => app.update_controls(),
                    (WM_SIZE, _) => app.center_controls(hwnd),
                    (WM_HOTKEY, CAPTURE_HOTKEY) => app.capture(),
                    (WM_HOTKEY, id) => {
                        let key = (lp >> 16) as VIRTUAL_KEY;
                        if app.hotkey == Some((id, key)) {
                            app.trigger_hotkey(hwnd, key);
                        }
                    }
                    (WM_TIMER, CLICK_TIMER) => {
                        app.check_release(hwnd);
                        app.tick(hwnd);
                    }
                    (WM_TIMER, RELEASE_TIMER) => app.check_release(hwnd),
                    _ => {}
                }
            });
        }
        WM_DESTROY => unsafe {
            KillTimer(hwnd, CLICK_TIMER);
            KillTimer(hwnd, RELEASE_TIMER);
            UnregisterHotKey(hwnd, CLICK_HOTKEY as i32);
            UnregisterHotKey(hwnd, REPLACEMENT_CLICK_HOTKEY as i32);
            UnregisterHotKey(hwnd, CAPTURE_HOTKEY as i32);
            APP.with_borrow_mut(|state| *state = None);
        },
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
    0
}

pub(crate) fn set_language(language: usize) {
    APP.with_borrow_mut(|state| {
        if let Some(app) = state {
            app.set_language(language);
        }
    });
}

pub(crate) fn create_page(parent: HWND, language: usize) -> HWND {
    unsafe {
        let instance = GetModuleHandleW(null());
        let name = wide("AutoClickerNGIntervalPage");
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: name.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_BTNFACE + 1) as _,
            ..zeroed()
        };
        if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return null_mut();
        }
        let dpi = GetDpiForWindow(parent).max(96) as i32;
        CreateWindowExW(
            WS_EX_CONTROLPARENT,
            name.as_ptr(),
            null(),
            WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            0,
            0,
            PANEL_WIDTH * dpi / 96,
            PANEL_HEIGHT * dpi / 96,
            parent,
            null_mut(),
            instance,
            language as *const _,
        )
    }
}
