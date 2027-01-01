// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use super::*;
use crate::release_ui::{self, Check, CheckError, Outcome, Program};
use crate::release_note::ReleaseNote;
use std::sync::mpsc::{Receiver, channel};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;

pub(super) const UPDATE_TIMER: usize = 4;
const PROGRAM: Program = Program { name: APP_NAME, repository: "bempty", version: env!("CARGO_PKG_VERSION") };

#[derive(Default)]
pub(super) struct Updates {
    pub(super) automatic: bool,
    background: Option<Check>,
    note: Option<(ReleaseNote, Receiver<Outcome>)>,
}

impl Updates {
    pub(super) fn new(automatic: bool) -> Self {
        Updates { automatic, background: None, note: None }
    }
}

pub(super) fn update_texts(app: &App) -> &'static release_ui::Texts {
    release_ui::texts(app.lang == Lang::De)
}

fn start_check() -> Check {
    let thread = unsafe { GetCurrentThreadId() };
    Check::start(PROGRAM, move || unsafe {
        PostThreadMessageW(thread, WM_NULL, 0, 0);
    })
}

pub(super) unsafe fn check_if_due(hwnd: HWND, app: &mut App) {
    if !app.updates.automatic {
        unsafe { KillTimer(hwnd, UPDATE_TIMER) };
        app.updates.background = None;
        app.updates.note = None;
        return;
    }
    if app.updates.background.is_some() || !release_ui::reserve(&app.config_dir, release_ui::now()) {
        return;
    }
    app.updates.note = None;
    if unsafe { SetTimer(hwnd, UPDATE_TIMER, 500, None) } != 0 {
        app.updates.background = Some(start_check());
    }
}

pub(super) unsafe fn poll_update(hwnd: HWND, app: &mut App) {
    unsafe {
        if app.updates.background.as_ref().is_some_and(|check| !check.is_finished()) {
            return;
        }
        if app.updates.automatic && IsWindowEnabled(hwnd) == 0 {
            SetTimer(hwnd, UPDATE_TIMER, 500, None);
            return;
        }
        KillTimer(hwnd, UPDATE_TIMER);
        if !app.updates.automatic {
            app.updates.background = None;
            app.updates.note = None;
            return;
        }
        if let Some(clicked) = app.updates.note.as_ref().and_then(|(_, click)| click.try_recv().ok()) {
            app.updates.note = None;
            match clicked {
                Ok(Some(_)) => open_releases(hwnd, app),
                Err(error @ CheckError::OtherKey(_, true)) => show_key_warning(hwnd, app, error),
                _ => {}
            }
            return;
        }
        let Some(outcome) = app.updates.background.take().and_then(|check| check.take()) else { return };
        let tx = update_texts(app);
        let (title, text) = match &outcome {
            Ok(Some(version)) => (tx.offer_title, tx.note(PROGRAM, version)),
            Err(CheckError::OtherKey(_, true)) => (tx.other_key_title, tx.other_key_note.to_owned()),
            _ => return,
        };
        let (sender, click) = channel();
        let window = hwnd as usize;
        app.updates.note = ReleaseNote::show(APP_NAME, title, &text, move || {
            if sender.send(outcome).is_ok() {
                PostMessageW(window as HWND, WM_TIMER, UPDATE_TIMER, 0);
            }
        }).map(|note| (note, click));
    }
}

unsafe fn show_key_warning(hwnd: HWND, app: &App, error: CheckError) {
    let tx = update_texts(app);
    let Some((label, url)) = tx.fingerprint_link(error) else { return };
    let (title, message) = tx.failure(error);
    unsafe {
        let mut rows = paragraphs(&message);
        let links = [(rows.len(), label, url)];
        rows.push(String::new());
        let extras = ModalExtras {
            warning: Some(title), links: &links, link_text: Some(app.lang.text()), default: IDCANCEL, ..Default::default()
        };
        modal(hwnd, app.dpi, app.font, APP_NAME, &rows, &extras, &[(IDCANCEL, tx.close)], &mut |_| true);
    }
}

unsafe fn offer(hwnd: HWND, app: &App, version: &str) {
    let tx = update_texts(app);
    let buttons = [(IDOK, tx.open), (IDCANCEL, tx.later)];
    unsafe {
        if show(hwnd, app, tx.offer_title, tx.offer(PROGRAM, version), None, &buttons, IDOK) == IDOK {
            open_releases(hwnd, app);
        }
    }
}

unsafe fn open_releases(hwnd: HWND, app: &App) {
    let address = PROGRAM.releases_url();
    unsafe {
        if !open_web_link(hwnd, &address) {
            let close = update_texts(app).close;
            show(hwnd, app, APP_NAME, format!("{}\n\n{address}", app.lang.text().link_failed), None, &[(IDCANCEL, close)], IDCANCEL);
        }
    }
}

pub(super) unsafe fn check_now(hwnd: HWND, app: &mut App) {
    let tx = update_texts(app);
    unsafe {
        KillTimer(hwnd, UPDATE_TIMER);
        app.updates.note = None;
        loop {
            let check = app.updates.background.take().unwrap_or_else(|| {
                release_ui::remember(&app.config_dir, release_ui::now());
                start_check()
            });
            if show(hwnd, app, tx.check, tx.searching.to_owned(), Some(&check), &[(IDCANCEL, tx.cancel)], IDCANCEL) != IDOK {
                return;
            }
            match check.take() {
                None => return,
                Some(Ok(Some(version))) => return offer(hwnd, app, &version),
                Some(Ok(None)) => {
                    show(hwnd, app, tx.latest_title, tx.latest(PROGRAM), None, &[(IDCANCEL, tx.close)], IDCANCEL);
                    return;
                }
                Some(Err(error @ CheckError::OtherKey(..))) => return show_key_warning(hwnd, app, error),
                Some(Err(error)) => {
                    let (title, message) = tx.failure(error);
                    let buttons = [(IDRETRY, tx.retry), (IDCANCEL, tx.close)];
                    if show(hwnd, app, title, message, None, &buttons, IDRETRY) != IDRETRY {
                        return;
                    }
                }
            }
        }
    }
}

unsafe fn show(hwnd: HWND, app: &App, title: &str, text: String, wait: Option<&Check>, buttons: &[(i32, &str)], default: i32) -> i32 {
    unsafe { modal(hwnd, app.dpi, app.font, title, &paragraphs(&text), &ModalExtras { default, wait, ..Default::default() }, buttons, &mut |_| true) }
}
