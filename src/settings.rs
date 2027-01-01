// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use super::{
    APP_NAME, AllowSetForegroundWindow, App, ARG_WINDOW, DARK, DeleteObject, DestroyWindow,
    GetDpiForSystem, GetWindowRect, HWND, IDCANCEL, IDNO, IDOK, IDRETRY, ID_LOC_MOVE, ID_LOC_OPEN, IsIconic, IsZoomed,
    Lang, MAX_DEPTH, MB_ICONERROR, MB_ICONWARNING, MB_OK, MessageBoxW, ModalExtras,
    RECT, SW_SHOWNORMAL, ShellExecuteW, Text, Theme, depth_value, get_text, make_font, modal,
    paragraphs, theme_is_dark, wide,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum SettingsError {
    TargetAppeared,
    TargetDisappeared,
}

impl std::fmt::Display for SettingsError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            SettingsError::TargetAppeared => "target settings appeared",
            SettingsError::TargetDisappeared => "target settings disappeared",
        })
    }
}

impl std::error::Error for SettingsError {}

pub(super) fn settings_reason(e: &std::io::Error, tx: &Text) -> String {
    if let Some(own) = e.get_ref().and_then(|r| r.downcast_ref::<SettingsError>()) {
        return match own {
            SettingsError::TargetAppeared => tx.err_appeared,
            SettingsError::TargetDisappeared => tx.err_disappeared,
        }
        .to_string();
    }
    if e.kind() == std::io::ErrorKind::InvalidData { tx.err_invalid.to_string() } else { e.to_string() }
}

pub(super) fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf))
}

fn appdata_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join(APP_NAME)
}

pub(super) unsafe fn show_location(hwnd: HWND, app: &mut App) {
    let tx = app.lang.text();
    let Some(exe_dir) = exe_dir() else { return };
    let dir = app.config_dir.clone();
    let portable = dir == exe_dir;
    let rows = [format!("{}\n{}", if portable { tx.loc_portable } else { tx.loc_installed }, dir.join(CONFIG_FILE).display())];
    let buttons = [(ID_LOC_OPEN, tx.loc_open), (ID_LOC_MOVE, if portable { tx.loc_to_appdata } else { tx.loc_to_portable }), (IDCANCEL, tx.loc_close)];
    unsafe {
        let choice = modal(hwnd, app.dpi, app.font, tx.loc_title, &rows, &ModalExtras { default: IDCANCEL, ..Default::default() }, &buttons, &mut |id| {
            if id == ID_LOC_OPEN {
                let verb = wide("open");
                let path = wide(&dir.display().to_string());
                ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), path.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL);
                return false;
            }
            true
        });
        if choice != ID_LOC_MOVE {
            return;
        }
        let target = if portable { appdata_dir() } else { exe_dir.clone() };
        let existing = match Config::settings_at(&target) {
            Ok(existing) => existing,
            Err(e) => {
                let text = wide(&tx.loc_failed.replace("{e}", &format!("{}\n{}", target.join(CONFIG_FILE).display(), settings_reason(&e, tx))));
                let caption = wide(APP_NAME);
                MessageBoxW(hwnd, text.as_ptr(), caption.as_ptr(), MB_OK | MB_ICONERROR);
                return;
            }
        };
        let rows = if existing {
            let mut rows = paragraphs(&tx.loc_existing.replace("{p}", &target.display().to_string()));
            rows.push(tx.loc_restart.to_string());
            rows
        } else {
            vec![tx.loc_copy_to.replace("{p}", &target.display().to_string())]
        };
        let buttons = if existing {
            vec![(IDOK, tx.loc_take_current), (IDNO, tx.loc_use_existing), (IDCANCEL, tx.cancel)]
        } else {
            vec![(IDOK, tx.loc_confirm_ok), (IDCANCEL, tx.cancel)]
        };
        let default = if existing { IDCANCEL } else { IDOK };
        let choice = modal(hwnd, app.dpi, app.font, tx.loc_confirm_title, &rows, &ModalExtras { default, ..Default::default() }, &buttons, &mut |_| true);
        if choice != IDOK && !(existing && choice == IDNO) { return; }
        match save_config(app).and_then(|()| switch_settings(&dir, &target, &exe_dir, portable, choice == IDOK, existing)) {
            Ok(()) => {
                app.updates = super::Updates::new(app.updates.automatic);
                let mut rc: RECT = std::mem::zeroed();
                let place = (IsZoomed(hwnd) == 0 && IsIconic(hwnd) == 0 && GetWindowRect(hwnd, &mut rc) != 0)
                    .then(|| format!("{ARG_WINDOW}{},{},{}", rc.left, rc.top, rc.right - rc.left));
                loop {
                    match std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args(&place).spawn()) {
                        Ok(child) => {
                            app.config_readonly = true;
                            AllowSetForegroundWindow(child.id());
                            DestroyWindow(hwnd);
                            return;
                        }
                        Err(e) => {
                            let rows = paragraphs(&tx.restart_failed.replace("{e}", &e.to_string()));
                            let buttons = [(IDRETRY, tx.retry), (IDCANCEL, tx.cancel)];
                            let extras = ModalExtras { default: IDRETRY, ..Default::default() };
                            if modal(hwnd, app.dpi, app.font, tx.loc_title, &rows, &extras, &buttons, &mut |_| true) != IDRETRY {
                                return;
                            }
                        }
                    }
                }
            }
            Err(e) => {
                let text = wide(&tx.loc_failed.replace("{e}", &settings_reason(&e, tx)));
                let caption = wide(APP_NAME);
                MessageBoxW(hwnd, text.as_ptr(), caption.as_ptr(), MB_OK | MB_ICONERROR);
            }
        }
    }
}

pub(super) fn switch_settings(from: &Path, to: &Path, program: &Path, portable: bool, copy: bool, replace: bool) -> std::io::Result<()> {
    let existing = Config::settings_at(to)?;
    if copy && existing && !replace {
        return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, SettingsError::TargetAppeared));
    }
    if !copy && !existing {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, SettingsError::TargetDisappeared));
    }
    if copy {
        move_settings(from, to, program, portable, existing)?;
        crate::release_ui::carry_check(from, to);
        Ok(())
    } else {
        set_marker_line(program, if portable { Some(LINE_FIXED) } else { None })
    }
}

fn migration_dir(dir: &Path) -> std::io::Result<PathBuf> {
    let archive = dir.join(format!("bempty-migration-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()));
    std::fs::create_dir(&archive)?;
    Ok(archive)
}

fn install_new(staged: &Path, target: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::MoveFileW;
    let encode = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let source = encode(staged);
    let destination = encode(target);
    if unsafe { MoveFileW(source.as_ptr(), destination.as_ptr()) } != 0 {
        return Ok(());
    }
    let error = std::io::Error::last_os_error();
    if error.kind() == std::io::ErrorKind::AlreadyExists {
        return Err(std::io::Error::new(error.kind(), SettingsError::TargetAppeared));
    }
    Err(error)
}

fn move_settings(from: &Path, to: &Path, program: &Path, portable: bool, existing: bool) -> std::io::Result<()> {
    let text = Config::read_valid(&from.join(CONFIG_FILE))?;
    std::fs::create_dir_all(to)?;
    let to = std::fs::canonicalize(to)?;
    let target = to.join(CONFIG_FILE);
    let archive = migration_dir(&to)?;
    let staged = archive.join(CONFIG_FILE);
    let backup = archive.join("previous.ini");
    let mut keep_backup = false;
    let result = (|| {
        write_config_in(&archive, &text)?;
        if existing {
            std::fs::write(&backup, Config::read_valid(&target)?)?;
            std::fs::rename(&staged, &target)?;
        } else {
            install_new(&staged, &target)?;
        }
        if let Err(e) = set_marker_line(program, if portable { Some(LINE_FIXED) } else { None }) {
            let unchanged = std::fs::read_to_string(&target).is_ok_and(|value| value == text);
            if existing && (!unchanged || std::fs::rename(&backup, &target).is_err()) {
                keep_backup = true;
                return Err(std::io::Error::new(e.kind(), format!("{e}\n{}", backup.display())));
            }
            if !existing && unchanged { std::fs::remove_file(&target)?; }
            return Err(e);
        }
        Ok(())
    })();
    if result.is_err() { let _ = std::fs::remove_file(&staged); }
    if !keep_backup {
        if existing { let _ = std::fs::remove_file(&backup); }
        let _ = std::fs::remove_dir(&archive);
    }
    result
}

fn lock_portable_marker(dir: &Path) -> std::io::Result<std::fs::File> {
    crate::portable_marker::lock_file(&dir.join("portable.dat.lock"))
}

pub(super) fn set_marker_line(dir: &Path, line: Option<&str>) -> std::io::Result<()> {
    let _marker_lock = lock_portable_marker(dir)?;
    set_marker_line_unlocked(dir, line)
}

fn set_marker_line_unlocked(dir: &Path, line: Option<&str>) -> std::io::Result<()> {
    let path = dir.join(PORTABLE_MARKER);
    let old = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e),
    };
    let own = |l: &[u8]| l.eq_ignore_ascii_case(LINE_FIXED.as_bytes()) || l.eq_ignore_ascii_case(LINE_MOVING.as_bytes());
    crate::atomic_file::write(&path, &crate::portable_marker::replace(&old, own, line))
}

pub(super) fn take_over() -> bool {
    let Some(exe_dir) = exe_dir() else { return true };
    let Ok(bytes) = std::fs::read(exe_dir.join(PORTABLE_MARKER)) else { return true };
    if !marker_has_line(&bytes, LINE_MOVING) {
        return true;
    }
    let source = exe_dir.join(CONFIG_FILE);
    let appdata = appdata_dir();
    let (lang, theme) = std::fs::read_to_string(&source).map(|t| Config::parse(&t)).map_or((Lang::system(), Theme::System), |c| (c.lang, c.theme));
    let tx = lang.text();
    let ask = || {
        let question = tx.takeover_question.replace("{p}", &exe_dir.display().to_string()).replace("{t}", &appdata.display().to_string());
        DARK.store(theme_is_dark(theme), Ordering::Relaxed);
        unsafe {
            let dpi = GetDpiForSystem() as i32;
            let font = make_font("Segoe UI", -(10 * dpi / 72));
            let extras = ModalExtras { default: IDOK, ..Default::default() };
            let buttons = [(IDOK, tx.takeover_ok), (IDCANCEL, tx.takeover_skip)];
            let choice = modal(std::ptr::null_mut(), dpi, font, tx.takeover_title, &paragraphs(&question), &extras, &buttons, &mut |_| true);
            let answer = if choice == 0 { Err(std::io::Error::last_os_error()) } else { Ok(choice == IDOK) };
            DeleteObject(font);
            answer
        }
    };
    let Err(failed) = crate::takeover::run(source.is_file(), ask, |accept| take_over_in(&exe_dir, &appdata, accept)) else { return true };
    super::installer_window::on_close(|| std::process::exit(1));
    let message = failed.message(APP_NAME, &settings_reason(&failed.error, tx), |de, en| if lang == Lang::De { de } else { en });
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(&message).as_ptr(), wide(APP_NAME).as_ptr(), MB_OK | MB_ICONWARNING) };
    false
}

pub(super) fn take_over_in(program: &Path, appdata: &Path, accept: bool) -> std::io::Result<()> {
    let _marker_lock = lock_portable_marker(program)?;
    match std::fs::read(program.join(PORTABLE_MARKER)) {
        Ok(bytes) if !marker_has_line(&bytes, LINE_MOVING) => return Ok(()),
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    }
    if !accept {
        return set_marker_line_unlocked(program, Some(LINE_FIXED));
    }
    let text = Config::read_valid(&program.join(CONFIG_FILE))?;
    std::fs::create_dir_all(appdata)?;
    let target = appdata.join(CONFIG_FILE);
    let archive = migration_dir(appdata)?;
    let staged = archive.join(CONFIG_FILE);
    let result = (|| {
        std::fs::write(&staged, text)?;
        match std::fs::copy(&target, archive.join("previous.ini")) {
            Ok(_) => {},
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {},
            Err(e) => return Err(e),
        }
        std::fs::rename(&staged, &target)?;
        set_marker_line_unlocked(program, Some(LINE_FIXED))
    })();
    if let Err(e) = result {
        // Keep the original and staged data for recovery; the caller must not start the GUI.
        return Err(std::io::Error::new(e.kind(), format!("{e}\n{}", archive.display())));
    }
    crate::release_ui::carry_check(program, appdata);
    if !archive.join("previous.ini").exists() {
        let _ = std::fs::remove_dir(&archive);
    }
    Ok(())
}

pub(super) const CONFIG_FILE: &str = "bempty.ini";

pub(super) const PORTABLE_MARKER: &str = "portable.dat";

pub(super) const LINE_FIXED: &str = "bempty-fixed";

pub(super) const LINE_MOVING: &str = "bempty-moving";

pub(super) fn marker_is_portable(bytes: &[u8]) -> bool {
    !marker_has_line(bytes, LINE_FIXED) && !marker_has_line(bytes, LINE_MOVING)
}

pub(super) fn marker_has_line(bytes: &[u8], line: &str) -> bool {
    crate::portable_marker::lines(bytes).any(|l| l.eq_ignore_ascii_case(line.as_bytes()))
}

pub(super) fn runs_portable(exe_dir: &Path) -> bool {
    let marker = exe_dir.join(PORTABLE_MARKER);
    marker.is_file() && std::fs::read(&marker).map_or(true, |b| marker_is_portable(&b))
}

pub(super) struct Config {
    pub(super) depth: usize,
    pub(super) close_after: bool,
    pub(super) direct: bool,
    pub(super) hidden: bool,
    pub(super) lang: Lang,
    pub(super) theme: Theme,
    pub(super) last_base: String,
    pub(super) update_auto: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config { depth: 0, close_after: false, direct: false, hidden: false, lang: Lang::system(), theme: Theme::System, last_base: String::new(), update_auto: false }
    }
}

impl Config {
    pub(super) fn dir() -> PathBuf {
        if let Some(exe_dir) = exe_dir() {
            if runs_portable(&exe_dir) {
                return exe_dir;
            }
        }
        appdata_dir()
    }
    fn read_valid(path: &Path) -> std::io::Result<String> {
        let text = std::fs::read_to_string(path)?;
        if Self::valid(&text) {
            Ok(text)
        } else {
            Err(std::io::ErrorKind::InvalidData.into())
        }
    }
    pub(super) fn settings_at(dir: &Path) -> std::io::Result<bool> {
        match Self::read_valid(&dir.join(CONFIG_FILE)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Ok(_) => Ok(true),
            Err(e) => Err(e),
        }
    }
    fn valid(text: &str) -> bool {
        let mut found = false;
        for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') { continue; }
            let Some((key, value)) = line.split_once('=') else { return false };
            let value = value.trim();
            let valid = match key.trim() {
                "close_after" | "direct" | "hidden" | "update_auto" => matches!(value, "0" | "1"),
                "lang" => Lang::from_code(value).is_some(),
                "theme" => Theme::from_code(value).is_some(),
                "depth" => value.parse::<usize>().is_ok_and(|n| n <= MAX_DEPTH),
                "last_base" => !value.contains('\0'),
                "" => false,
                _ => continue,
            };
            if !valid { return false; }
            found = true;
        }
        found
    }
    pub(super) fn load() -> std::io::Result<Self> {
        Self::load_in(&Self::dir())
    }
    pub(super) fn load_in(dir: &Path) -> std::io::Result<Self> {
        match Self::read_valid(&dir.join(CONFIG_FILE)) {
            Ok(text) => Ok(Self::parse(&text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }
    fn parse(text: &str) -> Self {
        let mut c = Config::default();
        for line in text.trim_start_matches('\u{feff}').lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            match k.trim() {
                "depth" => c.depth = v.trim().parse::<usize>().unwrap_or(0).min(MAX_DEPTH),
                "close_after" => c.close_after = v.trim() == "1",
                "direct" => c.direct = v.trim() == "1",
                "hidden" => c.hidden = v.trim() == "1",
                "lang" => c.lang = Lang::from_code(v.trim()).unwrap_or(c.lang),
                "theme" => c.theme = Theme::from_code(v.trim()).unwrap_or(c.theme),
                "last_base" => c.last_base = v.to_string(),
                "update_auto" => c.update_auto = v.trim() == "1",
                _ => {}
            }
        }
        c
    }
}

pub(super) unsafe fn save_config(app: &App) -> std::io::Result<()> {
    if app.config_readonly { return Ok(()); }
    unsafe {
        let cfg = Config {
            depth: depth_value(app),
            close_after: app.close_after,
            direct: app.direct,
            hidden: app.hidden,
            lang: app.lang,
            theme: app.theme,
            last_base: super::base_text(Path::new(&get_text(app.base))).unwrap_or_default().to_owned(),
            update_auto: app.updates.automatic,
        };
        let dir = &app.config_dir;
        let body = format!(
            "depth={}\nclose_after={}\ndirect={}\nhidden={}\nlang={}\ntheme={}\nupdate_auto={}\nlast_base={}\n",
            cfg.depth,
            cfg.close_after as u8,
            cfg.direct as u8,
            cfg.hidden as u8,
            cfg.lang.code(),
            cfg.theme.code(),
            cfg.update_auto as u8,
            cfg.last_base
        );
        write_config_in(dir, &body)
    }
}

pub(super) fn write_config_in(dir: &Path, body: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    crate::atomic_file::write(&dir.join(CONFIG_FILE), body.as_bytes())
}
