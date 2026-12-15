// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use std::io;
use windows_sys::Win32::{
    System::Registry::*,
    UI::{
        Controls::{
            HKM_GETHOTKEY, HKM_SETHOTKEY, HOTKEYF_ALT, HOTKEYF_CONTROL, HOTKEYF_SHIFT,
            ICC_HOTKEY_CLASS, INITCOMMONCONTROLSEX, InitCommonControlsEx,
        },
        Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify},
    },
};

const SETTINGS_KEY: &str = r"Software\AutoClickerNG";
const STARTUP_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const STARTUP_VALUE: &str = "AutoClickerNG";
const EXTENSION_KEY: &str = r"Software\Classes\.acng";
const SCRIPT_CLASS: &str = "AutoClickerNG.Script";
const SCRIPT_CLASS_KEY: &str = r"Software\Classes\AutoClickerNG.Script";
const OPEN_COMMAND_KEY: &str = r"Software\Classes\AutoClickerNG.Script\shell\open\command";
const SLOTS: usize = 10;
const KEY_CHOICES: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const KEY_CONTROL: usize = 100;
const PATH_CONTROL: usize = 200;
const BROWSE_CONTROL: usize = 300;
const STARTUP: usize = 401;
const ASSOCIATE: usize = 402;
const CONFIRM: usize = 403;
const LANGUAGE: usize = 404;
const SHORTCUT_CONTROL: usize = 500;
const DEFAULT_DELAY_CONTROL: usize = 525;
const CUSTOM_SHORTCUT_FIELD: usize = 526;
const CUSTOM_SHORTCUT_ITEM: isize = 0x10000;
const WM_CHOOSE_CUSTOM_SHORTCUT: u32 = WM_APP + 2;
pub(super) const AUTO_RUN_BASE: usize = 1000;
pub(super) const MACRO_HOTKEY_BASE: usize = 2000;
pub(super) const HOTKEY_COMMANDS: [usize; 11] = [
    RECORD,
    PLAY,
    STOP,
    CLEAR,
    CURSOR_ON,
    CURSOR_OFF,
    LOOP_ON,
    LOOP_OFF,
    CLICK_LEFT,
    CLICK_RIGHT,
    CLICK_DOUBLE,
];
const HOTKEY_LABELS: [Text; HOTKEY_COMMANDS.len()] = [
    ["Aufnehmen", "Record"],
    ["Abspielen", "Play"],
    ["Stopp", "Stop"],
    ["Skript leeren", "Clear Script"],
    ["Cursor aufnehmen", "Record Cursor"],
    ["Cursoraufnahme aus", "Do Not Record Cursor"],
    ["Schleife an", "Loop"],
    ["Schleife aus", "Do Not Loop"],
    ["Linksklick an Mausposition", "Left Click Current"],
    ["Rechtsklick an Mausposition", "Right Click Current"],
    ["Doppelklick an Mausposition", "Double Click Current"],
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Hotkey(u16);

pub(super) type MacroHotkeys = [Option<Hotkey>; HOTKEY_COMMANDS.len()];

impl Hotkey {
    fn from_control(value: u16) -> Option<Self> {
        (value & 0xff != 0).then_some(Self(value & 0x07ff))
    }

    fn key(self) -> u16 {
        self.0 & 0xff
    }

    fn modifiers(self) -> u32 {
        let flags = u32::from(self.0 >> 8);
        let mut modifiers = 0;
        for (flag, modifier) in [
            (HOTKEYF_ALT, MOD_ALT),
            (HOTKEYF_CONTROL, MOD_CONTROL),
            (HOTKEYF_SHIFT, MOD_SHIFT),
        ] {
            if flags & flag != 0 {
                modifiers |= modifier;
            }
        }
        modifiers
    }

    pub fn id(self) -> usize {
        MACRO_HOTKEY_BASE + usize::from(self.0)
    }

    pub fn register(self, hwnd: HWND) -> bool {
        unsafe {
            RegisterHotKey(
                hwnd,
                self.id() as i32,
                self.modifiers() | MOD_NOREPEAT,
                u32::from(self.key()),
            ) != 0
        }
    }

    pub fn unregister(self, hwnd: HWND) {
        unsafe { UnregisterHotKey(hwnd, self.id() as i32) };
    }

    pub fn matches(self, key: u16, modifiers: u32) -> bool {
        self.key() == key && self.modifiers() == modifiers
    }
}

pub(super) fn keyboard_modifiers() -> u32 {
    let mut modifiers = 0;
    for (key, modifier) in [
        (VK_MENU, MOD_ALT),
        (VK_CONTROL, MOD_CONTROL),
        (VK_SHIFT, MOD_SHIFT),
        (VK_LWIN, MOD_WIN),
        (VK_RWIN, MOD_WIN),
    ] {
        if unsafe { GetAsyncKeyState(i32::from(key)) } < 0 {
            modifiers |= modifier;
        }
    }
    modifiers
}

#[derive(Clone, Copy)]
pub(super) struct HotkeySettings {
    pub keys: MacroHotkeys,
    pub default_delay: Delay,
}

impl HotkeySettings {
    pub fn load() -> Self {
        let default_delay = Delay::from_milliseconds(100);
        let Some(value) = setting("MacroHotkeys") else {
            let mut keys = [None; HOTKEY_COMMANDS.len()];
            keys[..3].copy_from_slice(&[VK_F8, VK_F9, VK_F10].map(Hotkey::from_control));
            return Self {
                keys,
                default_delay,
            };
        };
        let (bindings, delay) = value.split_once('\n').unwrap_or((&value, ""));
        let mut fields = bindings.split(',');
        Self {
            keys: std::array::from_fn(|_| {
                fields
                    .next()
                    .and_then(|field| field.parse().ok())
                    .and_then(Hotkey::from_control)
            }),
            default_delay: Delay::parse(delay).unwrap_or(default_delay),
        }
    }

    pub fn save(self) -> io::Result<()> {
        let values = self.keys.map(|key| key.map_or(0, |key| key.0).to_string());
        write_registry(
            SETTINGS_KEY,
            "MacroHotkeys",
            &format!("{}\n{}", values.join(","), self.default_delay),
        )
    }
}

fn shortcut_name(key: Hotkey, language: usize) -> String {
    let mods = key.modifiers();
    let mut name = String::new();
    for (flag, text) in [
        (MOD_CONTROL, ["Strg+", "Ctrl+"]),
        (MOD_ALT, ["Alt+", "Alt+"]),
        (MOD_SHIFT, ["Umschalt+", "Shift+"]),
    ] {
        if mods & flag != 0 {
            name.push_str(text[language]);
        }
    }
    let base = match key.key() {
        VK_F1..=VK_F24 => format!("F{}", key.key() - VK_F1 + 1),
        0x30..=0x39 | 0x41..=0x5a => char::from(key.key() as u8).to_string(),
        vk => {
            let scan = unsafe { MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_VSC_EX) };
            let extended = if scan > 0xff { 1 << 24 } else { 0 };
            let mut title = [0; 64];
            let length = unsafe {
                GetKeyNameTextW(
                    ((scan & 0xff) << 16 | extended) as i32,
                    title.as_mut_ptr(),
                    title.len() as i32,
                )
            };
            if length > 0 {
                String::from_utf16_lossy(&title[..length as usize])
            } else {
                format!("VK_{vk:02X}")
            }
        }
    };
    name.push_str(&base);
    name
}

fn add_shortcut_choice(combo: HWND, name: &str, data: isize) {
    unsafe {
        let row = SendMessageW(combo, CB_ADDSTRING, 0, wide(name).as_ptr() as isize);
        if row >= 0 {
            SendMessageW(combo, CB_SETITEMDATA, row as usize, data);
        }
    }
}

fn selected_shortcut_data(combo: HWND) -> isize {
    unsafe {
        let row = SendMessageW(combo, CB_GETCURSEL, 0, 0);
        if row < 0 {
            0
        } else {
            SendMessageW(combo, CB_GETITEMDATA, row as usize, 0)
        }
    }
}

fn populate_shortcuts(combo: HWND, language: usize, selected: Option<Hotkey>) {
    unsafe { SendMessageW(combo, CB_RESETCONTENT, 0, 0) };
    add_shortcut_choice(combo, ["Deaktiviert", "Disabled"][language], 0);
    let common =
        (VK_F1..=VK_F24)
            .filter(|&vk| vk != VK_F12)
            .map(Hotkey)
            .chain(KEY_CHOICES.iter().map(|&vk| {
                Hotkey(((HOTKEYF_CONTROL | HOTKEYF_SHIFT) << 8) as u16 | u16::from(vk))
            }));
    for key in common {
        add_shortcut_choice(combo, &shortcut_name(key, language), key.0 as isize);
    }
    let target = selected.map_or(0, |key| key.0 as isize);
    let count = unsafe { SendMessageW(combo, CB_GETCOUNT, 0, 0) }.max(0) as usize;
    let selected_row = (0..count)
        .find(|&row| unsafe { SendMessageW(combo, CB_GETITEMDATA, row, 0) } == target)
        .unwrap_or_else(|| {
            if let Some(key) = selected {
                add_shortcut_choice(combo, &shortcut_name(key, language), target);
                count
            } else {
                0
            }
        });
    add_shortcut_choice(combo, ["Andere…", "Other…"][language], CUSTOM_SHORTCUT_ITEM);
    unsafe { SendMessageW(combo, CB_SETCURSEL, selected_row, 0) };
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Binding {
    pub key: u8,
    pub path: PathBuf,
}

#[derive(Clone, Copy)]
pub(super) struct Options {
    pub language: usize,
    pub startup: bool,
    pub associate: bool,
    pub confirm: bool,
}

impl Options {
    pub fn load() -> Self {
        Self {
            language: usize::from(setting("Language") == Some("en".to_owned())),
            startup: registry_string(STARTUP_KEY, STARTUP_VALUE).is_some(),
            associate: registry_string(EXTENSION_KEY, "").as_deref() == Some(SCRIPT_CLASS),
            confirm: setting("ConfirmAssociation").as_deref() == Some("1"),
        }
    }

    pub fn save(self, previous: Self) -> io::Result<()> {
        if self.language != previous.language {
            write_registry(SETTINGS_KEY, "Language", ["de", "en"][self.language])?;
        }
        if self.confirm != previous.confirm {
            write_registry(
                SETTINGS_KEY,
                "ConfirmAssociation",
                if self.confirm { "1" } else { "0" },
            )?;
        }
        if self.startup != previous.startup {
            if self.startup {
                write_registry(STARTUP_KEY, STARTUP_VALUE, &executable_command("")?)?;
            } else {
                remove_registry(STARTUP_KEY, STARTUP_VALUE)?;
            }
        }
        if self.associate != previous.associate {
            if self.associate {
                write_registry(SCRIPT_CLASS_KEY, "", "AutoClicker NG Script")?;
                write_registry(
                    OPEN_COMMAND_KEY,
                    "",
                    &executable_command(" --run-script \"%1\"")?,
                )?;
                write_registry(EXTENSION_KEY, "", SCRIPT_CLASS)?;
            } else if registry_string(EXTENSION_KEY, "").as_deref() == Some(SCRIPT_CLASS) {
                remove_registry(EXTENSION_KEY, "")?;
            }
            unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, null(), null()) };
        }
        Ok(())
    }
}

fn executable_command(arguments: &str) -> io::Result<String> {
    let path = std::env::current_exe()?;
    let path = path
        .to_str()
        .ok_or_else(|| io::Error::other("Executable path is not Unicode"))?;
    Ok(format!("\"{path}\"{arguments}"))
}

pub(super) fn load_bindings() -> Vec<Binding> {
    let contents = setting("AutoRunKeys").unwrap_or_default();
    let mut bindings = Vec::new();
    for line in contents.lines().take(SLOTS) {
        let Some((key, path)) = line.split_once('\t') else {
            continue;
        };
        let Ok(key) = key.parse::<u8>() else { continue };
        if !path.is_empty()
            && KEY_CHOICES.contains(&key)
            && !bindings.iter().any(|binding: &Binding| binding.key == key)
        {
            bindings.push(Binding {
                key,
                path: path.into(),
            });
        }
    }
    bindings
}

pub(super) fn save_bindings(bindings: &[Binding]) -> io::Result<()> {
    use std::fmt::Write as _;
    let mut contents = String::new();
    for binding in bindings {
        let path = binding
            .path
            .to_str()
            .filter(|path| !path.contains(['\n', '\r', '\t']))
            .ok_or_else(|| io::Error::other("Unsupported script path"))?;
        let _ = writeln!(contents, "{}\t{path}", binding.key);
    }
    write_registry(SETTINGS_KEY, "AutoRunKeys", &contents)
}

pub(super) fn register_binding(hwnd: HWND, key: u8) -> bool {
    unsafe {
        RegisterHotKey(
            hwnd,
            (AUTO_RUN_BASE + key as usize) as i32,
            MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
            u32::from(key),
        ) != 0
    }
}

pub(super) fn unregister_binding(hwnd: HWND, key: u8) {
    unsafe { UnregisterHotKey(hwnd, (AUTO_RUN_BASE + key as usize) as i32) };
}

fn setting(name: &str) -> Option<String> {
    registry_string(SETTINGS_KEY, name)
}

fn registry_string(key: &str, name: &str) -> Option<String> {
    let (key, name) = (wide(key), wide(name));
    unsafe {
        let mut bytes = 0;
        if RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            &mut bytes,
        ) != ERROR_SUCCESS
            || bytes == 0
            || bytes > 1024 * 1024
        {
            return None;
        }
        let mut value = vec![0u16; (bytes as usize).div_ceil(2)];
        if RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            value.as_mut_ptr().cast(),
            &mut bytes,
        ) != ERROR_SUCCESS
        {
            return None;
        }
        let end = value.iter().position(|&unit| unit == 0)?;
        String::from_utf16(&value[..end]).ok()
    }
}

fn write_registry(key: &str, name: &str, value: &str) -> io::Result<()> {
    let value = wide(value);
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(name).as_ptr(),
            REG_SZ,
            value.as_ptr().cast(),
            (value.len() * size_of::<u16>()) as u32,
        )
    };
    if status == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status as i32))
    }
}

fn remove_registry(key: &str, name: &str) -> io::Result<()> {
    let status =
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr()) };
    if matches!(status, ERROR_SUCCESS | ERROR_FILE_NOT_FOUND) {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status as i32))
    }
}

enum Dialog {
    Options(Options),
    Hotkeys {
        language: usize,
        settings: HotkeySettings,
    },
    CustomHotkey {
        language: usize,
        key: Option<Hotkey>,
    },
    AutoRun {
        language: usize,
        bindings: Vec<Binding>,
    },
}

impl Dialog {
    fn language(&self) -> usize {
        match self {
            Self::Options(options) => options.language,
            Self::AutoRun { language, .. }
            | Self::Hotkeys { language, .. }
            | Self::CustomHotkey { language, .. } => *language,
        }
    }

    fn title(&self) -> &str {
        match self {
            Self::Options(_) => ["Optionen", "Options"][self.language()],
            Self::Hotkeys { .. } => ["Tastenkürzel", "Hot Keys"][self.language()],
            Self::CustomHotkey { .. } => {
                ["Andere Tastenkombination", "Other keyboard shortcut"][self.language()]
            }
            Self::AutoRun { .. } => ["Skriptkürzel", "Auto Run Keys"][self.language()],
        }
    }
}

#[repr(C, align(4))]
struct DialogTemplate {
    header: DLGTEMPLATE,
    menu: u16,
    class: u16,
    title: u16,
}

pub(super) fn options_dialog(parent: HWND, options: Options) -> Option<Options> {
    let mut dialog = Dialog::Options(options);
    match show_dialog(parent, &mut dialog) {
        value if value == IDOK as isize => match dialog {
            Dialog::Options(options) => Some(options),
            _ => None,
        },
        _ => None,
    }
}

pub(super) fn auto_run_dialog(
    parent: HWND,
    language: usize,
    bindings: &[Binding],
) -> Option<Vec<Binding>> {
    let mut dialog = Dialog::AutoRun {
        language,
        bindings: bindings.to_vec(),
    };
    if show_dialog(parent, &mut dialog) != IDOK as isize {
        return None;
    }
    match dialog {
        Dialog::AutoRun { bindings, .. } => Some(bindings),
        _ => None,
    }
}

pub(super) fn hotkeys_dialog(
    parent: HWND,
    language: usize,
    settings: HotkeySettings,
) -> Option<HotkeySettings> {
    let mut dialog = Dialog::Hotkeys { language, settings };
    if show_dialog(parent, &mut dialog) != IDOK as isize {
        return None;
    }
    match dialog {
        Dialog::Hotkeys { settings, .. } => Some(settings),
        _ => None,
    }
}

fn custom_hotkey_dialog(
    parent: HWND,
    language: usize,
    previous: Option<Hotkey>,
) -> Option<Option<Hotkey>> {
    let controls = INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_HOTKEY_CLASS,
    };
    if unsafe { InitCommonControlsEx(&controls) } == 0 {
        return None;
    }
    let mut dialog = Dialog::CustomHotkey {
        language,
        key: previous,
    };
    if show_dialog(parent, &mut dialog) != IDOK as isize {
        return None;
    }
    match dialog {
        Dialog::CustomHotkey { key, .. } => Some(key),
        _ => None,
    }
}

fn show_dialog(parent: HWND, dialog: &mut Dialog) -> isize {
    let template = DialogTemplate {
        header: DLGTEMPLATE {
            style: WS_POPUP | WS_CAPTION | WS_SYSMENU | DS_MODALFRAME as u32 | DS_CENTER as u32,
            ..Default::default()
        },
        menu: 0,
        class: 0,
        title: 0,
    };
    unsafe {
        DialogBoxIndirectParamW(
            GetModuleHandleW(null()),
            &template.header,
            parent,
            Some(dialog_proc),
            dialog as *mut Dialog as LPARAM,
        )
    }
}

unsafe extern "system" fn dialog_proc(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> isize {
    if message == WM_INITDIALOG {
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, lp) };
        let dialog = unsafe { &*(lp as *const Dialog) };
        init_dialog(hwnd, dialog);
        return 1;
    }
    if message == WM_CLOSE {
        unsafe { EndDialog(hwnd, IDCANCEL as isize) };
        return 1;
    }
    if message != WM_COMMAND && message != WM_CHOOSE_CUSTOM_SHORTCUT {
        return 0;
    }
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut Dialog;
    if pointer.is_null() {
        return 0;
    }
    let id = wp & 0xffff;
    let notification = wp >> 16;
    let in_shortcut_rows =
        (SHORTCUT_CONTROL..SHORTCUT_CONTROL + HOTKEY_COMMANDS.len()).contains(&id);
    if message == WM_CHOOSE_CUSTOM_SHORTCUT {
        if !in_shortcut_rows {
            return 0;
        }
        let index = id - SHORTCUT_CONTROL;
        let (language, previous) = match unsafe { &*pointer } {
            Dialog::Hotkeys { language, settings } => (*language, settings.keys[index]),
            _ => return 0,
        };
        let selected = custom_hotkey_dialog(hwnd, language, previous).unwrap_or(previous);
        let combo = unsafe { GetDlgItem(hwnd, id as i32) };
        populate_shortcuts(combo, language, selected);
        if let Dialog::Hotkeys { settings, .. } = unsafe { &mut *pointer } {
            settings.keys[index] = selected;
        }
        return 1;
    }
    if notification == CBN_SELENDOK as usize && in_shortcut_rows {
        let combo = unsafe { GetDlgItem(hwnd, id as i32) };
        let data = selected_shortcut_data(combo);
        if data == CUSTOM_SHORTCUT_ITEM {
            unsafe { PostMessageW(hwnd, WM_CHOOSE_CUSTOM_SHORTCUT, id, 0) };
        } else if let Dialog::Hotkeys { settings, .. } = unsafe { &mut *pointer } {
            settings.keys[id - SHORTCUT_CONTROL] = Hotkey::from_control(data.max(0) as u16);
        }
        return 1;
    }
    if notification != BN_CLICKED as usize {
        return 0;
    }
    // Open the file dialog before borrowing the settings data across its message loop.
    if (BROWSE_CONTROL..BROWSE_CONTROL + SLOTS).contains(&id) {
        if let Some(path) = choose_script_file(hwnd, false) {
            let field = unsafe { GetDlgItem(hwnd, (PATH_CONTROL + id - BROWSE_CONTROL) as i32) };
            label(field, &path.to_string_lossy());
        }
        return 1;
    }
    let dialog = unsafe { &mut *pointer };
    match id {
        value if value == IDCANCEL as usize => unsafe { EndDialog(hwnd, IDCANCEL as isize) },
        value if value == IDOK as usize => {
            if !read_dialog(hwnd, dialog) {
                return 1;
            }
            unsafe { EndDialog(hwnd, IDOK as isize) }
        }
        _ => return 0,
    };
    1
}

fn center_dialog(hwnd: HWND, width: i32, height: i32) -> Layout {
    unsafe {
        let dpi = GetDpiForWindow(hwnd).max(96) as i32;
        let mut size = RECT {
            right: width * dpi / 96,
            bottom: height * dpi / 96,
            ..Default::default()
        };
        AdjustWindowRectExForDpi(
            &mut size,
            GetWindowLongW(hwnd, GWL_STYLE) as u32,
            0,
            GetWindowLongW(hwnd, GWL_EXSTYLE) as u32,
            dpi as u32,
        );
        let width = size.right - size.left;
        let height = size.bottom - size.top;
        let mut owner = RECT::default();
        GetWindowRect(GetWindow(hwnd, GW_OWNER), &mut owner);
        SetWindowPos(
            hwnd,
            null_mut(),
            (owner.left + owner.right - width) / 2,
            (owner.top + owner.bottom - height) / 2,
            width,
            height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        Layout(hwnd, dpi, 0)
    }
}

fn init_dialog(hwnd: HWND, dialog: &Dialog) {
    let lang = dialog.language();
    label(hwnd, dialog.title());
    let (ui, width, bottom) = match dialog {
        Dialog::Options(options) => {
            let width = 338;
            let ui = center_dialog(hwnd, width, 192);
            for (id, text, checked, y) in [
                (
                    STARTUP,
                    ["Beim Anmelden starten", "Run at Windows sign-in"],
                    options.startup,
                    15,
                ),
                (
                    ASSOCIATE,
                    [".acng-Dateien zuordnen", "Associate with .acng files"],
                    options.associate,
                    42,
                ),
                (
                    CONFIRM,
                    [
                        "Vor dem Ausführen zugeordneter Dateien fragen",
                        "Confirm before running associated files",
                    ],
                    options.confirm,
                    69,
                ),
            ] {
                let box_hwnd = ui.control(
                    "BUTTON",
                    text[lang],
                    WS_TABSTOP | BS_AUTOCHECKBOX as u32,
                    id,
                    [14, y, 310, 23],
                );
                unsafe { SendMessageW(box_hwnd, BM_SETCHECK, usize::from(checked), 0) };
            }
            ui.control(
                "STATIC",
                ["Sprache", "Language"][lang],
                0,
                0,
                [14, 108, 72, 22],
            );
            let combo = ui.control(
                "COMBOBOX",
                "",
                WS_TABSTOP | CBS_DROPDOWNLIST as u32 | WS_VSCROLL,
                LANGUAGE,
                [86, 103, 105, 120],
            );
            populate_combo(combo, ["Deutsch".to_owned(), "English".to_owned()], lang);
            (ui, width, 151)
        }
        Dialog::Hotkeys { settings, .. } => {
            let width = 324;
            let ui = center_dialog(hwnd, width, 413);
            for (index, text) in HOTKEY_LABELS.into_iter().enumerate() {
                let y = 16 + index as i32 * 29;
                ui.control("STATIC", text[lang], SS_CENTERIMAGE, 0, [16, y, 168, 22]);
                let combo = ui.control(
                    "COMBOBOX",
                    "",
                    WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32,
                    SHORTCUT_CONTROL + index,
                    [180, y, 128, 180],
                );
                populate_shortcuts(combo, lang, settings.keys[index]);
            }
            ui.control(
                "STATIC",
                ["Standardverzögerung (ms)", "Default Delay (in ms)"][lang],
                SS_CENTERIMAGE,
                0,
                [16, 339, 168, 22],
            );
            ui.control(
                "EDIT",
                &settings.default_delay.to_string(),
                WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32,
                DEFAULT_DELAY_CONTROL,
                [180, 339, 128, 22],
            );
            (ui, width, 375)
        }
        Dialog::CustomHotkey { key, .. } => {
            let width = 279;
            let ui = center_dialog(hwnd, width, 116);
            ui.control(
                "STATIC",
                ["Tastenkombination drücken", "Press a keyboard shortcut"][lang],
                0,
                0,
                [14, 14, 250, 22],
            );
            let field = ui.control(
                "msctls_hotkey32",
                "",
                WS_TABSTOP | WS_BORDER,
                CUSTOM_SHORTCUT_FIELD,
                [14, 38, 250, 23],
            );
            unsafe {
                SendMessageW(
                    field,
                    HKM_SETHOTKEY,
                    key.map_or(0, |key| usize::from(key.0)),
                    0,
                )
            };
            (ui, width, 78)
        }
        Dialog::AutoRun { bindings, .. } => {
            let width = 515;
            let ui = center_dialog(hwnd, width, 353);
            for slot in 0..SLOTS {
                let y = 16 + slot as i32 * 29;
                let binding = bindings.get(slot);
                ui.control(
                    "STATIC",
                    &format!("{}.", slot + 1),
                    0,
                    0,
                    [12, y + 4, 25, 21],
                );
                let combo = ui.control(
                    "COMBOBOX",
                    "",
                    WS_TABSTOP | CBS_DROPDOWNLIST as u32 | WS_VSCROLL,
                    KEY_CONTROL + slot,
                    [38, y, 132, 190],
                );
                let disabled = ["Deaktiviert", "Disabled"][lang].to_owned();
                let prefix = ["Strg+Umschalt", "Ctrl+Shift"][lang];
                let items = std::iter::once(disabled).chain(
                    KEY_CHOICES
                        .iter()
                        .map(|&key| format!("{prefix}+{}", char::from(key))),
                );
                let selected = binding
                    .and_then(|binding| KEY_CHOICES.iter().position(|&key| key == binding.key))
                    .map_or(0, |index| index + 1);
                populate_combo(combo, items, selected);
                ui.control(
                    "EDIT",
                    &binding.map_or_else(String::new, |binding| {
                        binding.path.to_string_lossy().into_owned()
                    }),
                    WS_TABSTOP | WS_BORDER | (ES_AUTOHSCROLL | ES_READONLY) as u32,
                    PATH_CONTROL + slot,
                    [182, y, 282, 23],
                );
                ui.control(
                    "BUTTON",
                    "…",
                    WS_TABSTOP,
                    BROWSE_CONTROL + slot,
                    [472, y, 30, 23],
                );
            }
            (ui, width, 316)
        }
    };
    ui.control(
        "BUTTON",
        "OK",
        WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
        IDOK as usize,
        [width / 2 - 84, bottom, 80, 24],
    );
    ui.control(
        "BUTTON",
        ["Abbrechen", "Cancel"][lang],
        WS_TABSTOP,
        IDCANCEL as usize,
        [width / 2 + 4, bottom, 80, 24],
    );
    unsafe { SendMessageW(hwnd, DM_SETDEFID, IDOK as usize, 0) };
}

fn populate_combo(control: HWND, items: impl IntoIterator<Item = String>, selected: usize) {
    unsafe {
        for item in items {
            SendMessageW(control, CB_ADDSTRING, 0, wide(&item).as_ptr() as isize);
        }
        SendMessageW(control, CB_SETCURSEL, selected, 0);
    }
}

fn dialog_selection(hwnd: HWND, id: usize) -> usize {
    unsafe { SendMessageW(GetDlgItem(hwnd, id as i32), CB_GETCURSEL, 0, 0).max(0) as usize }
}

fn read_dialog(hwnd: HWND, dialog: &mut Dialog) -> bool {
    let lang = dialog.language();
    match dialog {
        Dialog::Options(options) => {
            let checked =
                |id| unsafe { SendMessageW(GetDlgItem(hwnd, id as i32), BM_GETCHECK, 0, 0) == 1 };
            *options = Options {
                language: dialog_selection(hwnd, LANGUAGE).min(1),
                startup: checked(STARTUP),
                associate: checked(ASSOCIATE),
                confirm: checked(CONFIRM),
            };
            true
        }
        Dialog::Hotkeys { settings, .. } => {
            let selected: MacroHotkeys = std::array::from_fn(|index| {
                let field = unsafe { GetDlgItem(hwnd, (SHORTCUT_CONTROL + index) as i32) };
                let data = selected_shortcut_data(field);
                if data == CUSTOM_SHORTCUT_ITEM {
                    settings.keys[index]
                } else {
                    Hotkey::from_control(data.max(0) as u16)
                }
            });
            if selected
                .iter()
                .enumerate()
                .any(|(index, key)| key.is_some() && selected[..index].contains(key))
            {
                hotkey_error(
                    hwnd,
                    lang,
                    [
                        "Jedes Tastenkürzel darf nur einmal belegt sein.",
                        "Each shortcut can only be assigned once.",
                    ][lang],
                );
                return false;
            }
            let delay_field = unsafe { GetDlgItem(hwnd, DEFAULT_DELAY_CONTROL as i32) };
            let Some(default_delay) = Delay::parse(&read_text(delay_field)) else {
                hotkey_error(
                    hwnd,
                    lang,
                    [
                        "Gültige Standardverzögerung eingeben.",
                        "Enter a valid default delay.",
                    ][lang],
                );
                return false;
            };
            *settings = HotkeySettings {
                keys: selected,
                default_delay,
            };
            true
        }
        Dialog::CustomHotkey { key, .. } => {
            let field = unsafe { GetDlgItem(hwnd, CUSTOM_SHORTCUT_FIELD as i32) };
            *key = Hotkey::from_control(unsafe { SendMessageW(field, HKM_GETHOTKEY, 0, 0) } as u16);
            true
        }
        Dialog::AutoRun { bindings, .. } => {
            let mut configured = Vec::new();
            for slot in 0..SLOTS {
                let Some(index) = dialog_selection(hwnd, KEY_CONTROL + slot).checked_sub(1) else {
                    continue;
                };
                let Some(&key) = KEY_CHOICES.get(index) else {
                    continue;
                };
                let path = read_text(unsafe { GetDlgItem(hwnd, (PATH_CONTROL + slot) as i32) });
                if !std::path::Path::new(&path).is_file() {
                    let info = format!(
                        "{} {}",
                        ["Skriptdatei fehlt in Zeile", "Missing script file in row"][lang],
                        slot + 1
                    );
                    show_error(hwnd, lang, &info);
                    return false;
                }
                if configured
                    .iter()
                    .any(|binding: &Binding| binding.key == key)
                {
                    let info = format!(
                        "{} {}",
                        [
                            "Tastenkürzel doppelt belegt in Zeile",
                            "Duplicate shortcut in row"
                        ][lang],
                        slot + 1
                    );
                    show_error(hwnd, lang, &info);
                    return false;
                }
                configured.push(Binding {
                    key,
                    path: path.into(),
                });
            }
            *bindings = configured;
            true
        }
    }
}

fn hotkey_error(hwnd: HWND, lang: usize, message: &str) {
    unsafe {
        MessageBoxW(
            hwnd,
            wide(message).as_ptr(),
            wide(["Tastenkürzel", "Hot Keys"][lang]).as_ptr(),
            MB_OK | MB_ICONWARNING,
        )
    };
}

fn show_error(hwnd: HWND, lang: usize, message: &str) {
    unsafe {
        MessageBoxW(
            hwnd,
            wide(message).as_ptr(),
            wide(["Skriptkürzel", "Auto Run Keys"][lang]).as_ptr(),
            MB_OK | MB_ICONWARNING,
        )
    };
}
