// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod atomic_file;
mod admin;
use admin::{admin_arguments, delete_elevated, delete_from_args, is_elevated};
mod dialogs;
use dialogs::{ModalExtras, ask_name, modal, open_web_link};
mod release_check;
mod release_ui;
mod release_note;
mod installer_window;
mod updates;
use updates::{UPDATE_TIMER, Updates, check_if_due, check_now, poll_update, update_texts};
mod language;
use language::{DE, EN, Lang, Text, paragraphs, plural};
mod settings;
mod portable_marker;
mod takeover;
use settings::{CONFIG_FILE, Config, save_config, settings_reason, show_location, take_over};
mod selection;
use selection::Selection;
mod deletion;
use deletion::{DeleteJob, poll_delete, cancel_delete, pause_delete};
mod scanning;
use scanning::{ScanJob, poll_scan, cancel_scan, pause_scan};
mod tree_cleanup;
use tree_cleanup::{RetiredTree, retire_tree, poll_cleanup, release_font};

use std::cell::Cell;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use bempty_core::{DeleteError, Snapshot};
use windows_sys::core::{GUID, HRESULT, PWSTR};
use windows_sys::Win32::Foundation::{CloseHandle, GlobalFree, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateFontIndirectW, CreateFontW, CreatePen, CreateSolidBrush, DeleteDC, DeleteObject, DrawFocusRect, DrawFrameControl, FillRect, GdiFlush, GetDC, GetStockObject, GetSysColorBrush,
    DrawTextW, GetSysColor, GetTextExtentPoint32W, MapWindowPoints, RedrawWindow, ReleaseDC, RoundRect, ScreenToClient, SelectObject, SetBkColor, SetBkMode, SetTextColor, TextOutW, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    CLEARTYPE_QUALITY, COLOR_BTNTEXT, COLOR_GRAYTEXT, COLOR_WINDOW, DEFAULT_CHARSET, DEFAULT_PITCH, DFCS_BUTTON3STATE, DFCS_BUTTONCHECK, DFCS_BUTTONPUSH, DFCS_CHECKED, DFCS_INACTIVE,
    DFCS_PUSHED, DFC_BUTTON, DIB_RGB_COLORS, DT_CALCRECT, DT_EDITCONTROL, DT_NOPREFIX, DT_WORDBREAK, FF_DONTCARE, FW_BOLD, FW_NORMAL, GetMonitorInfoW, InvalidateRect, GetObjectW, HBRUSH, LOGFONTW, MonitorFromPoint, MonitorFromWindow, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY, HDC, HFONT, NULL_BRUSH, PS_SOLID, RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE, TRANSPARENT,
};
use windows_sys::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::Registry::{RegCloseKey, RegCreateKeyExW, RegDeleteKeyW, RegGetValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_CREATED_NEW_KEY, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD, RRF_RT_REG_SZ};
use windows_sys::Win32::UI::Controls::{
    CloseThemeData, DrawThemeBackground, BCM_SETSHIELD, BP_PUSHBUTTON, CDDS_PREPAINT, CDIS_DISABLED, CDIS_FOCUS, CDIS_HOT, CDIS_SELECTED, CDIS_SHOWKEYBOARDCUES, CDRF_DODEFAULT,
    CDRF_SKIPDEFAULT, NMCUSTOMDRAW, NM_CUSTOMDRAW, PBS_DISABLED, PBS_HOT, PBS_NORMAL, PBS_PRESSED, GetThemePartSize, ImageList_Add, ImageList_Create, ImageList_Destroy, InitCommonControlsEx, SetWindowTheme, BP_CHECKBOX, CBS_CHECKEDNORMAL,
    CBS_MIXEDNORMAL, CBS_UNCHECKEDNORMAL, HIMAGELIST, HTREEITEM, ICC_PROGRESS_CLASS, ICC_STANDARD_CLASSES, ICC_TREEVIEW_CLASSES, ICC_UPDOWN_CLASS, ILC_COLOR24, INITCOMMONCONTROLSEX, NMHDR, NMTVKEYDOWN, NM_CLICK,
    NM_DBLCLK, NM_RCLICK, PBM_SETMARQUEE, TVHT_ONITEM, TS_DRAW, TVE_EXPAND, TVGN_CARET, TVGN_PARENT, TVHITTESTINFO, TVHT_ONITEMSTATEICON, TVIF_HANDLE, TVIF_PARAM, TVIF_STATE, TVIF_TEXT,
    TVINSERTSTRUCTW, TVIS_STATEIMAGEMASK, TVITEMW, TVI_LAST, TVI_ROOT, TVM_DELETEITEM, TVM_EXPAND, TVM_GETITEMW, TVM_GETNEXTITEM, TVM_HITTEST, TVM_INSERTITEMW,
    TVM_SETIMAGELIST, TVM_SETITEMHEIGHT, TVM_SETITEMW, TVN_KEYDOWN, TVSIL_STATE, TVS_HASBUTTONS, TVS_HASLINES, TVS_LINESATROOT,
};
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForSystem, GetDpiForWindow, OpenThemeDataForDpi};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetFocus, IsWindowEnabled, SetFocus, VK_RETURN, VK_SPACE};
use windows_sys::Win32::UI::Shell::{
    DefSubclassProc, DragAcceptFiles, DragFinish, DragQueryFileW, FileOpenDialog, SetWindowSubclass, IsUserAnAdmin, ShellExecuteExW, ShellExecuteW, FOS_DONTADDTORECENT, FOS_PICKFOLDERS, HDROP, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    SIGDN_FILESYSPATH,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn wide_ptr_len(p: *const u16) -> usize {
    debug_assert!(!p.is_null() && p.is_aligned());
    let mut len = 0;
    while unsafe { *p.add(len) } != 0 {
        len += 1;
    }
    len
}

unsafe fn wide_ptr_lossy(p: *const u16) -> String {
    let len = unsafe { wide_ptr_len(p) };
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, len) })
}

unsafe fn wide_ptr_path(p: *const u16) -> PathBuf {
    use std::os::windows::ffi::OsStringExt;

    let len = unsafe { wide_ptr_len(p) };
    PathBuf::from(std::ffi::OsString::from_wide(unsafe { std::slice::from_raw_parts(p, len) }))
}

fn hinstance() -> *mut c_void {
    unsafe { GetModuleHandleW(std::ptr::null()) as *mut c_void }
}

const SS_LEFTNOWORDWRAP: u32 = 0x0000000C;
const SS_ENDELLIPSIS: u32 = 0x00004000;
const SS_NOPREFIX: u32 = 0x00000080;
const SS_NOTIFY: u32 = 0x00000100;
const SS_CENTER: u32 = 0x00000001;
const SS_ICON: u32 = 0x00000003;
const SS_EDITCONTROL: u32 = 0x00002000;
const COLOR_BTNFACE: isize = 15;
const EM_SETSEL: u32 = 0x00B1;
const EM_SETLIMITTEXT: u32 = 0x00C5;
const MAX_DEPTH: usize = 99;
const DANGER_RED: u32 = 0x001A26B3;
const DANGER_RED_DARK: u32 = 0x00928AF4;
const TVM_SETBKCOLOR: u32 = 0x111D;
const TVM_SETTEXTCOLOR: u32 = 0x111E;
const TVM_SETLINECOLOR: u32 = 0x1128;
const TVM_SELECTITEM: u32 = 0x110B;
const CLR_DEFAULT: isize = 0xFF000000u32 as isize;
const UDM_SETBUDDY: u32 = WM_USER + 105;
const UDM_SETRANGE32: u32 = WM_USER + 111;
const UDM_SETPOS32: u32 = WM_USER + 113;
const UDS_SETBUDDYINT: u32 = 0x0002;
const UDS_ARROWKEYS: u32 = 0x0020;
const UDS_NOTHOUSANDS: u32 = 0x0080;
// Control styles are i32 in windows-sys; our helpers take u32, so keep u32 copies (these shadow
// the glob-imported i32 versions).
const ES_AUTOHSCROLL: u32 = 0x0080;
const ES_NUMBER: u32 = 0x2000;
const BS_PUSHBUTTON: u32 = 0x0000;
const BS_DEFPUSHBUTTON: u32 = 0x0001;

const ID_BASE: i32 = 101;
const ID_BROWSE: i32 = 102;
const ID_DEPTH: i32 = 104;
const ID_FIND: i32 = 105;
const ID_TREE: i32 = 108;
const ID_DELETE: i32 = 110;
const ID_SETTINGS: i32 = 111;
const ID_STATUS: i32 = 112;
const ID_PROMPT_EDIT: i32 = 113;
const ID_DEPTH_ZERO: i32 = 114;
const DELETE_TIMER: usize = 1;
const SCAN_TIMER: usize = 2;
const TREE_CLEANUP_TIMER: usize = 3;

const ID_MENU_CLOSEAFTER: i32 = 201;
const ID_MENU_CONTEXT: i32 = 202;
const ID_MENU_DE: i32 = 203;
const ID_MENU_EN: i32 = 204;
const ID_MENU_SYSTEM: i32 = 205;
const ID_MENU_LIGHT: i32 = 206;
const ID_MENU_DARK: i32 = 207;
const ID_MENU_LOCATION: i32 = 208;
const ID_MENU_DIRECT: i32 = 210;
const ID_MENU_ABOUT: i32 = 211;
const ID_MENU_OPEN: i32 = 212;
const ID_MENU_COPY_PATH: i32 = 214;
const CF_UNICODETEXT: u32 = 13;
const ID_MENU_HIDDEN: i32 = 213;
const ID_MENU_UPDATE_AUTO: i32 = 215;
const ID_MENU_UPDATE: i32 = 216;

const ID_LOC_OPEN: i32 = 301;
const ID_LOC_MOVE: i32 = 302;
const ID_MODAL_LINK: i32 = 303;

const APP_NAME: &str = "bempty";
const ARG_DELETE: &str = "--delete-empty";
const ARG_WINDOW: &str = "--window=";
const REG_KEY: &str = r"Software\Classes\Directory\shell\bempty";
// "Settings" gear in Segoe MDL2 Assets
const GEAR: &str = "\u{E713}";

struct App {
    config_readonly: bool,
    config_dir: PathBuf,
    dpi: i32,
    font: HFONT,
    icon_font: HFONT,
    label: HWND,
    base: HWND,
    browse: HWND,
    depth_label: HWND,
    depth: HWND,
    depth_spin: HWND,
    depth_zero: HWND,
    depth_hint: HWND,
    find: HWND,
    tree: HWND,
    state_images: HIMAGELIST,
    delete: HWND,
    progress: HWND,
    deletion: Option<DeleteJob>,
    scanning: Option<ScanJob>,
    retired_trees: Vec<RetiredTree>,
    pending_fonts: Vec<HFONT>,
    theme_revision: u64,
    settings: HWND,
    status: HWND,
    status_inline: Cell<bool>,
    lang: Lang,
    theme: Theme,
    close_after: bool,
    direct: bool,
    hidden: bool,
    integrated: bool,
    scan_base: PathBuf,
    known: Arc<Snapshot>,
    selection: Selection,
    unreadable: usize,
    scanned: bool,
    auto_find: bool,
    updates: Updates,
}

fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.first().and_then(|s| s.to_str()) {
        Some("--register") => std::process::exit(if Config::load().is_ok_and(|cfg| shell_register(cfg.lang.text().ctx_default)) { 0 } else { 1 }),
        Some("--unregister") => std::process::exit(if shell_unregister() { 0 } else { 1 }),
        Some(ARG_DELETE) => {
            let paths = args.into_iter().skip(1).map(|arg| arg.into_string()).collect::<Result<Vec<_>, _>>();
            std::process::exit(paths.map_or(2, |args| delete_from_args(&args)));
        }
        _ => {}
    }
    let start_dir = args.iter().find(|a| !a.as_encoded_bytes().starts_with(b"--")).map(|a| folder_of(Path::new(a)));
    let place = args.iter().filter_map(|a| a.to_str()).find_map(window_place);

    unsafe {
        CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let icc = INITCOMMONCONTROLSEX { dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_STANDARD_CLASSES | ICC_TREEVIEW_CLASSES | ICC_UPDOWN_CLASS | ICC_PROGRESS_CLASS };
        InitCommonControlsEx(&icc);
        installer_window::start();
        if !take_over() {
            std::process::exit(1);
        }

        let config_dir = Config::dir();
        let cfg = match Config::load_in(&config_dir) {
            Ok(cfg) => cfg,
            Err(e) => {
                installer_window::on_close(|| std::process::exit(1));
                let tx = Lang::system().text();
                let text = tx.config_failed
                    .replace("{p}", &config_dir.join(CONFIG_FILE).display().to_string()).replace("{e}", &settings_reason(&e, tx));
                MessageBoxW(std::ptr::null_mut(), wide(&text).as_ptr(), wide(APP_NAME).as_ptr(), MB_OK | MB_ICONERROR);
                std::process::exit(1);
            }
        };
        let base_text = start_dir.unwrap_or(&cfg.last_base).to_owned();
        let null = std::ptr::null_mut();
        let app = Box::new(App {
            config_readonly: false,
            config_dir: config_dir.clone(),
            dpi: 96,
            font: null,
            icon_font: null,
            label: null,
            base: null,
            browse: null,
            depth_label: null,
            depth: null,
            depth_spin: null,
            depth_zero: null,
            depth_hint: null,
            find: null,
            tree: null,
            state_images: 0,
            delete: null,
            progress: null,
            deletion: None,
            scanning: None,
            retired_trees: Vec::new(),
            pending_fonts: Vec::new(), theme_revision: 0,
            settings: null,
            status: null,
            status_inline: Cell::new(false),
            lang: cfg.lang,
            theme: cfg.theme,
            close_after: cfg.close_after,
            direct: cfg.direct,
            hidden: cfg.hidden,
            integrated: shell_is_registered(),
            scan_base: PathBuf::new(),
            known: Default::default(),
            selection: Default::default(),
            unreadable: 0,
            scanned: false,
            auto_find: start_dir.is_some(),
            updates: Updates::new(cfg.update_auto),
        });
        let boot = Box::new(Boot { app, cfg, base_text });

        let class_name = wide("BemptyMain");
        // resource 1 in res/app.rc
        let icon = |metric_x, metric_y| LoadImageW(hinstance(), 1 as *const u16, IMAGE_ICON, GetSystemMetrics(metric_x), GetSystemMetrics(metric_y), LR_DEFAULTCOLOR);
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance(),
            hIcon: icon(SM_CXICON, SM_CYICON),
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_BTNFACE + 1) as usize as *mut c_void,
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: icon(SM_CXSMICON, SM_CYSMICON),
        };
        RegisterClassExW(&wc);

        let title = wide(APP_NAME);
        let (x, y) = place.map_or((CW_USEDEFAULT, CW_USEDEFAULT), |(x, y, _)| (x, y));
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW,
            x,
            y,
            560,
            300,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinstance(),
            Box::into_raw(boot) as *mut c_void,
        );
        if hwnd.is_null() {
            return;
        }
        // The default width is in physical pixels.
        let dpi = GetDpiForWindow(hwnd) as i32;
        let width = place.map_or(scale(560, dpi), |(_, _, w)| w);
        SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, width, scale(300, dpi), SWP_NOMOVE | SWP_NOZORDER);
        let app = &mut *(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App);
        apply_theme(hwnd, app);
        fit_window(hwnd, app);
        if app.auto_find {
            do_find(hwnd, app);
        }
        DragAcceptFiles(hwnd, 1);
        let main = hwnd as usize;
        installer_window::on_close(move || {
            PostMessageW(main as HWND, CLOSE_FOR_UPDATE, 0, 0);
        });
        ShowWindow(hwnd, SW_SHOW);
        if place.is_some() {
            // the old process allowed this before it closed its window
            SetForegroundWindow(hwnd);
        }
        check_if_due(hwnd, app);

        let mut msg = std::mem::zeroed::<MSG>();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if IsDialogMessageW(hwnd, &mut msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

struct Boot {
    app: Box<App>,
    cfg: Config,
    base_text: String,
}

fn window_place(arg: &str) -> Option<(i32, i32, i32)> {
    let mut parts = arg.strip_prefix(ARG_WINDOW)?.split(',').map(|v| v.parse::<i32>().ok());
    let (x, y, w) = (parts.next()??, parts.next()??, parts.next()??);
    (parts.next().is_none() && w > 0).then_some((x, y, w))
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_CREATE {
            let cs = lparam as *const CREATESTRUCTW;
            let boot = Box::from_raw((*cs).lpCreateParams as *mut Boot);
            let Boot { mut app, cfg, base_text } = *boot;
            app.dpi = GetDpiForWindow(hwnd) as i32;
            app.font = make_font("Segoe UI", -(10 * app.dpi / 72));
            app.icon_font = make_font("Segoe MDL2 Assets", -scale(16, app.dpi));
            create_controls(hwnd, &mut app, &base_text, &cfg);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(app) as isize);
            return 0;
        }

        let app_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut App;
        if app_ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let app = &mut *app_ptr;
        if let Some(result) = dark_colors(hwnd, msg, wparam) {
            return result;
        }

        match msg {
            WM_DPICHANGED => {
                change_dpi(hwnd, app, (wparam & 0xFFFF) as i32, &*(lparam as *const RECT));
                0
            }
            WM_SETTINGCHANGE => {
                // Windows announces a new light or dark mode and a new accent colour as "ImmersiveColorSet".
                if lparam != 0 && wide_ptr_lossy(lparam as *const u16) == "ImmersiveColorSet" {
                    apply_theme(hwnd, app);
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_WINDOWPOSCHANGING if !expanded(app) => {
                let result = DefWindowProcW(hwnd, msg, wparam, lparam);
                let pos = &mut *(lparam as *mut WINDOWPOS);
                if pos.flags & SWP_NOSIZE == 0 && IsIconic(hwnd) == 0 {
                    pos.cy = compact_window_height(app, pos.cx);
                }
                result
            }
            WM_SIZE => {
                layout(app, (lparam & 0xFFFF) as i16 as i32, ((lparam >> 16) & 0xFFFF) as i16 as i32);
                0
            }
            WM_COMMAND => {
                let id = (wparam & 0xFFFF) as i32;
                let code = ((wparam >> 16) & 0xFFFF) as u32;
                if id == ID_BASE && code == EN_CHANGE && !working(app) && app.scanned {
                    update_delete(app);
                } else if code == BN_CLICKED {
                    on_click(hwnd, app, id);
                }
                0
            }
            WM_NOTIFY => on_notify(hwnd, app, lparam),
            WM_TIMER if wparam == DELETE_TIMER => {
                poll_delete(hwnd, app);
                0
            }
            WM_TIMER if wparam == SCAN_TIMER => {
                poll_scan(hwnd, app);
                0
            }
            WM_TIMER if wparam == TREE_CLEANUP_TIMER => {
                poll_cleanup(hwnd, app);
                0
            }
            WM_TIMER if wparam == UPDATE_TIMER => {
                poll_update(hwnd, app);
                0
            }
            WM_DROPFILES => {
                let drop = wparam as HDROP;
                let mut buf = [0u16; 32768];
                let len = DragQueryFileW(drop, 0, std::ptr::null_mut(), 0) as usize;
                let complete = len > 0 && len < buf.len() && DragQueryFileW(drop, 0, buf.as_mut_ptr(), buf.len() as u32) as usize == len;
                DragFinish(drop);
                if !working(app) {
                    let text = if complete { String::from_utf16(&buf[..len]).unwrap_or_default() } else { String::new() };
                    set_text(app.base, folder_of(Path::new(&text)));
                    do_find(hwnd, app);
                }
                0
            }
            WM_GETMINMAXINFO => {
                let mmi = lparam as *mut MINMAXINFO;
                (*mmi).ptMinTrackSize.x = scale(520, app.dpi);
                if expanded(app) {
                    (*mmi).ptMinTrackSize.y = scale(420, app.dpi);
                } else {
                    let mut window = RECT::default();
                    GetWindowRect(hwnd, &mut window);
                    let h = compact_window_height(app, window.right - window.left);
                    (*mmi).ptMinTrackSize.y = h;
                    (*mmi).ptMaxTrackSize.y = h;
                    (*mmi).ptMaxSize.y = h;
                }
                0
            }
            CLOSE_FOR_UPDATE => {
                if IsWindowEnabled(hwnd) == 0 { return 0; }
                if MENU_ACTIVE.load(Ordering::Relaxed) {
                    MENU_UPDATE_CLOSE.store(true, Ordering::Relaxed);
                    EndMenu();
                } else if !working(app) {
                    close_window(hwnd, app);
                }
                0
            }
            WM_CLOSE => {
                if IsWindowEnabled(hwnd) == 0 { return 0; }
                if app.deletion.is_some() {
                    cancel_delete(app, true);
                } else if app.scanning.is_some() {
                    cancel_scan(app, true);
                } else {
                    close_window(hwnd, app);
                }
                0
            }
            WM_DESTROY => {
                if let Some(job) = &app.deletion { job.control.cancel(); }
                if let Some(job) = &app.scanning { job.control.cancel(); }
                app.retired_trees.clear();
                for font in app.pending_fonts.drain(..) { DeleteObject(font); }
                for font in [app.font, app.icon_font] {
                    if !font.is_null() {
                        DeleteObject(font as *mut c_void);
                    }
                }
                ImageList_Destroy(app.state_images);
                drop(Box::from_raw(app_ptr));
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

fn scale(v: i32, dpi: i32) -> i32 {
    v * dpi / 96
}

unsafe fn close_window(hwnd: HWND, app: &App) {
    unsafe {
        let tx = app.lang.text();
        while let Err(e) = save_config(app) {
            let path = app.config_dir.join(CONFIG_FILE);
            let rows = [path.display().to_string(), settings_reason(&e, tx)];
            let buttons = [(IDRETRY, tx.retry), (IDNO, tx.discard), (IDCANCEL, tx.cancel)];
            let extras = ModalExtras { default: IDCANCEL, ..Default::default() };
            match modal(hwnd, app.dpi, app.font, tx.save_failed, &rows, &extras, &buttons, &mut |_| true) {
                IDRETRY => continue,
                IDNO => break,
                _ => { fit_window(hwnd, app); return; }
            }
        }
        DestroyWindow(hwnd);
    }
}

unsafe fn change_dpi(hwnd: HWND, app: &mut App, dpi: i32, suggested: &RECT) {
    unsafe {
        app.dpi = dpi;
        let old_fonts = [app.font, app.icon_font];
        app.font = make_font("Segoe UI", -(10 * dpi / 72));
        app.icon_font = make_font("Segoe MDL2 Assets", -scale(16, dpi));
        for h in [app.label, app.base, app.browse, app.depth_label, app.depth, app.depth_spin, app.depth_zero, app.depth_hint, app.find, app.tree, app.delete, app.status] {
            SendMessageW(h, WM_SETFONT, app.font as WPARAM, 0);
        }
        SendMessageW(app.settings, WM_SETFONT, app.icon_font as WPARAM, 0);
        for font in old_fonts {
            release_font(hwnd, app, font);
        }
        let images = make_check_images(app.tree, dpi);
        if images != 0 { ImageList_Destroy(std::mem::replace(&mut app.state_images, images)); }
        SendMessageW(app.tree, TVM_SETITEMHEIGHT, usize::MAX, 0);

        let width = suggested.right - suggested.left;
        let height = if expanded(app) { suggested.bottom - suggested.top } else { compact_window_height(app, width) };
        SetWindowPos(hwnd, std::ptr::null_mut(), suggested.left, suggested.top, width, height, SWP_NOZORDER | SWP_NOACTIVATE);
        let mut client: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut client);
        layout(app, client.right, client.bottom);
        RedrawWindow(hwnd, std::ptr::null(), std::ptr::null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN);
    }
}

unsafe fn make_font(face: &str, height: i32) -> HFONT {
    let face = wide(face);
    unsafe {
        CreateFontW(
            height, 0, 0, 0, FW_NORMAL as i32, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, (DEFAULT_PITCH as u32) | ((FF_DONTCARE as u32) << 4), face.as_ptr(),
        )
    }
}

/// The caller deletes the copy.
unsafe fn bold_font(font: HFONT) -> HFONT {
    unsafe {
        let mut lf: LOGFONTW = std::mem::zeroed();
        GetObjectW(font, std::mem::size_of::<LOGFONTW>() as i32, (&mut lf as *mut LOGFONTW).cast());
        lf.lfWeight = FW_BOLD as i32;
        CreateFontIndirectW(&lf)
    }
}

unsafe fn child(parent: HWND, class: &str, text: &str, style: u32, exstyle: u32, id: i32, font: HFONT) -> HWND {
    let class_w = wide(class);
    let text_w = wide(text);
    unsafe {
        let h = CreateWindowExW(
            exstyle,
            class_w.as_ptr(),
            text_w.as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            0,
            0,
            0,
            0,
            parent,
            (id as usize) as *mut c_void,
            hinstance(),
            std::ptr::null(),
        );
        SendMessageW(h, WM_SETFONT, font as WPARAM, 1);
        h
    }
}

unsafe fn create_controls(hwnd: HWND, app: &mut App, base_text: &str, cfg: &Config) {
    let f = app.font;
    let tx = app.lang.text();
    unsafe {
        app.label = child(hwnd, "STATIC", tx.base_label, 0, 0, 0, f);
        app.base = child(hwnd, "EDIT", base_text, WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL, WS_EX_CLIENTEDGE, ID_BASE, f);
        app.browse = child(hwnd, "BUTTON", tx.browse, WS_TABSTOP | BS_PUSHBUTTON, 0, ID_BROWSE, f);

        app.depth_label = child(hwnd, "STATIC", tx.depth_label, 0, 0, 0, f);
        app.depth = child(hwnd, "EDIT", &cfg.depth.to_string(), WS_TABSTOP | WS_BORDER | ES_NUMBER, WS_EX_CLIENTEDGE, ID_DEPTH, f);
        app.depth_spin = child(hwnd, "msctls_updown32", "", UDS_SETBUDDYINT | UDS_ARROWKEYS | UDS_NOTHOUSANDS, 0, 0, f);
        SendMessageW(app.depth_spin, UDM_SETBUDDY, app.depth as WPARAM, 0);
        SendMessageW(app.depth, EM_SETLIMITTEXT, 2, 0);
        SendMessageW(app.depth_spin, UDM_SETRANGE32, 0, MAX_DEPTH as LPARAM);
        SendMessageW(app.depth_spin, UDM_SETPOS32, 0, cfg.depth as LPARAM);
        app.depth_zero = child(hwnd, "STATIC", "0", SS_NOTIFY, 0, ID_DEPTH_ZERO, f);
        app.depth_hint = child(hwnd, "STATIC", tx.depth_hint, 0, 0, 0, f);
        app.settings = child(hwnd, "BUTTON", GEAR, WS_TABSTOP | BS_PUSHBUTTON, 0, ID_SETTINGS, app.icon_font);

        app.find = child(hwnd, "BUTTON", tx.find, WS_TABSTOP | BS_PUSHBUTTON, 0, ID_FIND, f);
        app.delete = child(hwnd, "BUTTON", &delete_label(app), WS_TABSTOP | BS_PUSHBUTTON, 0, ID_DELETE, f);
        app.progress = child(hwnd, "msctls_progress32", "", 0, 0, 0, f);
        ShowWindow(app.progress, SW_HIDE);
        app.status = child(hwnd, "STATIC", "", SS_LEFTNOWORDWRAP | SS_ENDELLIPSIS, 0, ID_STATUS, f);

        app.tree = child(hwnd, "SysTreeView32", "", WS_TABSTOP | WS_BORDER | TVS_HASBUTTONS | TVS_HASLINES | TVS_LINESATROOT, WS_EX_CLIENTEDGE, ID_TREE, f);
        let theme = wide("Explorer");
        SetWindowTheme(app.tree, theme.as_ptr(), std::ptr::null());
        app.state_images = make_check_images(app.tree, app.dpi);
    }
}

unsafe fn apply_texts(app: &App) {
    let tx = app.lang.text();
    unsafe {
        for (h, s) in [(app.label, tx.base_label), (app.browse, tx.browse), (app.depth_label, tx.depth_label), (app.depth_hint, tx.depth_hint), (app.find, tx.find)] {
            set_text(h, s);
        }
        set_text(app.delete, &delete_label(app));
        if app.scanned {
            update_status(app);
        } else {
            set_status(app, "");
        }
    }
}

unsafe fn text_width(h: HWND, font: HFONT) -> i32 {
    unsafe {
        let w: Vec<u16> = get_text(h).encode_utf16().collect();
        let dc = GetDC(h);
        let old = SelectObject(dc, font);
        let mut size = SIZE { cx: 0, cy: 0 };
        GetTextExtentPoint32W(dc, w.as_ptr(), w.len() as i32, &mut size);
        SelectObject(dc, old);
        ReleaseDC(h, dc);
        size.cx
    }
}

unsafe fn progress_button_width(app: &App) -> i32 {
    unsafe {
        let dc = GetDC(app.find);
        let old = SelectObject(dc, app.font);
        let width = [DE.pause, DE.resume, DE.cancel, EN.pause, EN.resume, EN.cancel].iter().map(|text| {
            let text: Vec<u16> = text.encode_utf16().collect();
            let mut size = SIZE { cx: 0, cy: 0 };
            GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32, &mut size);
            size.cx
        }).max().unwrap_or(0);
        SelectObject(dc, old);
        ReleaseDC(app.find, dc);
        width + scale(24, app.dpi)
    }
}

unsafe fn set_bounds(h: HWND, x: i32, y: i32, w: i32, ht: i32) {
    unsafe {
        MoveWindow(h, x, y, w, ht, 1);
    }
}

fn expanded(app: &App) -> bool {
    !app.selection.shown.is_empty()
}

fn working(app: &App) -> bool { app.deletion.is_some() || app.scanning.is_some() }

/// Must match `layout`.
fn compact_client_height(app: &App, width: i32) -> i32 {
    let d = app.dpi;
    let (m, line, gap, btn_h) = (scale(12, d), scale(22, d), scale(8, d), scale(26, d));
    let mut height = m + line + gap + btn_h + gap + btn_h + m;
    if has_status(app) && !inline_status_fits(app, width - 2 * m - scale(150, d) - gap) {
        height += scale(6, d) + scale(18, d);
    }
    if working(app) {
        height += scale(10, d) + gap;
    }
    height
}

fn inline_status_fits(app: &App, available_width: i32) -> bool {
    app.status_inline.get() && (working(app) || unsafe { text_width(app.status, app.font) <= available_width })
}

fn has_status(app: &App) -> bool {
    unsafe { GetWindowTextLengthW(app.status) > 0 }
}

unsafe fn set_status(app: &App, text: &str) {
    unsafe { set_status_at(app, text, working(app)); }
}

unsafe fn set_status_at(app: &App, text: &str, inline: bool) {
    unsafe {
        let shown = has_status(app);
        let was_inline = app.status_inline.replace(inline);
        set_text(app.status, text);
        if shown != has_status(app) || was_inline != inline {
            fit_window(GetParent(app.status), app);
        }
    }
}

fn compact_window_height(app: &App, width: i32) -> i32 {
    let mut frame = RECT::default();
    unsafe { AdjustWindowRectExForDpi(&mut frame, WS_OVERLAPPEDWINDOW, 0, 0, app.dpi as u32) };
    let client_width = width - (frame.right - frame.left);
    compact_client_height(app, client_width) + frame.bottom - frame.top
}

unsafe fn fit_window(hwnd: HWND, app: &App) {
    unsafe {
        let mut progress_area = RECT::default();
        let repaint_progress = !working(app) && IsWindowVisible(app.progress) != 0
            && GetWindowRect(app.progress, &mut progress_area) != 0;
        if repaint_progress {
            MapWindowPoints(std::ptr::null_mut(), hwnd, (&mut progress_area as *mut RECT).cast(), 2);
            SendMessageW(app.progress, PBM_SETMARQUEE, 0, 0);
            ShowWindow(app.progress, SW_HIDE);
        }
        let show = if expanded(app) { SW_SHOW } else { SW_HIDE };
        ShowWindow(app.tree, show);
        ShowWindow(app.delete, if expanded(app) || working(app) { SW_SHOW } else { SW_HIDE });
        let mut rc: RECT = std::mem::zeroed();
        GetWindowRect(hwnd, &mut rc);
        let width = rc.right - rc.left;
        let height = if expanded(app) { (rc.bottom - rc.top).max(scale(520, app.dpi)) } else { compact_window_height(app, width) };
        SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, width, height, SWP_NOMOVE | SWP_NOZORDER);
        let mut cr: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut cr);
        layout(app, cr.right, cr.bottom);
        if repaint_progress {
            RedrawWindow(hwnd, &progress_area, std::ptr::null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN);
        }
    }
}

unsafe fn layout(app: &App, cw: i32, ch: i32) {
    let d = app.dpi;
    let m = scale(12, d);
    let line = scale(22, d);
    let gap = scale(8, d);
    let btn_h = scale(26, d);
    let status_h = scale(18, d);

    let label_w = scale(96, d);
    let browse_w = scale(120, d);
    let mut y = m;

    set_bounds(app.label, m, y + scale(3, d), label_w, line);
    let edit_x = m + label_w;
    let edit_w = cw - edit_x - m - browse_w - gap;
    set_bounds(app.base, edit_x, y, edit_w.max(scale(80, d)), line);
    set_bounds(app.browse, cw - m - browse_w, y, browse_w, line);
    y += line + gap;

    let ly = y + (btn_h - line) / 2;
    let depth_label_w = scale(140, d);
    let num_w = scale(30, d);
    let spin_w = scale(18, d);
    set_bounds(app.depth_label, m, ly + scale(3, d), depth_label_w, line);
    set_bounds(app.depth, m + depth_label_w, ly, num_w, line);
    set_bounds(app.depth_spin, m + depth_label_w + num_w, ly, spin_w, line);
    let hint_x = m + depth_label_w + num_w + spin_w + gap;
    // the "0" only as wide as itself, so a click beside it does nothing
    let zero_w = text_width(app.depth_zero, app.font);
    set_bounds(app.depth_zero, hint_x, ly + scale(3, d), zero_w, line);
    let rest_x = hint_x + zero_w + scale(4, d);
    set_bounds(app.depth_hint, rest_x, ly + scale(3, d), (cw - m - btn_h - gap - rest_x).max(scale(60, d)), line);
    set_bounds(app.settings, cw - m - btn_h, y, btn_h, btn_h);
    y += btn_h + gap;

    let working = working(app);
    let expanded = expanded(app);
    let action_w = if working { Some(progress_button_width(app)) } else { None };
    let find_w = action_w.unwrap_or(scale(150, d));
    set_bounds(app.find, m, y, find_w, btn_h);
    let mut status_x = m + find_w + gap;
    if expanded || working {
        let del_w = action_w.unwrap_or(scale(210, d));
        set_bounds(app.delete, status_x, y, del_w, btn_h);
        status_x += del_w + gap;
    }
    let action_y = y;
    y += btn_h;
    if has_status(app) {
        let status_w = cw - m - status_x;
        if inline_status_fits(app, status_w) {
            set_bounds(app.status, status_x, action_y + (btn_h - status_h) / 2, status_w, status_h);
        } else {
            y += scale(6, d);
            set_bounds(app.status, m, y, cw - 2 * m, status_h);
            y += status_h;
        }
        ShowWindow(app.status, SW_SHOW);
        InvalidateRect(app.status, std::ptr::null(), 1);
    } else {
        ShowWindow(app.status, SW_HIDE);
    }
    y += gap;

    if working {
        set_bounds(app.progress, m, y, cw - 2 * m, scale(10, d));
        y += scale(10, d) + gap;
    }
    if expanded {
        set_bounds(app.tree, m, y, cw - 2 * m, (ch - m - y).max(scale(60, d)));
    }
}

unsafe fn on_click(hwnd: HWND, app: &mut App, id: i32) {
    unsafe {
        // Enter and Esc arrive as IDOK and IDCANCEL through IsDialogMessageW.
        if app.scanning.is_some() {
            match id {
                ID_FIND => pause_scan(app),
                ID_DELETE => cancel_scan(app, false),
                IDCANCEL if IsWindowEnabled(app.delete) != 0 => cancel_scan(app, false),
                _ => {}
            }
            return;
        }
        if app.deletion.is_some() {
            match id {
                ID_FIND => pause_delete(app),
                ID_DELETE => cancel_delete(app, false),
                IDCANCEL if IsWindowEnabled(app.delete) != 0 => cancel_delete(app, false),
                _ => {}
            }
            return;
        }
        match id {
            // Enter in the tree would start a new search and drop the check marks
            IDOK if [app.base, app.depth].contains(&GetFocus()) => do_find(hwnd, app),
            ID_BROWSE => {
                if let Some(dir) = pick_folder(hwnd) {
                    set_base(app, &dir);
                }
            }
            ID_FIND => do_find(hwnd, app),
            ID_DELETE => do_delete(hwnd, app),
            ID_SETTINGS => show_settings(hwnd, app),
            // STN_CLICKED has the same code as BN_CLICKED
            ID_DEPTH_ZERO => {
                SendMessageW(app.depth_spin, UDM_SETPOS32, 0, 0);
                set_text(app.depth, "0");
            }
            _ => {}
        }
    }
}

unsafe fn do_find(hwnd: HWND, app: &mut App) {
    unsafe {
        let tx = app.lang.text();
        let Some(base) = search_base(&get_text(app.base)) else {
            EnableWindow(app.delete, 0);
            set_status(app, tx.choose_base);
            return;
        };
        set_text(app.base, &base);
        scanning::start_scan(hwnd, app, PathBuf::from(base));
    }
}

fn search_base(text: &str) -> Option<String> {
    base_text(Path::new(text))?;
    let path = std::path::absolute(text).ok()?;
    base_text(&path).map(str::to_owned)
}

fn base_text(path: &Path) -> Option<&str> {
    let text = path.to_str()?;
    if text.is_empty() || text.bytes().any(|b| b < 32) {
        return None;
    }
    if !text.starts_with(r"\\?\") && path.components().any(|part| matches!(part,
        std::path::Component::Normal(name) if matches!(name.as_encoded_bytes().last(), Some(b' ' | b'.')))) {
        return None;
    }
    Some(text)
}

unsafe fn set_base(app: &App, path: &Path) {
    unsafe {
        let text = base_text(path);
        set_text(app.base, text.unwrap_or_default());
        if text.is_none() {
            EnableWindow(app.delete, 0);
            set_status(app, app.lang.text().choose_base);
        }
    }
}

fn folder_of(path: &Path) -> &str {
    let Some(text) = base_text(path) else { return "" };
    match path.parent() {
        Some(parent) if path.is_file() => parent.to_str().unwrap_or_default(),
        _ => text,
    }
}

/// 0 or an unreadable value means no limit.
unsafe fn depth_value(app: &App) -> usize {
    unsafe { get_text(app.depth).trim().parse().unwrap_or(0) }
}

fn checked_count(app: &App) -> usize {
    app.selection.count()
}

fn delete_label(app: &App) -> String {
    app.lang.text().delete.replace("{n}", &checked_count(app).to_string()).replace("{t}", &app.selection.shown.len().to_string())
}

fn matches_base(text: &str, base: &Path) -> bool {
    !text.is_empty() && base.as_os_str() == text
}

unsafe fn update_delete(app: &App) {
    unsafe {
        EnableWindow(app.delete, (matches_base(&get_text(app.base), &app.scan_base) && checked_count(app) > 0) as i32);
    }
}

unsafe fn on_box(app: &mut App, item: HTREEITEM) {
    if item == 0 { return; }
    unsafe {
        let Some(index) = tv_param(app.tree, item) else { return };
        let mut painted = true;
        app.selection.toggle(index, |h, state| {
            painted &= tv_set_state(app.tree, h, state);
        });
        if !painted {
            scanning::discard_stale_results(app);
            set_status(app, app.lang.text().scan_failed);
            fit_window(GetParent(app.tree), app);
            return;
        }
        set_text(app.delete, &delete_label(app));
        update_delete(app);
    }
}

unsafe fn tree_hit(tree: HWND) -> (TVHITTESTINFO, POINT) {
    unsafe {
        let pos = GetMessagePos();
        let screen = POINT { x: (pos & 0xFFFF) as i16 as i32, y: ((pos >> 16) & 0xFFFF) as i16 as i32 };
        let mut hit = TVHITTESTINFO { pt: screen, flags: 0, hItem: 0 };
        ScreenToClient(tree, &mut hit.pt);
        SendMessageW(tree, TVM_HITTEST, 0, &mut hit as *mut _ as LPARAM);
        (hit, screen)
    }
}

/// Built from the item names, since the folders in between are not all in `shown`.
unsafe fn item_path(app: &App, item: HTREEITEM) -> PathBuf {
    let mut names = Vec::new();
    let mut cur = item;
    unsafe {
        while tv_next(app.tree, cur, TVGN_PARENT) != 0 {
            names.push(tv_text(app.tree, cur));
            cur = tv_next(app.tree, cur, TVGN_PARENT);
        }
    }
    names.iter().rev().fold(app.scan_base.clone(), |p, n| p.join(n))
}

static MENU_ACTIVE: AtomicBool = AtomicBool::new(false);
static MENU_UPDATE_CLOSE: AtomicBool = AtomicBool::new(false);

unsafe fn track_menu(menu: HMENU, flags: u32, x: i32, y: i32, hwnd: HWND) -> i32 {
    MENU_ACTIVE.store(true, Ordering::Relaxed);
    let cmd = TrackPopupMenu(menu, flags, x, y, 0, hwnd, std::ptr::null());
    MENU_ACTIVE.store(false, Ordering::Relaxed);
    if MENU_UPDATE_CLOSE.swap(false, Ordering::Relaxed) {
        PostMessageW(hwnd, CLOSE_FOR_UPDATE, 0, 0);
        return 0;
    }
    cmd
}

fn ambiguous_folder_name(path: &Path) -> bool {
    path.components().any(|part| matches!(part, std::path::Component::Normal(name)
        if matches!(name.as_encoded_bytes().last(), Some(b'.' | b' '))))
}

fn check_folder(base: &Path, path: &Path) -> std::io::Result<()> {
    let invalid = || std::io::Error::from_raw_os_error(267);
    let relative = path.strip_prefix(base).map_err(|_| invalid())?;
    let mut current = base.to_owned();
    if !bempty_core::plain_directory(base, false)? { return Err(invalid()); }
    for part in relative.components() {
        let std::path::Component::Normal(name) = part else { return Err(invalid()); };
        current.push(name);
        if !bempty_core::plain_directory(&current, false)? { return Err(invalid()); }
    }
    Ok(())
}

fn open_folder(hwnd: HWND, base: &Path, path: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    if ambiguous_folder_name(path) {
        return Err(std::io::Error::from_raw_os_error(123));
    }
    check_folder(base, path)?;
    let path: Vec<u16> = path.join("").as_os_str().encode_wide().chain([0]).collect();
    let verb = wide("open");
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = windows_sys::Win32::UI::Shell::SEE_MASK_FLAG_NO_UI;
    info.hwnd = hwnd;
    info.lpVerb = verb.as_ptr();
    info.lpFile = path.as_ptr();
    info.nShow = SW_SHOWNORMAL;
    if unsafe { ShellExecuteExW(&mut info) } == 0 { return Err(std::io::Error::last_os_error()); }
    Ok(())
}

fn confirmed_missing(base: &Path, path: &Path) -> bool {
    !ambiguous_folder_name(path)
        && path.parent().is_some_and(|parent| check_folder(base, parent).is_ok())
        && matches!(path.symlink_metadata(), Err(e) if matches!(e.raw_os_error(), Some(2 | 3)))
}

unsafe fn open_menu(hwnd: HWND, app: &mut App, item: HTREEITEM, at: POINT) {
    let tx = app.lang.text();
    let open = wide(tx.menu_open);
    let copy = wide(tx.menu_copy_path);
    unsafe {
        SendMessageW(app.tree, TVM_SELECTITEM, TVGN_CARET as WPARAM, item);
        let menu = CreatePopupMenu();
        AppendMenuW(menu, MF_STRING, ID_MENU_OPEN as usize, open.as_ptr());
        AppendMenuW(menu, MF_STRING, ID_MENU_COPY_PATH as usize, copy.as_ptr());
        let cmd = track_menu(menu, TPM_RETURNCMD | TPM_TOPALIGN, at.x, at.y, hwnd);
        DestroyMenu(menu);
        let path = item_path(app, item);
        if cmd == ID_MENU_OPEN {
            if let Err(error) = open_folder(hwnd, &app.scan_base, &path) {
                let missing = matches!(error.raw_os_error(), Some(2 | 3));
                let reason = match error.raw_os_error() {
                    Some(123) if ambiguous_folder_name(&path) => tx.open_ambiguous.to_owned(),
                    Some(267) => tx.open_not_directory.to_owned(),
                    _ => delete_reason(&DeleteError::Io(error), tx),
                };
                let rows = [reason, path.display().to_string()];
                let extras = ModalExtras { default: IDOK, ..Default::default() };
                modal(hwnd, app.dpi, app.font, tx.open_failed, &rows, &extras, &[(IDOK, tx.loc_close)], &mut |_| true);
                if missing && confirmed_missing(&app.scan_base, &path) {
                    scanning::remove_missing(hwnd, app, path);
                }
            }
        } else if cmd == ID_MENU_COPY_PATH {
            copy_to_clipboard(hwnd, &path.display().to_string());
        }
    }
}

/// The clipboard owns the memory once it accepts it.
unsafe fn copy_to_clipboard(hwnd: HWND, text: &str) {
    let w = wide(text);
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return;
        }
        EmptyClipboard();
        let mem = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2);
        if !mem.is_null() {
            let dst = GlobalLock(mem) as *mut u16;
            if !dst.is_null() {
                std::ptr::copy_nonoverlapping(w.as_ptr(), dst, w.len());
                GlobalUnlock(mem);
            }
            if SetClipboardData(CF_UNICODETEXT, mem).is_null() {
                GlobalFree(mem);
            }
        }
        CloseClipboard();
    }
}

/// The tree has no checkbox handling of its own; boxes go to `on_box`.
unsafe fn on_notify(hwnd: HWND, app: &mut App, lparam: LPARAM) -> LRESULT {
    unsafe {
        let hdr = &*(lparam as *const NMHDR);
        if hdr.idFrom == ID_DELETE as usize && hdr.code == NM_CUSTOMDRAW && !working(app) {
            return draw_delete_button(app, &*(lparam as *const NMCUSTOMDRAW));
        }
        if hdr.idFrom != ID_TREE as usize {
            return 0;
        }
        if working(app) { return 0; }
        match hdr.code {
            NM_CLICK | NM_DBLCLK => {
                let (hit, _) = tree_hit(app.tree);
                if hit.flags & TVHT_ONITEMSTATEICON != 0 {
                    on_box(app, hit.hItem);
                    return 1;
                }
                0
            }
            NM_RCLICK => {
                let (hit, screen) = tree_hit(app.tree);
                if hit.flags & TVHT_ONITEM != 0 {
                    open_menu(hwnd, app, hit.hItem, screen);
                    return 1;
                }
                0
            }
            TVN_KEYDOWN => {
                let key = std::ptr::read_unaligned(lparam as *const NMTVKEYDOWN);
                if key.wVKey == VK_SPACE {
                    on_box(app, tv_next(app.tree, 0, TVGN_CARET));
                    return 1;
                }
                0
            }
            _ => 0,
        }
    }
}

unsafe fn draw_delete_button(app: &App, cd: &NMCUSTOMDRAW) -> LRESULT {
    if cd.dwDrawStage != CDDS_PREPAINT {
        return CDRF_DODEFAULT as LRESULT;
    }
    let d = app.dpi;
    let disabled = cd.uItemState & CDIS_DISABLED != 0;
    let pressed = cd.uItemState & CDIS_SELECTED != 0;
    let hdc = cd.hdc;
    let mut rc = cd.rc;
    unsafe {
        let theme = open_theme(app.delete, "Button", d);
        if theme != 0 {
            let state = if disabled {
                PBS_DISABLED
            } else if pressed {
                PBS_PRESSED
            } else if cd.uItemState & CDIS_HOT != 0 {
                PBS_HOT
            } else {
                PBS_NORMAL
            };
            DrawThemeBackground(theme, hdc, BP_PUSHBUTTON, state, &rc, std::ptr::null());
            CloseThemeData(theme);
        } else {
            let mut r = rc;
            DrawFrameControl(hdc, &mut r, DFC_BUTTON, DFCS_BUTTONPUSH | if pressed { DFCS_PUSHED } else { 0 } | if disabled { DFCS_INACTIVE } else { 0 });
        }

        if !disabled {
            let pen = CreatePen(PS_SOLID, scale(1, d).max(1), danger_red());
            let old_pen = SelectObject(hdc, pen);
            let old_brush = SelectObject(hdc, GetStockObject(NULL_BRUSH));
            let corner = scale(8, d);
            RoundRect(hdc, rc.left, rc.top, rc.right, rc.bottom, corner, corner);
            SelectObject(hdc, old_brush);
            SelectObject(hdc, old_pen);
            DeleteObject(pen);
        }

        let label = app.lang.text().delete.replace("{t}", &app.selection.shown.len().to_string());
        let (head, tail) = label.split_once("{n}").unwrap_or((&label, ""));
        let count = checked_count(app).to_string();
        let normal = match (is_dark_theme(), disabled) {
            (true, false) => DARK_TEXT,
            (true, true) => DARK_GREY_TEXT,
            (false, false) => GetSysColor(COLOR_BTNTEXT),
            (false, true) => GetSysColor(COLOR_GRAYTEXT),
        };
        let parts = [(head, normal), (count.as_str(), if disabled { normal } else { danger_red() }), (tail, normal)];
        let old_font = SelectObject(hdc, app.font);
        SetBkMode(hdc, TRANSPARENT as i32);
        let widths: Vec<SIZE> = parts
            .iter()
            .map(|(text, _)| {
                let w: Vec<u16> = text.encode_utf16().collect();
                let mut size = SIZE { cx: 0, cy: 0 };
                GetTextExtentPoint32W(hdc, w.as_ptr(), w.len() as i32, &mut size);
                size
            })
            .collect();
        let total: i32 = widths.iter().map(|s| s.cx).sum();
        let mut x = rc.left + (rc.right - rc.left - total) / 2;
        let y = rc.top + (rc.bottom - rc.top - widths[0].cy) / 2;
        for ((text, color), size) in parts.iter().zip(&widths) {
            let w: Vec<u16> = text.encode_utf16().collect();
            SetTextColor(hdc, *color);
            TextOutW(hdc, x, y, w.as_ptr(), w.len() as i32);
            x += size.cx;
        }
        SelectObject(hdc, old_font);

        if cd.uItemState & CDIS_FOCUS != 0 && cd.uItemState & CDIS_SHOWKEYBOARDCUES != 0 {
            let inset = scale(3, d);
            rc.left += inset;
            rc.top += inset;
            rc.right -= inset;
            rc.bottom -= inset;
            DrawFocusRect(hdc, &rc);
        }
    }
    CDRF_SKIPDEFAULT as LRESULT
}

unsafe fn do_delete(hwnd: HWND, app: &mut App) {
    unsafe {
        let tx = app.lang.text();
        if !matches_base(&get_text(app.base), &app.scan_base) { return; }
        let checked = app.selection.checked_paths();
        if checked.is_empty() {
            return;
        }
        let n = checked.len();
        let rows = [app.scan_base.display().to_string(), plural(if app.direct { tx.confirm_direct } else { tx.confirm }, n)];
        let (verb, default) = if app.direct { (tx.delete_for_good, IDCANCEL) } else { (tx.confirm_ok, IDOK) };
        let extras = ModalExtras { default, ..Default::default() };
        if modal(hwnd, app.dpi, app.font, tx.confirm_caption, &rows, &extras, &[(IDOK, verb), (IDCANCEL, tx.cancel)], &mut |_| true) != IDOK {
            return;
        }
        deletion::start_delete(hwnd, app, checked);
    }
}

struct DeleteCompletion {
    n: usize,
    left: usize,
    notice: Option<DeleteError>,
    failed: Vec<(PathBuf, DeleteError)>,
    cancelled: bool,
    used_admin: bool,
    checked: Vec<PathBuf>,
    roots: Vec<PathBuf>,
}

unsafe fn finish_delete(hwnd: HWND, app: &mut App, checked: Vec<PathBuf>, roots: Vec<PathBuf>, failed: Vec<(PathBuf, DeleteError)>, cancelled: bool, used_admin: bool, notice: Option<DeleteError>) {
    let completion = DeleteCompletion {
        n: checked.len(), left: 0, notice,
        failed,
        cancelled, used_admin, checked, roots,
    };
    unsafe { scanning::start_after_delete(hwnd, app, completion); }
}

fn retryable(error: &DeleteError) -> bool {
    matches!(error, DeleteError::Io(e) | DeleteError::Subfolder(_, e) if e.kind() == std::io::ErrorKind::PermissionDenied)
}

unsafe fn retry_delete(hwnd: HWND, app: &mut App, completion: &mut DeleteCompletion) -> bool {
    unsafe {
        let tx = app.lang.text();
        if completion.cancelled || completion.used_admin || completion.roots.is_empty() || is_elevated() {
            return false;
        }
        let roots: Snapshot = completion.roots.iter().cloned().collect();
        let denied: Snapshot = completion.failed.iter()
            .filter(|(p, e)| retryable(e) && p.ancestors().any(|q| roots.contains(q)))
            .map(|(p, _)| p.clone()).collect();
        if !denied.is_empty() {
            let retry: Vec<_> = denied.iter().filter(|p| !p.ancestors().skip(1).any(|q| denied.contains(q))).cloned().collect();
            let (params, submitted) = match admin_arguments(&app.scan_base, &retry, &app.known, app.hidden) {
                Ok(params) => params,
                Err(error) => {
                    completion.notice = Some(error);
                    return false;
                }
            };
            let mut rows = paragraphs(&plural(tx.retry_admin, retry.len()));
            rows.insert(0, app.scan_base.display().to_string());
            let extras = ModalExtras { default: IDCANCEL, shield: IDOK, ..Default::default() };
            if modal(hwnd, app.dpi, app.font, tx.admin_caption, &rows, &extras, &[(IDOK, tx.delete_for_good), (IDCANCEL, tx.cancel)], &mut |_| true) == IDOK {
                if let Some(process) = delete_elevated(hwnd, &params) {
                    completion.failed.retain(|(p, e)| !retryable(e) || !denied.contains(p));
                    deletion::watch_admin(hwnd, app, std::mem::take(&mut completion.checked), submitted, process, std::mem::take(&mut completion.failed));
                    return true;
                }
            }
        }
        false
    }
}

/// Called only once the refreshed tree is fully built and its selection has been restored.
unsafe fn complete_delete(hwnd: HWND, app: &mut App, completion: DeleteCompletion) {
    unsafe {
        let tx = app.lang.text();
        let DeleteCompletion { n, left, notice, failed, cancelled, used_admin, checked, .. } = completion;
        if cancelled {
            set_status(app, &tx.cancelled.replace("{n}", &(n - left).to_string()).replace("{t}", &left.to_string()));
            fit_window(hwnd, app);
            return;
        }
        if let Some(error) = &notice {
            if left == 0 && failed.is_empty() {
                let reason = delete_reason(error, tx);
                set_status(app, &reason);
                fit_window(hwnd, app);
                modal(hwnd, app.dpi, app.font, tx.failed_title, &[reason], &ModalExtras::default(), &[(IDOK, tx.loc_close)], &mut |_| true);
                return;
            }
        }
        if left > 0 || !failed.is_empty() {
            let mut failed: Vec<_> = failed.into_iter().map(|(p, e)| (p, delete_reason(&e, tx))).collect();
            if failed.is_empty() {
                let reason = if used_admin { tx.admin_failed } else { tx.err_unknown };
                failed = checked.into_iter().map(|p| (p, reason.to_string())).collect();
            }
            let direct = app.direct || used_admin;
            let (path, reason) = &failed[0];
            let forms = if direct { tx.not_deleted } else { tx.not_recycled };
            set_status(app, &plural(forms, left.max(1)).replace("{e}", reason).replace("{p}", &path.display().to_string()));
            fit_window(hwnd, app);
            let extras = ModalExtras { default: IDOK, ..Default::default() };
            modal(hwnd, app.dpi, app.font, tx.failed_title, &failure_rows(&failed, direct, notice.as_ref(), tx), &extras, &[(IDOK, tx.loc_close)], &mut |_| true);
            return;
        }
        set_status_at(app, &plural(if app.direct || used_admin { tx.deleted } else { tx.moved }, n), true);
        if app.close_after {
            close_window(hwnd, app);
            return;
        }
        fit_window(hwnd, app);
    }
}

const FAILED_SHOWN: usize = 10;

fn failure_rows(failed: &[(PathBuf, String)], direct: bool, notice: Option<&DeleteError>, tx: &Text) -> Vec<String> {
    let mut rows = Vec::new();
    if let Some(error) = notice { rows.push(delete_reason(error, tx)); }
    if let [(path, reason)] = failed {
        let head = if direct { tx.failed_deleted_one } else { tx.failed_recycled_one };
        rows.extend([head.to_owned(), path.display().to_string(), reason.clone()]);
        return rows;
    }
    rows.push(tx.failed_many.replace("{n}", &failed.len().to_string()));
    let mut shown = 0;
    let mut remaining = 2 * FAILED_SHOWN;
    for (path, reason) in failed.iter().take(FAILED_SHOWN) {
        let row = format!("{}\n{reason}", path.display());
        let lines = row.lines().map(|line| line.chars().count().div_ceil(50)).sum::<usize>();
        if shown != 0 && lines > remaining { break; }
        rows.push(row);
        shown += 1;
        remaining = remaining.saturating_sub(lines);
    }
    if failed.len() > shown {
        rows.push(tx.failed_more.replace("{n}", &(failed.len() - shown).to_string()));
    }
    rows
}

fn delete_reason(e: &DeleteError, tx: &Text) -> String {
    use std::io::ErrorKind;
    match e {
        DeleteError::RecyclePathTooLong => tx.err_recycle_length.into(),
        DeleteError::ArgumentLimit => tx.admin_limit.into(),
        DeleteError::AdminFailed => tx.admin_failed.into(),
        DeleteError::UnsafeName => tx.err_unsafe_name.to_string(),
        DeleteError::NotEmpty => tx.err_not_empty.to_string(),
        DeleteError::Unknown => tx.err_unknown.to_string(),
        DeleteError::Shell(code) => tx.err_os.replace("{n}", &format!("0x{:08X}", *code as u32)),
        DeleteError::Io(e) => match (e.raw_os_error(), e.kind()) {
            (Some(32 | 33), _) => tx.err_in_use.to_string(),
            (Some(145), _) => tx.err_not_empty.to_string(),
            (_, ErrorKind::PermissionDenied) => tx.err_access.to_string(),
            (_, ErrorKind::NotFound) => tx.err_not_found.to_string(),
            (Some(code), _) => tx.err_os.replace("{n}", &code.to_string()),
            _ => tx.err_unknown.to_string(),
        },
        DeleteError::Subfolder(path, e) => {
            let text = match (e.raw_os_error(), e.kind()) {
                (Some(32 | 33), _) => tx.err_sub_in_use,
                (_, ErrorKind::PermissionDenied) => tx.err_sub_access,
                _ => tx.err_sub_os,
            };
            text.replace("{n}", &e.raw_os_error().unwrap_or_default().to_string()).replace("{p}", &path.display().to_string())
        }
    }
}

unsafe fn update_status(app: &App) {
    let tx = app.lang.text();
    let msg = if app.unreadable > 0 {
        tx.unreadable.replace("{n}", &app.unreadable.to_string())
    } else if app.selection.shown.is_empty() {
        tx.none_found.to_string()
    } else {
        String::new()
    };
    unsafe { set_status(app, &msg) };
}

unsafe fn show_settings(hwnd: HWND, app: &mut App) {
    let tx = app.lang.text();
    let checked = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };
    let close_after = wide(tx.menu_close_after);
    let direct = wide(tx.menu_direct);
    let hidden = wide(tx.menu_hidden);
    app.integrated = shell_is_registered();
    let context = wide(if app.integrated { tx.menu_ctx_remove } else { tx.menu_ctx_add });
    let location = wide(tx.menu_location);
    let language = wide(tx.menu_language);
    let german = wide("Deutsch");
    let english = wide("English");
    let theme_label = wide(tx.menu_theme);
    let theme_names = [wide(tx.theme_system), wide(tx.theme_light), wide(tx.theme_dark)];
    let about = wide(tx.menu_about);
    let updates = update_texts(app);
    unsafe {
        let menu = CreatePopupMenu();
        let langs = CreatePopupMenu();
        let themes = CreatePopupMenu();
        AppendMenuW(menu, MF_STRING | checked(app.hidden), ID_MENU_HIDDEN as usize, hidden.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(menu, MF_STRING | checked(app.close_after), ID_MENU_CLOSEAFTER as usize, close_after.as_ptr());
        AppendMenuW(menu, MF_STRING | checked(app.direct), ID_MENU_DIRECT as usize, direct.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(menu, MF_STRING, ID_MENU_CONTEXT as usize, context.as_ptr());
        AppendMenuW(menu, MF_STRING, ID_MENU_LOCATION as usize, location.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(langs, MF_STRING, ID_MENU_DE as usize, german.as_ptr());
        AppendMenuW(langs, MF_STRING, ID_MENU_EN as usize, english.as_ptr());
        let lang_id = if app.lang == Lang::De { ID_MENU_DE } else { ID_MENU_EN };
        CheckMenuRadioItem(langs, ID_MENU_DE as u32, ID_MENU_EN as u32, lang_id as u32, MF_BYCOMMAND);
        let mut theme_id = ID_MENU_SYSTEM;
        for ((theme, id), name) in [(Theme::System, ID_MENU_SYSTEM), (Theme::Light, ID_MENU_LIGHT), (Theme::Dark, ID_MENU_DARK)].iter().zip(&theme_names) {
            AppendMenuW(themes, MF_STRING, *id as usize, name.as_ptr());
            if app.theme == *theme {
                theme_id = *id;
            }
        }
        CheckMenuRadioItem(themes, ID_MENU_SYSTEM as u32, ID_MENU_DARK as u32, theme_id as u32, MF_BYCOMMAND);
        AppendMenuW(menu, MF_POPUP, themes as usize, theme_label.as_ptr());
        AppendMenuW(menu, MF_POPUP, langs as usize, language.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(menu, MF_STRING | checked(app.updates.automatic), ID_MENU_UPDATE_AUTO as usize, wide(updates.automatic).as_ptr());
        AppendMenuW(menu, MF_STRING, ID_MENU_UPDATE as usize, wide(updates.check).as_ptr());
        AppendMenuW(menu, MF_STRING, ID_MENU_ABOUT as usize, about.as_ptr());

        let mut rc: RECT = std::mem::zeroed();
        GetWindowRect(app.settings, &mut rc);
        let cmd = track_menu(menu, TPM_RETURNCMD | TPM_RIGHTALIGN | TPM_TOPALIGN, rc.right, rc.bottom, hwnd);
        DestroyMenu(menu);

        match cmd {
            ID_MENU_CLOSEAFTER => app.close_after = !app.close_after,
            ID_MENU_DIRECT => app.direct = !app.direct,
            ID_MENU_HIDDEN => app.hidden = !app.hidden,
            ID_MENU_CONTEXT => toggle_context(hwnd, app),
            ID_MENU_LOCATION => show_location(hwnd, app),
            ID_MENU_UPDATE_AUTO => {
                app.updates.automatic = !app.updates.automatic;
                check_if_due(hwnd, app);
            }
            ID_MENU_UPDATE => check_now(hwnd, app),
            ID_MENU_ABOUT => show_about(hwnd, app),
            ID_MENU_DE => set_language(hwnd, app, Lang::De),
            ID_MENU_EN => set_language(hwnd, app, Lang::En),
            ID_MENU_SYSTEM | ID_MENU_LIGHT | ID_MENU_DARK => {
                app.theme = match cmd {
                    ID_MENU_SYSTEM => Theme::System,
                    ID_MENU_LIGHT => Theme::Light,
                    _ => Theme::Dark,
                };
                apply_theme(hwnd, app);
            }
            _ => {}
        }
    }
}

unsafe fn show_about(hwnd: HWND, app: &App) {
    let tx = app.lang.text();
    let version = env!("CARGO_PKG_VERSION");
    let version = version.strip_suffix(".0").unwrap_or(version);
    let rows = [format!("{APP_NAME} {version}"), tx.about_text.to_string(), String::new(), "\u{a9} 2027 ".to_string(), "\u{2615} ".to_string()];
    let links = [(2, tx.about_source, "https://github.com/Bolle1987/bempty/releases"), (3, "Bolle", "https://github.com/Bolle1987"), (4, tx.about_donate, tx.donate_url)];
    unsafe {
        modal(hwnd, app.dpi, app.font, tx.menu_about, &rows, &ModalExtras { card: true, links: &links, link_text: Some(tx), default: IDCANCEL, ..Default::default() }, &[(IDCANCEL, tx.loc_close)], &mut |_| true);
    }
}

unsafe fn toggle_context(hwnd: HWND, app: &mut App) {
    let tx = app.lang.text();
    unsafe {
        let ok = if app.integrated {
            shell_unregister()
        } else {
            let Some(name) = ask_name(hwnd, app, tx.ctx_default) else { return };
            shell_register(&name)
        };
        app.integrated = shell_is_registered();
        set_status(app, if !ok { tx.ctx_failed } else if app.integrated { tx.ctx_added } else { tx.ctx_removed });
    }
}

/// Also offers to rename a context menu entry to the default name of the new language.
unsafe fn set_language(hwnd: HWND, app: &mut App, lang: Lang) {
    if app.lang == lang {
        return;
    }
    app.lang = lang;
    let tx = lang.text();
    unsafe {
        apply_texts(app);
        let Some(old) = shell_name() else { return };
        if old == tx.ctx_default {
            return;
        }
        let rows = [tx.ctx_switch.replace("{old}", &old).replace("{new}", tx.ctx_default)];
        let extras = ModalExtras { default: IDOK, ..Default::default() };
        let buttons = [(IDOK, tx.ctx_switch_ok), (IDCANCEL, tx.ctx_switch_keep)];
        if modal(hwnd, app.dpi, app.font, tx.ctx_switch_title, &rows, &extras, &buttons, &mut |_| true) == IDOK {
            set_status(app, if shell_register(tx.ctx_default) { tx.ctx_renamed } else { tx.ctx_failed });
        }
    }
}

const CLOSE_FOR_UPDATE: u32 = WM_APP + 1;

unsafe fn set_text(h: HWND, s: &str) {
    let w = wide(s);
    unsafe {
        SetWindowTextW(h, w.as_ptr());
    }
}

unsafe fn get_text(h: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(h);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        let n = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16(&buf[..n as usize]).unwrap_or_default()
    }
}

// State image indexes of the tree's own checkbox images (see make_check_images).
const BOX_UNCHECKED: u32 = 1;
const BOX_CHECKED: u32 = 2;
const BOX_GREY: u32 = 3;
const BOX_GREY_CHECKED: u32 = 4;
const BOX_GREY_MIXED: u32 = 5;

/// Order: blank, unchecked, checked, then grey empty, checked and mixed.
unsafe fn make_check_images(tree: HWND, dpi: i32) -> HIMAGELIST {
    unsafe {
        let theme = open_theme(tree, "Button", dpi);
        let mut size = SIZE { cx: scale(13, dpi), cy: scale(13, dpi) };
        if theme != 0 {
            GetThemePartSize(theme, std::ptr::null_mut(), BP_CHECKBOX, CBS_UNCHECKEDNORMAL, std::ptr::null(), TS_DRAW, &mut size);
        }
        let (cx, cy) = (size.cx + scale(4, dpi), size.cy);
        let bg = if is_dark_theme() { DARK_FIELD } else { GetSysColor(COLOR_WINDOW) };
        let mut cell = CheckCell::new(cx, cy, bg);
        if size.cx < 5 || size.cy < 5 || cell.mem.is_null() || cell.brush.is_null() {
            if theme != 0 { CloseThemeData(theme); }
            return 0;
        }
        let left = (cx - size.cx) / 2;
        let mut draw = |part_state: i32, frame_state: u32| {
            cell.draw(|mem| {
                if part_state == 0 { return true; }
                let mut r = RECT { left, top: 0, right: left + size.cx, bottom: size.cy };
                if theme != 0 {
                    DrawThemeBackground(theme, mem, BP_CHECKBOX, part_state, &r, std::ptr::null()) >= 0
                } else {
                    DrawFrameControl(mem, &mut r, DFC_BUTTON, frame_state) != 0
                }
            })
        };
        let blank = draw(0, 0);
        let unchecked = draw(CBS_UNCHECKEDNORMAL, DFCS_BUTTONCHECK);
        let checked = draw(CBS_CHECKEDNORMAL, DFCS_BUTTONCHECK | DFCS_CHECKED);
        let mixed = draw(CBS_MIXEDNORMAL, DFCS_BUTTON3STATE | DFCS_CHECKED);
        if theme != 0 {
            CloseThemeData(theme);
        }

        let (Some(blank), Some(unchecked), Some(checked), Some(mixed)) = (blank, unchecked, checked, mixed) else { return 0 };
        let bg_luma = luma(bg & 0xFF, (bg >> 8) & 0xFF, (bg >> 16) & 0xFF) as i32;
        let grey_box: Vec<u8> = unchecked
            .chunks_exact(4)
            .flat_map(|p| {
                let l = luma(p[2] as u32, p[1] as u32, p[0] as u32) as i32;
                let g = (l + (bg_luma - l) / 2) as u8;
                [g, g, g, 255]
            })
            .collect();
        let mark = if is_dark_theme() { 0xD0 } else { 0x40 };
        let inset = (size.cx / 6).max(2);
        let inner = RECT { left: left + inset, top: inset, right: left + size.cx - inset, bottom: size.cy - inset };
        let grey_checked = with_mark(&grey_box, &checked, cx, inner, mark);
        let grey_mixed = with_mark(&grey_box, &mixed, cx, inner, mark);
        // the theme draws the checked box in a fixed blue; take the Windows accent colour instead
        let checked = match accent_color(is_dark_theme()) {
            Some(accent) => recolor(&checked, ((inner.top * cx + inner.left) * 4) as usize, accent, bg),
            None => checked,
        };

        let list = ImageList_Create(cx, cy, ILC_COLOR24, 6, 0);
        if list == 0 { return 0; }
        for px in [&blank, &unchecked, &checked, &grey_box, &grey_checked, &grey_mixed] {
            if !cell.add_to(list, px) {
                ImageList_Destroy(list);
                return 0;
            }
        }
        SendMessageW(tree, TVM_SETIMAGELIST, TVSIL_STATE as WPARAM, list);
        list
    }
}

/// The further a pixel is from the fill colour, the more it counts as mark, which keeps smoothed edges.
fn with_mark(base: &[u8], marked: &[u8], cx: i32, inner: RECT, mark: u8) -> Vec<u8> {
    let at = |x: i32, y: i32| ((y * cx + x) * 4) as usize;
    let lum = |px: &[u8], i: usize| luma(px[i + 2] as u32, px[i + 1] as u32, px[i] as u32) as i32;
    let fill = lum(marked, at(inner.left, inner.top));
    let mut spread = 1;
    for y in inner.top..inner.bottom {
        for x in inner.left..inner.right {
            spread = spread.max((lum(marked, at(x, y)) - fill).abs());
        }
    }
    let mut out = base.to_vec();
    for y in inner.top..inner.bottom {
        for x in inner.left..inner.right {
            let i = at(x, y);
            let m = (lum(marked, i) - fill).abs() * 255 / spread;
            for c in 0..3 {
                out[i + c] = ((out[i + c] as i32 * (255 - m) + mark as i32 * m) / 255) as u8;
            }
        }
    }
    out
}

struct CheckCell {
    mem: HDC,
    info: BITMAPINFO,
    brush: HBRUSH,
    cx: i32,
    cy: i32,
}

impl CheckCell {
    unsafe fn new(cx: i32, cy: i32, bg: u32) -> CheckCell {
        let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = cx;
        info.bmiHeader.biHeight = -cy; // top-down rows
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        info.bmiHeader.biCompression = BI_RGB;
        unsafe { CheckCell { mem: CreateCompatibleDC(std::ptr::null_mut()), info, brush: CreateSolidBrush(bg), cx, cy } }
    }

    /// The theme leaves the alpha of the background at 0, which an image list would show as white.
    unsafe fn draw(&mut self, paint: impl FnOnce(HDC) -> bool) -> Option<Vec<u8>> {
        unsafe {
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(self.mem, &self.info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if bmp.is_null() { return None; }
            let old = SelectObject(self.mem, bmp);
            if old.is_null() || bits.is_null() {
                if !old.is_null() { SelectObject(self.mem, old); }
                DeleteObject(bmp);
                return None;
            }
            if FillRect(self.mem, &RECT { left: 0, top: 0, right: self.cx, bottom: self.cy }, self.brush) == 0 || !paint(self.mem) || GdiFlush() == 0 {
                SelectObject(self.mem, old);
                DeleteObject(bmp);
                return None;
            }
            let mut px = std::slice::from_raw_parts(bits as *const u8, (self.cx * self.cy * 4) as usize).to_vec();
            for p in px.chunks_exact_mut(4) {
                p[3] = 255;
            }
            SelectObject(self.mem, old);
            DeleteObject(bmp);
            Some(px)
        }
    }

    unsafe fn add_to(&mut self, list: HIMAGELIST, px: &[u8]) -> bool {
        unsafe {
            let mut bits: *mut c_void = std::ptr::null_mut();
            let bmp = CreateDIBSection(self.mem, &self.info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if bmp.is_null() { return false; }
            if bits.is_null() {
                DeleteObject(bmp);
                return false;
            }
            std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u8, px.len());
            let index = ImageList_Add(list, bmp, std::ptr::null_mut());
            DeleteObject(bmp);
            index >= 0
        }
    }
}

impl Drop for CheckCell {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.brush);
            DeleteDC(self.mem);
        }
    }
}

/// AccentPalette holds eight RGBA colours from lightest to darkest, the accent fourth.
fn accent_color(dark: bool) -> Option<[u8; 3]> {
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent");
    let name = wide("AccentPalette");
    let mut palette = [0u8; 32];
    let mut size = palette.len() as u32;
    let st = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_BINARY, std::ptr::null_mut(), palette.as_mut_ptr().cast(), &mut size) };
    if st != 0 || size < 32 {
        return None;
    }
    let i = (if dark { 1 } else { 4 }) * 4;
    Some([palette[i], palette[i + 1], palette[i + 2]])
}

/// Pixels that do not lie between the fill and `bg` keep their colour, such as the check mark.
fn recolor(px: &[u8], fill_at: usize, to: [u8; 3], bg: u32) -> Vec<u8> {
    let lum = |b: i32, g: i32, r: i32| (r * 30 + g * 59 + b * 11) / 100;
    let fill = [px[fill_at] as i32, px[fill_at + 1] as i32, px[fill_at + 2] as i32];
    let target = [to[2] as i32, to[1] as i32, to[0] as i32]; // as BGR
    let back = lum(((bg >> 16) & 0xFF) as i32, ((bg >> 8) & 0xFF) as i32, (bg & 0xFF) as i32);
    let span = lum(fill[0], fill[1], fill[2]) - back;
    let mut out = px.to_vec();
    if span == 0 {
        return out;
    }
    for p in out.chunks_exact_mut(4) {
        let w = ((lum(p[0] as i32, p[1] as i32, p[2] as i32) - back) * 256 / span).clamp(0, 256);
        for c in 0..3 {
            p[c] = (p[c] as i32 + (target[c] - fill[c]) * w / 256).clamp(0, 255) as u8;
        }
    }
    out
}

fn luma(r: u32, g: u32, b: u32) -> u32 {
    (r * 30 + g * 59 + b * 11) / 100
}

unsafe fn tv_insert(tree: HWND, parent: HTREEITEM, text: &str, param: isize, state: u32) -> HTREEITEM {
    let text_w = wide(text);
    let mut ins: TVINSERTSTRUCTW = unsafe { std::mem::zeroed() };
    ins.hParent = parent;
    ins.hInsertAfter = TVI_LAST;
    ins.Anonymous.item = TVITEMW {
        mask: TVIF_TEXT | TVIF_PARAM | TVIF_STATE, pszText: text_w.as_ptr() as PWSTR, lParam: param,
        stateMask: TVIS_STATEIMAGEMASK, state: state << 12, ..Default::default()
    };
    unsafe { SendMessageW(tree, TVM_INSERTITEMW, 0, &ins as *const _ as LPARAM) }
}

unsafe fn tv_next(tree: HWND, item: HTREEITEM, flag: u32) -> HTREEITEM {
    unsafe { SendMessageW(tree, TVM_GETNEXTITEM, flag as WPARAM, item) }
}

unsafe fn tv_set_state(tree: HWND, item: HTREEITEM, state: u32) -> bool {
    let it = TVITEMW { mask: TVIF_HANDLE | TVIF_STATE, hItem: item, stateMask: TVIS_STATEIMAGEMASK, state: state << 12, ..Default::default() };
    unsafe { SendMessageW(tree, TVM_SETITEMW, 0, &it as *const _ as LPARAM) != 0 }
}

unsafe fn tv_text(tree: HWND, item: HTREEITEM) -> String {
    let mut buf = [0u16; 260];
    let mut it = TVITEMW { mask: TVIF_HANDLE | TVIF_TEXT, hItem: item, pszText: buf.as_mut_ptr(), cchTextMax: buf.len() as i32, ..Default::default() };
    unsafe { SendMessageW(tree, TVM_GETITEMW, 0, &mut it as *mut _ as LPARAM) };
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

unsafe fn tv_param(tree: HWND, item: HTREEITEM) -> Option<usize> {
    let mut it = TVITEMW { mask: TVIF_HANDLE | TVIF_PARAM, hItem: item, ..Default::default() };
    let ok = unsafe { SendMessageW(tree, TVM_GETITEMW, 0, &mut it as *mut _ as LPARAM) };
    (ok != 0).then_some(it.lParam as usize)
}

#[derive(Clone, Copy, PartialEq)]
enum Theme {
    System,
    Light,
    Dark,
}

impl Theme {
    fn code(self) -> &'static str {
        match self {
            Theme::System => "system",
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }
    fn from_code(s: &str) -> Option<Theme> {
        match s {
            "system" => Some(Theme::System),
            "light" => Some(Theme::Light),
            "dark" => Some(Theme::Dark),
            _ => None,
        }
    }
}

// COLORREF, 0x00BBGGRR
const DARK_BG: u32 = 0x00202020;
const DARK_FIELD: u32 = 0x002B2B2B;
const DARK_TEXT: u32 = 0x00FFFFFF;
const DARK_GREY_TEXT: u32 = 0x00A0A0A0;
const DARK_LINE: u32 = 0x00505050;

// global: the name prompt has its own window procedure
static DARK: AtomicBool = AtomicBool::new(false);

fn is_dark_theme() -> bool {
    DARK.load(Ordering::Relaxed)
}

fn danger_red() -> u32 {
    if is_dark_theme() { DANGER_RED_DARK } else { DANGER_RED }
}

/// Created once and never deleted.
fn dark_brush(field: bool) -> HBRUSH {
    static BG: OnceLock<usize> = OnceLock::new();
    static FIELD: OnceLock<usize> = OnceLock::new();
    let (cell, colour) = if field { (&FIELD, DARK_FIELD) } else { (&BG, DARK_BG) };
    *cell.get_or_init(|| unsafe { CreateSolidBrush(colour) } as usize) as HBRUSH
}

/// None leaves the message to Windows (always in the light theme).
unsafe fn dark_colors(hwnd: HWND, msg: u32, wparam: WPARAM) -> Option<LRESULT> {
    if !is_dark_theme() {
        return None;
    }
    let hdc = wparam as HDC;
    unsafe {
        match msg {
            WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
                SetTextColor(hdc, DARK_TEXT);
                SetBkColor(hdc, DARK_BG);
                Some(dark_brush(false) as LRESULT)
            }
            WM_CTLCOLOREDIT => {
                SetTextColor(hdc, DARK_TEXT);
                SetBkColor(hdc, DARK_FIELD);
                Some(dark_brush(true) as LRESULT)
            }
            WM_ERASEBKGND => {
                let mut rc: RECT = std::mem::zeroed();
                GetClientRect(hwnd, &mut rc);
                FillRect(hdc, &rc, dark_brush(false));
                Some(1)
            }
            _ => None,
        }
    }
}

fn system_is_dark() -> bool {
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let name = wide("AppsUseLightTheme");
    let mut value: u32 = 1;
    let mut size = 4u32;
    let st = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&mut value as *mut u32).cast(), &mut size)
    };
    st == 0 && value == 0
}

/// An undocumented uxtheme function by ordinal. Menus and scroll bars only turn dark through these
/// (since Windows 10 1809); a missing one is simply skipped.
unsafe fn uxtheme_fn(ordinal: usize) -> Option<unsafe extern "system" fn() -> isize> {
    let name = wide("uxtheme.dll");
    unsafe {
        let lib = GetModuleHandleW(name.as_ptr());
        if lib.is_null() {
            return None;
        }
        GetProcAddress(lib, ordinal as *const u8)
    }
}

/// SetPreferredAppMode and FlushMenuThemes
unsafe fn set_app_mode(dark: bool) {
    unsafe {
        if let Some(f) = uxtheme_fn(135) {
            let set_mode: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(f);
            set_mode(if dark { 2 } else { 3 }); // force dark, force light
        }
        if let Some(f) = uxtheme_fn(136) {
            let flush: unsafe extern "system" fn() = std::mem::transmute(f);
            flush();
        }
    }
}

unsafe fn theme_window(hwnd: HWND, dark: bool) {
    unsafe {
        if let Some(f) = uxtheme_fn(133) {
            let allow: unsafe extern "system" fn(HWND, i32) -> i32 = std::mem::transmute(f);
            allow(hwnd, dark as i32);
        }
        let on = dark as i32;
        DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, (&on as *const i32).cast(), 4);
    }
}

/// None restores the default one.
unsafe fn set_control_theme(h: HWND, name: Option<&str>) {
    unsafe {
        match name {
            Some(n) => {
                let w = wide(n);
                SetWindowTheme(h, w.as_ptr(), std::ptr::null());
            }
            None => {
                SetWindowTheme(h, std::ptr::null(), std::ptr::null());
            }
        }
    }
}

unsafe fn open_theme(hwnd: HWND, class: &str, dpi: i32) -> isize {
    unsafe {
        if is_dark_theme() {
            let name = wide(&format!("DarkMode_Explorer::{class}"));
            let theme = OpenThemeDataForDpi(hwnd, name.as_ptr(), dpi as u32);
            if theme != 0 {
                return theme;
            }
        }
        let name = wide(class);
        OpenThemeDataForDpi(hwnd, name.as_ptr(), dpi as u32)
    }
}

fn theme_is_dark(theme: Theme) -> bool {
    match theme {
        Theme::System => system_is_dark(),
        Theme::Light => false,
        Theme::Dark => true,
    }
}

unsafe fn apply_theme(hwnd: HWND, app: &mut App) {
    let on = theme_is_dark(app.theme);
    DARK.store(on, Ordering::Relaxed);
    app.theme_revision = app.theme_revision.wrapping_add(1);
    unsafe {
        set_app_mode(on);
        theme_window(hwnd, on);
        let button = if on { Some("DarkMode_Explorer") } else { None };
        for h in [app.browse, app.find, app.delete, app.settings, app.depth_spin] {
            set_control_theme(h, button);
        }
        for h in [app.base, app.depth] {
            set_control_theme(h, if on { Some("DarkMode_CFD") } else { None });
        }
        // The sunken 3D edge has no dark variant; in the dark theme the thin border alone frames the
        // fields and the tree.
        for h in [app.base, app.depth] {
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
            let ex = if on { ex & !(WS_EX_CLIENTEDGE as isize) } else { ex | WS_EX_CLIENTEDGE as isize };
            SetWindowLongPtrW(h, GWL_EXSTYLE, ex);
            SetWindowPos(h, std::ptr::null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
        }
        let images = theme_tree(app.tree, app.dpi);
        if images != 0 { ImageList_Destroy(std::mem::replace(&mut app.state_images, images)); }
        SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
        RedrawWindow(hwnd, std::ptr::null(), std::ptr::null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN);
    }
}

/// The caller owns the previous image list.
unsafe fn theme_tree(tree: HWND, dpi: i32) -> HIMAGELIST {
    let on = is_dark_theme();
    unsafe {
        let ex = GetWindowLongPtrW(tree, GWL_EXSTYLE);
        SetWindowLongPtrW(tree, GWL_EXSTYLE, if on { ex & !(WS_EX_CLIENTEDGE as isize) } else { ex | WS_EX_CLIENTEDGE as isize });
        SetWindowPos(tree, std::ptr::null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
        set_control_theme(tree, Some(if on { "DarkMode_Explorer" } else { "Explorer" }));
        let (bk, text, lines) = if on { (DARK_FIELD as isize, DARK_TEXT as isize, DARK_LINE as isize) } else { (-1, -1, CLR_DEFAULT) };
        SendMessageW(tree, TVM_SETBKCOLOR, 0, bk);
        SendMessageW(tree, TVM_SETTEXTCOLOR, 0, text);
        SendMessageW(tree, TVM_SETLINECOLOR, 0, lines);
        make_check_images(tree, dpi)
    }
}

const IID_IFILEDIALOG: GUID = GUID::from_u128(0x42f85136_db7e_439c_85f1_e4075d135fc8);
const DIALOG_SHOW: usize = 3;
const DIALOG_SET_OPTIONS: usize = 9;
const DIALOG_GET_OPTIONS: usize = 10;
const DIALOG_GET_RESULT: usize = 20;
const ITEM_GET_DISPLAY_NAME: usize = 5;
const COM_RELEASE: usize = 2;

struct ComPtr(*mut c_void);

impl ComPtr {
    fn from_call(status: HRESULT, pointer: *mut c_void) -> Option<ComPtr> {
        (status >= 0 && !pointer.is_null()).then(|| ComPtr(pointer))
    }
    unsafe fn method<F: Copy>(&self, index: usize) -> F {
        unsafe {
            let vtable = *self.0.cast::<*const *const c_void>();
            std::mem::transmute_copy(&*vtable.add(index))
        }
    }
}

impl Drop for ComPtr {
    fn drop(&mut self) {
        unsafe { self.method::<unsafe extern "system" fn(*mut c_void) -> u32>(COM_RELEASE)(self.0) };
    }
}

unsafe fn pick_folder(owner: HWND) -> Option<PathBuf> {
    unsafe {
        let mut pointer = std::ptr::null_mut();
        let status = CoCreateInstance(&FileOpenDialog, std::ptr::null_mut(), CLSCTX_INPROC_SERVER, &IID_IFILEDIALOG, &mut pointer);
        let dialog = ComPtr::from_call(status, pointer)?;

        let mut options = 0u32;
        dialog.method::<unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT>(DIALOG_GET_OPTIONS)(dialog.0, &mut options);
        dialog.method::<unsafe extern "system" fn(*mut c_void, u32) -> HRESULT>(DIALOG_SET_OPTIONS)(dialog.0, options | FOS_PICKFOLDERS | FOS_DONTADDTORECENT);

        if dialog.method::<unsafe extern "system" fn(*mut c_void, HWND) -> HRESULT>(DIALOG_SHOW)(dialog.0, owner) < 0 {
            return None;
        }

        let mut item_ptr = std::ptr::null_mut();
        let item = ComPtr::from_call(dialog.method::<unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT>(DIALOG_GET_RESULT)(dialog.0, &mut item_ptr), item_ptr)?;

        let mut text: PWSTR = std::ptr::null_mut();
        let st = item.method::<unsafe extern "system" fn(*mut c_void, i32, *mut PWSTR) -> HRESULT>(ITEM_GET_DISPLAY_NAME)(item.0, SIGDN_FILESYSPATH, &mut text);
        if st < 0 || text.is_null() {
            return None;
        }
        let path = wide_ptr_path(text);
        CoTaskMemFree(text.cast());
        Some(path)
    }
}

fn exe_path() -> String {
    std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default()
}

fn shell_command(exe: &str) -> String {
    format!("\"{exe}\" \"%1\"")
}

fn shell_is_registered() -> bool {
    shell_name().is_some()
}

fn shell_name() -> Option<String> {
    let path = std::env::current_exe().ok()?;
    if !owns_command(path.to_str()?) { return None; }
    shell_default(REG_KEY).filter(|name| !name.is_empty())
}

fn owns_command(exe: &str) -> bool {
    shell_default(&format!(r"{REG_KEY}\command")).is_some_and(|command| {
        let expected = wide(&shell_command(exe));
        let actual = wide(&command);
        unsafe { windows_sys::Win32::Globalization::CompareStringOrdinal(actual.as_ptr(), -1, expected.as_ptr(), -1, 1) == 2 }
    })
}

fn shell_default(sub: &str) -> Option<String> {
    let key = wide(sub);
    let mut size = 0;
    unsafe {
        if RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), std::ptr::null(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), &mut size) != 0 {
            return None;
        }
        let mut buf = vec![0u16; size as usize / 2 + 1];
        size = (buf.len() * 2) as u32;
        if RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), std::ptr::null(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut size) != 0 {
            return None;
        }
        String::from_utf16(buf[..size as usize / 2].strip_suffix(&[0])?).ok().filter(|s| !s.contains('\0'))
    }
}

unsafe fn create_key(parent: HKEY, sub: &str) -> Option<(HKEY, bool)> {
    let mut h = std::ptr::null_mut();
    let mut disposition = 0;
    let st = unsafe { RegCreateKeyExW(parent, wide(sub).as_ptr(), 0, std::ptr::null(), 0, KEY_READ | KEY_WRITE, std::ptr::null(), &mut h, &mut disposition) };
    (st == 0).then_some((h, disposition == REG_CREATED_NEW_KEY))
}

unsafe fn set_default(h: HKEY, value: &str) -> bool {
    let data = wide(value);
    unsafe { RegSetValueExW(h, std::ptr::null(), 0, REG_SZ, data.as_ptr() as *const u8, (data.len() * 2) as u32) == 0 }
}

unsafe fn set_value(h: HKEY, name: &str, value: &str) -> bool {
    let name_w = wide(name);
    let data = wide(value);
    unsafe { RegSetValueExW(h, name_w.as_ptr(), 0, REG_SZ, data.as_ptr() as *const u8, (data.len() * 2) as u32) == 0 }
}

fn shell_register(name: &str) -> bool {
    let Ok(path) = std::env::current_exe() else { return false };
    let Some(exe) = path.to_str() else { return false };
    unsafe {
        let Some((key, created)) = create_key(HKEY_CURRENT_USER, REG_KEY) else { return false };
        let ok = if !created {
            owns_command(exe) && set_default(key, name)
        } else if set_value(key, "Icon", exe) && set_default(key, name) {
            if let Some((cmd, new_cmd)) = create_key(key, "command") {
                let written = new_cmd && set_default(cmd, &shell_command(exe));
                RegCloseKey(cmd);
                if new_cmd && !written { RegDeleteKeyW(key, wide("command").as_ptr()); }
                written
            } else { false }
        } else { false };
        RegCloseKey(key);
        if created && !ok { RegDeleteKeyW(HKEY_CURRENT_USER, wide(REG_KEY).as_ptr()); }
        ok
    }
}

fn shell_unregister() -> bool {
    let Ok(path) = std::env::current_exe() else { return false };
    if !path.to_str().is_some_and(owns_command) { return false; }
    unsafe {
        let cmd = wide(&format!(r"{REG_KEY}\command"));
        RegDeleteKeyW(HKEY_CURRENT_USER, cmd.as_ptr()) == 0
            && RegDeleteKeyW(HKEY_CURRENT_USER, wide(REG_KEY).as_ptr()) == 0
    }
}
