// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use std::ffi::c_void;
use crate::release_ui::Check;
use windows_sys::Win32::UI::Controls::{EM_GETFIRSTVISIBLELINE, EM_GETLINECOUNT, EM_LINEFROMCHAR, EM_LINEINDEX, EM_LINESCROLL};
use windows_sys::Win32::UI::WindowsAndMessaging::{ES_MULTILINE, ES_READONLY, ES_AUTOVSCROLL, GetScrollInfo, SB_VERT, SCROLLINFO, SIF_ALL, WS_VSCROLL};
use super::{
    AdjustWindowRectExForDpi, App, BCM_SETSHIELD, BS_DEFPUSHBUTTON, BS_PUSHBUTTON, COLOR_BTNFACE,
    CreateWindowExW, DC_HASDEFID, DLGC_WANTMESSAGE, DM_GETDEFID, DT_CALCRECT, DT_EDITCONTROL, DT_NOPREFIX, DT_WORDBREAK,
    DefSubclassProc, DefWindowProcW, DeleteObject, DestroyIcon, DestroyWindow, DispatchMessageW, DrawFocusRect,
    DrawTextW, EM_SETSEL, ES_AUTOHSCROLL, EnableWindow, GWLP_USERDATA, GetClientRect, GetDC, GetDlgCtrlID,
    GetFocus, GetMessageW, GetMonitorInfoW, GetParent, GetSysColorBrush, GetTextExtentPoint32W,
    GetWindowLongPtrW, GetWindowRect, HDC, HFONT, HWND, ICON_BIG, IDCANCEL, IDC_ARROW, IDC_HAND, IDOK,
    ID_MODAL_LINK, ID_PROMPT_EDIT, IMAGE_ICON, InvalidateRect, IsDialogMessageW, LPARAM, LRESULT,
    LR_DEFAULTCOLOR, LR_DEFAULTSIZE, LR_SHARED, LoadCursorW, LoadImageW, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    MONITOR_DEFAULTTOPRIMARY, MSG, MonitorFromPoint, MonitorFromWindow, POINT, PostQuitMessage,
    RECT, RegisterClassW, ReleaseDC, SIZE, SS_CENTER, SS_EDITCONTROL, SS_ENDELLIPSIS, SS_ICON, SS_LEFTNOWORDWRAP,
    SS_NOPREFIX, SS_NOTIFY, STM_SETICON, SW_SHOW, SW_SHOWNORMAL, SelectObject, SendMessageW, SetBkMode, SetCursor, SetFocus,
    SetForegroundWindow, SetTextColor, SetWindowLongPtrW, SetWindowSubclass, ShowWindow, Text,
    TRANSPARENT, TranslateMessage, VK_RETURN, WM_CLOSE, WM_COMMAND, WM_CTLCOLORSTATIC, WM_GETDLGCODE, WM_KEYDOWN,
    WM_KILLFOCUS, WM_PAINT, WM_SETCURSOR, WM_SETFOCUS, WM_SETICON, WNDCLASSW, WPARAM, WS_BORDER, WS_CAPTION,
    WS_EX_CLIENTEDGE, WS_EX_DLGMODALFRAME, WS_POPUP, WS_SYSMENU, WS_TABSTOP, accent_color, bold_font, child,
    dark_brush, dark_colors, get_text, hinstance, is_dark_theme, scale, set_bounds, set_control_theme, text_width,
    theme_window, wide,
};

const SS_CENTERIMAGE: u32 = 0x0200;

struct Prompt {
    edit: HWND,
    result: Option<String>,
    done: bool,
}

unsafe extern "system" fn prompt_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if let Some(result) = dark_colors(hwnd, msg, wparam) {
            return result;
        }
        let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Prompt;
        if p.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        match msg {
            WM_COMMAND => {
                // Enter and Esc arrive here as IDOK and IDCANCEL through IsDialogMessageW.
                match (wparam & 0xFFFF) as i32 {
                    IDOK => {
                        (*p).result = Some(get_text((*p).edit));
                        (*p).done = true;
                    }
                    IDCANCEL => (*p).done = true,
                    _ => {}
                }
                0
            }
            WM_CLOSE => {
                (*p).done = true;
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

pub(super) unsafe fn ask_name(owner: HWND, app: &App, initial: &str) -> Option<String> {
    let tx = app.lang.text();
    let d = app.dpi;
    let (m, line, gap, btn_h, btn_w) = (scale(12, d), scale(22, d), scale(8, d), scale(26, d), scale(96, d));
    let cw = scale(380, d);
    let ch = m + line + scale(4, d) + line + scale(12, d) + btn_h + m;
    unsafe {
        let class_name = wide("BemptyPrompt");
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(prompt_proc);
        wc.hInstance = hinstance();
        wc.hCursor = LoadCursorW(std::ptr::null_mut(), IDC_ARROW);
        wc.hbrBackground = (COLOR_BTNFACE + 1) as usize as *mut c_void;
        wc.lpszClassName = class_name.as_ptr();
        RegisterClassW(&wc); // fails harmlessly when the class already exists

        let style = WS_POPUP | WS_CAPTION | WS_SYSMENU;
        let mut rc = RECT { left: 0, top: 0, right: cw, bottom: ch };
        AdjustWindowRectExForDpi(&mut rc, style, 0, WS_EX_DLGMODALFRAME, d as u32);
        let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
        let (x, y) = place_over(owner, w, h);

        let title = wide(tx.prompt_title);
        let dlg = CreateWindowExW(WS_EX_DLGMODALFRAME, class_name.as_ptr(), title.as_ptr(), style, x, y, w, h, owner, std::ptr::null_mut(), hinstance(), std::ptr::null());
        if dlg.is_null() {
            return None;
        }
        let f = app.font;
        let label = child(dlg, "STATIC", tx.prompt_label, SS_LEFTNOWORDWRAP | SS_ENDELLIPSIS, 0, 0, f);
        let edit = child(dlg, "EDIT", initial, WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL, if is_dark_theme() { 0 } else { WS_EX_CLIENTEDGE }, ID_PROMPT_EDIT, f);
        let ok = child(dlg, "BUTTON", tx.prompt_ok, WS_TABSTOP | BS_DEFPUSHBUTTON, 0, IDOK, f);
        let cancel = child(dlg, "BUTTON", tx.cancel, WS_TABSTOP | BS_PUSHBUTTON, 0, IDCANCEL, f);
        set_bounds(label, m, m, cw - 2 * m, line);
        set_bounds(edit, m, m + line + scale(4, d), cw - 2 * m, line);
        let by = ch - m - btn_h;
        set_bounds(ok, cw - m - 2 * btn_w - gap, by, btn_w, btn_h);
        set_bounds(cancel, cw - m - btn_w, by, btn_w, btn_h);
        if is_dark_theme() {
            theme_window(dlg, true);
            set_control_theme(edit, Some("DarkMode_CFD"));
            for h in [ok, cancel] {
                set_control_theme(h, Some("DarkMode_Explorer"));
            }
        }

        let state = Box::into_raw(Box::new(Prompt { edit, result: None, done: false }));
        SetWindowLongPtrW(dlg, GWLP_USERDATA, state as isize);
        SendMessageW(edit, EM_SETSEL, 0, -1);
        EnableWindow(owner, 0);
        ShowWindow(dlg, SW_SHOW);
        SetFocus(edit);

        let mut msg = std::mem::zeroed::<MSG>();
        while !(*state).done {
            if GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) <= 0 {
                // hand WM_QUIT back to the main loop
                PostQuitMessage(msg.wParam as i32);
                break;
            }
            if IsDialogMessageW(dlg, &mut msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        // re-enable the owner first, so it gets the activation back
        EnableWindow(owner, 1);
        SetWindowLongPtrW(dlg, GWLP_USERDATA, 0);
        DestroyWindow(dlg);
        let state = Box::from_raw(state);
        state.result.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    }
}

#[derive(Default)]
pub(super) struct ModalExtras<'a> {
    pub(super) card: bool,
    pub(super) warning: Option<&'a str>,
    pub(super) links: &'a [(usize, &'a str, &'a str)],
    pub(super) link_text: Option<&'static Text>,
    pub(super) default: i32,
    pub(super) shield: i32,
    pub(super) wait: Option<&'a Check>,
}

struct Modal<'a> {
    rows: &'a [String],
    extras: &'a ModalExtras<'a>,
    captions: &'a [(i32, &'a str)],
    owned_font: HFONT,
    bold: HFONT,
    icon: super::HICON,
    choice: i32,
    done: bool,
    default: i32,
    saved_focus: i32,
    buttons: Vec<i32>,
    // the link controls and their addresses, in the order of the control ids from ID_MODAL_LINK on
    links: Vec<(HWND, String)>,
    link_context: Option<(&'static Text, i32, HFONT)>,
}

fn link_color() -> u32 {
    match accent_color(is_dark_theme()) {
        Some([r, g, b]) => r as u32 | (g as u32) << 8 | (b as u32) << 16,
        None if is_dark_theme() => 0x00FFC24C,
        None => 0x00C06700,
    }
}

unsafe extern "system" fn link_proc(h: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
    unsafe {
        let enter = |m: *const MSG| !m.is_null() && (*m).message == WM_KEYDOWN && (*m).wParam == VK_RETURN as WPARAM;
        match msg {
            WM_GETDLGCODE if enter(lparam as *const MSG) => DLGC_WANTMESSAGE as LRESULT,
            WM_KEYDOWN if wparam == VK_RETURN as WPARAM => {
                SendMessageW(GetParent(h), WM_COMMAND, GetDlgCtrlID(h) as WPARAM, h as LPARAM);
                0
            }
            WM_SETFOCUS | WM_KILLFOCUS => {
                InvalidateRect(h, std::ptr::null(), 1);
                DefSubclassProc(h, msg, wparam, lparam)
            }
            WM_PAINT => {
                let result = DefSubclassProc(h, msg, wparam, lparam);
                if GetFocus() == h {
                    let mut rc: RECT = std::mem::zeroed();
                    GetClientRect(h, &mut rc);
                    let dc = GetDC(h);
                    DrawFocusRect(dc, &rc);
                    ReleaseDC(h, dc);
                }
                result
            }
            _ => DefSubclassProc(h, msg, wparam, lparam),
        }
    }
}

pub(super) unsafe fn open_web_link(owner: HWND, address: &str) -> bool {
    use windows_sys::Win32::UI::Shell::{
        AssocQueryStringW, ShellExecuteExW, ASSOCF_IS_PROTOCOL, ASSOCSTR_EXECUTABLE, SEE_MASK_FLAG_NO_UI, SHELLEXECUTEINFOW,
    };

    let protocol = wide("https");
    let verb = wide("open");
    let mut length = 0;
    unsafe {
        if AssocQueryStringW(ASSOCF_IS_PROTOCOL, ASSOCSTR_EXECUTABLE, protocol.as_ptr(), verb.as_ptr(), std::ptr::null_mut(), &mut length) < 0 || length <= 1 {
            return false;
        }
        let url = wide(address);
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_FLAG_NO_UI;
        info.hwnd = owner;
        info.lpVerb = verb.as_ptr();
        info.lpFile = url.as_ptr();
        info.nShow = SW_SHOWNORMAL;
        ShellExecuteExW(&mut info) != 0
    }
}

unsafe extern "system" fn modal_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Modal;
        let is_link = |h: HWND| !p.is_null() && (&(*p).links).iter().any(|(l, _)| *l == h);
        if msg == WM_CTLCOLORSTATIC && is_link(lparam as HWND) {
            let hdc = wparam as HDC;
            SetTextColor(hdc, link_color());
            SetBkMode(hdc, TRANSPARENT as i32);
            return if is_dark_theme() { dark_brush(false) as LRESULT } else { GetSysColorBrush(COLOR_BTNFACE as i32) as LRESULT };
        }
        if msg == WM_SETCURSOR && is_link(wparam as HWND) {
            SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_HAND));
            return 1;
        }
        if let Some(result) = dark_colors(hwnd, msg, wparam) {
            return result;
        }
        if p.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        match msg {
            super::WM_ACTIVATE => {
                if (wparam & 0xffff) == super::WA_INACTIVE as WPARAM {
                    let focus = GetFocus();
                    if super::IsChild(hwnd, focus) != 0 {
                        (*p).saved_focus = GetDlgCtrlID(focus);
                    }
                } else if (*p).saved_focus > 0 {
                    let control = super::GetDlgItem(hwnd, (*p).saved_focus);
                    (*p).saved_focus = 0;
                    if !control.is_null() {
                        SetFocus(control);
                        return 0;
                    }
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            super::WM_DPICHANGED => {
                let d = (wparam & 0xffff) as i32;
                let font = super::make_font("Segoe UI", -(10 * d / 72));
                if font.is_null() { return 0; }
                let pos = *(lparam as *const RECT);
                let focused = GetFocus();
                let has_focus = super::IsChild(hwnd, focused) != 0;
                let id = if has_focus { GetDlgCtrlID(focused) } else { (*p).saved_focus };
                let field = super::GetDlgItem(hwnd, ID_PROMPT_EDIT);
                let position = if field.is_null() { None } else {
                    let first = SendMessageW(field, EM_GETFIRSTVISIBLELINE, 0, 0);
                    let mut bar = SCROLLINFO { cbSize: size_of::<SCROLLINFO>() as u32, fMask: SIF_ALL, ..Default::default() };
                    let at_end = first > 0 && GetScrollInfo(field, SB_VERT, &mut bar) != 0 && bar.nPos + bar.nPage as i32 > bar.nMax;
                    Some((SendMessageW(field, EM_LINEINDEX, first as usize, 0), at_end))
                };
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                loop {
                    let child = super::GetWindow(hwnd, super::GW_CHILD);
                    if child.is_null() || DestroyWindow(child) == 0 { break; }
                }
                release_modal_graphics(p);
                (*p).owned_font = font;
                let primary = if (*p).buttons.contains(&id) { id } else { (*p).default };
                let fallback = layout_modal(hwnd, p, hwnd, d, font, Some(pos), primary);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, p as isize);
                if has_focus {
                    let focus = super::GetDlgItem(hwnd, id);
                    SetFocus(if focus.is_null() { fallback } else { focus });
                }
                if let Some((offset, at_end)) = position {
                    let field = super::GetDlgItem(hwnd, ID_PROMPT_EDIT);
                    if !field.is_null() && offset >= 0 {
                        let line = if at_end { SendMessageW(field, EM_GETLINECOUNT, 0, 0) }
                            else { SendMessageW(field, EM_LINEFROMCHAR, offset as usize, 0) };
                        let first = SendMessageW(field, EM_GETFIRSTVISIBLELINE, 0, 0);
                        SendMessageW(field, EM_LINESCROLL, 0, line - first);
                    }
                }
                InvalidateRect(hwnd, std::ptr::null(), 1);
                0
            }
            // IsDialogMessageW asks for the default button on Enter and when the focus leaves a button.
            DM_GETDEFID => ((DC_HASDEFID << 16) | (*p).default as u32) as LRESULT,
            WM_COMMAND => {
                // Esc arrives as IDCANCEL through IsDialogMessageW.
                let id = (wparam & 0xFFFF) as i32;
                // STN_CLICKED has the same code as BN_CLICKED
                let link = if id >= ID_MODAL_LINK { (&(*p).links).get((id - ID_MODAL_LINK) as usize) } else { None };
                if let (Some((_, address)), Some((tx, dpi, font))) = (link, (*p).link_context) {
                    if !open_web_link(hwnd, address) {
                        let message = if address == tx.donate_url { tx.link_failed.to_owned() } else { format!("{}\n\n{address}", tx.link_failed) };
                        modal(hwnd, dpi, font, super::APP_NAME, &[message], &ModalExtras::default(), &[(IDCANCEL, tx.loc_close)], &mut |_| true);
                    }
                } else if id == IDCANCEL || (*p).buttons.contains(&id) {
                    (*p).choice = id;
                    (*p).done = true;
                }
                0
            }
            WM_CLOSE => {
                (*p).choice = IDCANCEL;
                (*p).done = true;
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

unsafe fn release_modal_graphics(state: *mut Modal) {
    unsafe {
        if (*state).extras.warning.is_none() && !(*state).icon.is_null() {
            DestroyIcon((*state).icon);
        }
        if !(*state).bold.is_null() { DeleteObject((*state).bold); }
        if !(*state).owned_font.is_null() { DeleteObject((*state).owned_font); }
    }
}

unsafe fn layout_modal(dlg: HWND, state: *mut Modal, anchor: HWND, d: i32, font: HFONT, suggested: Option<RECT>, primary: i32) -> HWND {
    let (m, gap, btn_h) = (scale(12, d), scale(8, d), scale(26, d));
    unsafe {
        let (rows, extras, buttons) = ((*state).rows, (*state).extras, (*state).captions);
        let screen = GetDC(std::ptr::null_mut());
        let old_font = SelectObject(screen, font);
        let measure = |t: &str| {
            let w: Vec<u16> = t.encode_utf16().collect();
            let mut size = SIZE { cx: 0, cy: 0 };
            GetTextExtentPoint32W(screen, w.as_ptr(), w.len() as i32, &mut size);
            size.cx
        };
        let btn_w: Vec<i32> = buttons
            .iter()
            .map(|(id, t)| {
                let shield = if *id == extras.shield && extras.shield != 0 { scale(22, d) } else { 0 };
                (measure(t) + scale(28, d) + shield).max(scale(96, d))
            })
            .collect();
        let buttons_w = btn_w.iter().sum::<i32>() + gap * (btn_w.len() as i32 - 1).max(0);
        let lines_w = rows
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let link = extras.links.iter().find(|(at, _, _)| *at == i).map_or(0, |(_, t, _)| measure(t));
                r.split('\n').map(|line| measure(line)).max().unwrap_or(0) + link
            })
            .max()
            .unwrap_or(0);
        let cw = if extras.card { scale(360, d) } else { (lines_w.max(buttons_w) + 2 * m).clamp(scale(300, d), scale(470, d)) }.max(buttons_w + 2 * m);
        let text_w = cw - 2 * m;
        let icon_px = if extras.warning.is_some() { scale(32, d) } else if extras.card { scale(48, d) } else { 0 };
        let icon_block = if icon_px > 0 { icon_px + gap } else { 0 };
        let mut row_h: Vec<i32> = rows
            .iter()
            .map(|r| {
                // a row that only holds a link still needs the height of a line
                let w: Vec<u16> = (if r.is_empty() { " " } else { r.as_str() }).encode_utf16().collect();
                let mut rc = RECT { left: 0, top: 0, right: text_w, bottom: 0 };
                DrawTextW(screen, w.as_ptr(), w.len() as i32, &mut rc, DT_CALCRECT | DT_NOPREFIX | DT_WORDBREAK | if extras.card { 0 } else { DT_EDITCONTROL });
                rc.bottom
            })
            .collect();
        SelectObject(screen, old_font);
        ReleaseDC(std::ptr::null_mut(), screen);
        let style = WS_POPUP | WS_CAPTION | WS_SYSMENU;
        let mut rc = RECT { left: 0, top: 0, right: cw, bottom: 0 };
        AdjustWindowRectExForDpi(&mut rc, style, 0, WS_EX_DLGMODALFRAME, d as u32);
        let frame = rc.bottom - rc.top;
        let area = work_area(anchor);
        let fixed = 2 * m + icon_block + scale(4, d) + btn_h;
        let available = area.bottom - area.top - frame - fixed;
        let mut scroll = None;
        let combined;
        let mut rows = rows;
        let height = |heights: &[i32]| heights.iter().sum::<i32>() + gap * heights.len() as i32;
        let excess = height(&row_h) - available;
        if excess > 0 && extras.links.is_empty() && !extras.card {
            if let Some((index, &largest)) = row_h.iter().enumerate().max_by_key(|(_, h)| **h) {
                if largest - excess >= scale(60, d) {
                    row_h[index] -= excess;
                    scroll = Some(index);
                } else {
                    combined = vec![rows.join("\r\n\r\n")];
                    rows = &combined;
                    row_h = vec![(available - gap).max(scale(24, d))];
                    scroll = Some(0);
                }
            }
        }
        let ch = fixed + height(&row_h);
        let (w, h) = (rc.right - rc.left, ch + frame);
        let (x, y) = if let Some(pos) = suggested {
            (pos.left.min(area.right - w).max(area.left), pos.top.min(area.bottom - h).max(area.top))
        } else {
            place_over(anchor, w, h)
        };
        super::SetWindowPos(dlg, std::ptr::null_mut(), x, y, w, h, super::SWP_NOZORDER | super::SWP_NOACTIVATE);
        let f = font;
        let bold = if extras.card || extras.warning.is_some() { bold_font(font) } else { std::ptr::null_mut() };
        let icon = if extras.warning.is_some() {
            LoadImageW(std::ptr::null_mut(), super::IDI_WARNING, IMAGE_ICON, icon_px, icon_px, LR_SHARED)
        } else if extras.card {
            LoadImageW(hinstance(), 1 as *const u16, IMAGE_ICON, icon_px, icon_px, LR_DEFAULTCOLOR)
        } else {
            std::ptr::null_mut()
        };
        if !icon.is_null() {
            let picture = child(dlg, "STATIC", "", SS_ICON, 0, 0, f);
            SendMessageW(picture, STM_SETICON, icon as WPARAM, 0);
            let left = if extras.warning.is_some() { m } else { (cw - icon_px) / 2 };
            set_bounds(picture, left, m, icon_px, icon_px);
        }
        if let Some(heading) = extras.warning {
            let left = m + icon_px + gap;
            let label = child(dlg, "STATIC", heading, SS_NOPREFIX | SS_CENTERIMAGE, 0, 0, if bold.is_null() { f } else { bold });
            set_bounds(label, left, m, cw - left - m, icon_px);
        }
        let mut ty = m + icon_block;
        let mut links = Vec::new();
        for (i, (row, rh)) in rows.iter().zip(&row_h).enumerate() {
            if scroll == Some(i) {
                let text = row.replace("\r\n", "\n").replace('\n', "\r\n");
                let field = child(dlg, "EDIT", &text, WS_TABSTOP | WS_VSCROLL | WS_BORDER | (ES_MULTILINE | ES_READONLY | ES_AUTOVSCROLL) as u32, 0, ID_PROMPT_EDIT, f);
                set_bounds(field, m, ty, text_w, *rh);
                if is_dark_theme() { set_control_theme(field, Some("DarkMode_Explorer")); }
                ty += rh + gap;
                continue;
            }
            // SS_EDITCONTROL breaks a path that is wider than the window instead of cutting it off
            let label = child(dlg, "STATIC", row, SS_NOPREFIX | if extras.card { SS_CENTER } else { SS_EDITCONTROL }, 0, 0, if extras.card && i == 0 && !bold.is_null() { bold } else { f });
            match extras.links.iter().position(|(at, _, _)| *at == i) {
                Some(n) => {
                    let (_, text, address) = extras.links[n];
                    let link = child(dlg, "STATIC", text, SS_NOTIFY | WS_TABSTOP, 0, ID_MODAL_LINK + n as i32, f);
                    SetWindowSubclass(link, Some(link_proc), 1, 0);
                    let (row_w, link_w) = (text_width(label, f), text_width(link, f));
                    let x = if extras.card { (cw - row_w - link_w) / 2 } else { m };
                    set_bounds(label, x, ty, row_w, *rh);
                    set_bounds(link, x + row_w, ty, link_w, *rh);
                    links.push((link, address.to_string()));
                }
                None => set_bounds(label, m, ty, text_w, *rh),
            }
            ty += rh + gap;
        }
        // created from left to right, so Tab follows the row
        let by = ch - m - btn_h;
        let mut bx = if extras.card { (cw - buttons_w) / 2 } else { cw - m - buttons_w };
        let mut handles = Vec::new();
        let mut focus: HWND = std::ptr::null_mut();
        for ((id, text), bw) in buttons.iter().zip(&btn_w) {
            let kind = if *id == primary { BS_DEFPUSHBUTTON } else { BS_PUSHBUTTON };
            let b = child(dlg, "BUTTON", text, WS_TABSTOP | kind, 0, *id, f);
            set_bounds(b, bx, by, *bw, btn_h);
            if *id == extras.shield && extras.shield != 0 {
                SendMessageW(b, BCM_SETSHIELD, 0, 1);
            }
            if *id == primary || focus.is_null() {
                focus = b;
            }
            bx += bw + gap;
            handles.push(b);
        }
        if is_dark_theme() {
            theme_window(dlg, true);
            for b in &handles {
                set_control_theme(*b, Some("DarkMode_Explorer"));
            }
        }

        (*state).bold = bold;
        (*state).icon = icon;
        (*state).links = links;
        (*state).link_context = extras.link_text.map(|tx| (tx, d, font));
        focus
    }
}

pub(super) unsafe fn modal(owner: HWND, d: i32, font: HFONT, title: &str, rows: &[String], extras: &ModalExtras, buttons: &[(i32, &str)], on_click: &mut dyn FnMut(i32) -> bool) -> i32 {
    unsafe {
        let class_name = wide("BemptyModal");
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(modal_proc);
        wc.hInstance = hinstance();
        wc.hCursor = LoadCursorW(std::ptr::null_mut(), IDC_ARROW);
        wc.hbrBackground = (COLOR_BTNFACE + 1) as usize as *mut c_void;
        wc.lpszClassName = class_name.as_ptr();
        RegisterClassW(&wc); // fails harmlessly when the class already exists

        let style = WS_POPUP | WS_CAPTION | WS_SYSMENU;
        let (x, y) = place_over(owner, 1, 1);
        let title_w = wide(title);
        let dlg = CreateWindowExW(WS_EX_DLGMODALFRAME, class_name.as_ptr(), title_w.as_ptr(), style, x, y, 1, 1, owner, std::ptr::null_mut(), hinstance(), std::ptr::null());
        if dlg.is_null() {
            return 0;
        }
        if owner.is_null() {
            // without an owner the window stands alone on the taskbar
            let big = LoadImageW(hinstance(), 1 as *const u16, IMAGE_ICON, 0, 0, LR_DEFAULTSIZE | LR_SHARED);
            SendMessageW(dlg, WM_SETICON, ICON_BIG as WPARAM, big as LPARAM);
        }
        let state = Box::into_raw(Box::new(Modal {
            rows, extras, captions: buttons,
            owned_font: std::ptr::null_mut(),
            bold: std::ptr::null_mut(),
            icon: std::ptr::null_mut(),
            choice: if extras.wait.is_some() { IDOK } else { IDCANCEL },
            done: false,
            default: extras.default,
            saved_focus: 0,
            buttons: buttons.iter().map(|(id, _)| *id).collect(),
            links: Vec::new(),
            link_context: None,
        }));
        let focus = layout_modal(dlg, state, owner, d, font, None, extras.default);
        SetWindowLongPtrW(dlg, GWLP_USERDATA, state as isize);
        if !owner.is_null() {
            EnableWindow(owner, 0);
        }
        ShowWindow(dlg, SW_SHOW);
        if owner.is_null() {
            SetForegroundWindow(dlg);
        }
        if !focus.is_null() {
            SetFocus(focus);
        }

        let mut msg = std::mem::zeroed::<MSG>();
        loop {
            while !(*state).done && !extras.wait.is_some_and(Check::is_finished) {
                if GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) <= 0 {
                    // hand WM_QUIT back to the main loop
                    PostQuitMessage(msg.wParam as i32);
                    (*state).choice = IDCANCEL;
                    break;
                }
                if IsDialogMessageW(dlg, &mut msg) == 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            if !(*state).done || (*state).choice == IDCANCEL || on_click((*state).choice) {
                break;
            }
            (*state).done = false;
        }
        // re-enable the owner first, so it gets the activation back
        if !owner.is_null() {
            EnableWindow(owner, 1);
        }
        SetWindowLongPtrW(dlg, GWLP_USERDATA, 0);
        DestroyWindow(dlg);
        release_modal_graphics(state);
        let state = Box::from_raw(state);
        state.choice
    }
}

unsafe fn work_area(owner: HWND) -> RECT {
    unsafe {
        let monitor = if owner.is_null() {
            MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY)
        } else {
            MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST)
        };
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(monitor, &mut info);
        info.rcWork
    }
}

unsafe fn place_over(owner: HWND, w: i32, h: i32) -> (i32, i32) {
    unsafe {
        let area = work_area(owner);
        let mut around = area;
        if !owner.is_null() {
            GetWindowRect(owner, &mut around);
        }
        let x = around.left + (around.right - around.left - w) / 2;
        let y = around.top + (around.bottom - around.top - h) / 2;
        (x.min(area.right - w).max(area.left), y.min(area.bottom - h).max(area.top))
    }
}
