// SPDX-License-Identifier: AGPL-3.0-or-later

use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::MapWindowPoints,
    UI::{
        HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow},
        WindowsAndMessaging::{
            GW_CHILD, GW_HWNDNEXT, GWL_EXSTYLE, GWL_STYLE, GetWindow, GetWindowLongW,
            GetWindowRect, MINMAXINFO,
        },
    },
};

pub(crate) fn children(parent: HWND) -> impl Iterator<Item = HWND> {
    let first = unsafe { GetWindow(parent, GW_CHILD) };
    std::iter::successors((!first.is_null()).then_some(first), |&child| {
        let next = unsafe { GetWindow(child, GW_HWNDNEXT) };
        (!next.is_null()).then_some(next)
    })
}

pub(crate) fn child_origin(parent: HWND, child: HWND) -> POINT {
    unsafe {
        let mut rect = RECT::default();
        GetWindowRect(child, &mut rect);
        let mut point = POINT {
            x: rect.left,
            y: rect.top,
        };
        MapWindowPoints(std::ptr::null_mut(), parent, &mut point, 1);
        point
    }
}

pub(crate) fn minimum_client_size(hwnd: HWND, info: &mut MINMAXINFO, width: i32, height: i32) {
    unsafe {
        let dpi = GetDpiForWindow(hwnd).max(96);
        let mut rect = RECT {
            right: width * dpi as i32 / 96,
            bottom: height * dpi as i32 / 96,
            ..Default::default()
        };
        if AdjustWindowRectExForDpi(
            &mut rect,
            GetWindowLongW(hwnd, GWL_STYLE) as u32,
            0,
            GetWindowLongW(hwnd, GWL_EXSTYLE) as u32,
            dpi,
        ) != 0
        {
            info.ptMinTrackSize.x = info.ptMinTrackSize.x.max(rect.right - rect.left);
            info.ptMinTrackSize.y = info.ptMinTrackSize.y.max(rect.bottom - rect.top);
        }
    }
}
