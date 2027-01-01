// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use super::{
    App, CloseHandle, DELETE_TIMER, EnableWindow, GWL_STYLE, GetWindowLongPtrW, HWND, KillTimer,
    SW_SHOW, SendMessageW, SetFocus, SetTimer, SetWindowLongPtrW, ShowWindow, WPARAM, finish_delete, fit_window,
    set_status, set_text,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::ffi::c_void;
use bempty_core::{DeleteError, Snapshot, plan, topmost};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use windows_sys::Win32::UI::Controls::{PBM_SETMARQUEE, PBM_SETPOS, PBM_SETRANGE32, PBS_MARQUEE};
use windows_sys::Win32::Foundation::{WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};

#[derive(Default)]
pub(super) struct JobControl {
    paused: Mutex<bool>,
    wake: Condvar,
    cancelled: AtomicBool,
    completed: AtomicUsize,
    total: AtomicUsize,
}

impl JobControl {
    pub(super) fn cancel(&self) {
        let _paused = self.paused.lock().unwrap();
        self.cancelled.store(true, Ordering::Release);
        self.wake.notify_all();
    }

    pub(super) fn ready(&self) -> bool {
        let mut paused = self.paused.lock().unwrap();
        while *paused && !self.cancelled.load(Ordering::Acquire) {
            paused = self.wake.wait(paused).unwrap();
        }
        !self.cancelled.load(Ordering::Acquire)
    }

    pub(super) fn is_cancelled(&self) -> bool { self.cancelled.load(Ordering::Acquire) }

    pub(super) fn is_paused(&self) -> bool { *self.paused.lock().unwrap() }

    pub(super) fn toggle_pause(&self) -> bool {
        let mut paused = self.paused.lock().unwrap();
        *paused = !*paused;
        self.wake.notify_all();
        *paused
    }
}

pub(super) struct DeleteJob {
    pub(super) control: Arc<JobControl>,
    run: DeleteRun,
    checked: Vec<PathBuf>,
    roots: Vec<PathBuf>,
    close: bool,
}

enum DeleteRun {
    Worker(mpsc::Receiver<Vec<(PathBuf, DeleteError)>>),
    Admin(AdminProcess, Vec<(PathBuf, DeleteError)>),
}

struct AdminProcess(isize);

impl Drop for AdminProcess {
    fn drop(&mut self) { unsafe { CloseHandle(self.0 as *mut c_void); } }
}

fn delete_paths(paths: &[PathBuf], direct: bool, known: &Snapshot, skip_hidden: bool, control: &JobControl) -> Vec<(PathBuf, DeleteError)> {
    control.total.store(paths.len(), Ordering::Release);
    let mut failed = Vec::new();
    for path in paths {
        // The shell call for the current folder finishes before pausing or cancelling.
        if !control.ready() { break; }
        failed.extend(bempty_core::delete_selected(std::slice::from_ref(path), direct, known, skip_hidden, || control.is_cancelled()));
        if control.is_cancelled() { break; }
        control.completed.fetch_add(1, Ordering::Release);
    }
    failed
}

pub(super) unsafe fn start_delete(hwnd: HWND, app: &mut App, checked: Vec<PathBuf>) {
    let control = Arc::new(JobControl::default());
    let worker = control.clone();
    let roots = topmost(&checked);
    let work_roots = roots.clone();
    let (sender, result) = mpsc::channel();
    let direct = app.direct;
    let known = app.known.clone();
    let skip_hidden = !app.hidden;
    if let Err(error) = std::thread::Builder::new().name("bempty-delete".into()).spawn(move || {
        let mut failed = Vec::new();
        let paths = plan(&work_roots, direct, &known, skip_hidden, || worker.ready(), &mut failed);
        failed.extend(delete_paths(&paths, direct, &known, skip_hidden, &worker));
        let _ = sender.send(failed);
    }) {
        unsafe { set_status(app, &error.to_string()); }
        return;
    }
    app.deletion = Some(DeleteJob { control, run: DeleteRun::Worker(result), checked, roots, close: false });
    unsafe { show_progress(hwnd, app, false); }
}

pub(super) unsafe fn watch_admin(hwnd: HWND, app: &mut App, checked: Vec<PathBuf>, roots: Vec<PathBuf>, process: isize, failed: Vec<(PathBuf, DeleteError)>) {
    app.deletion = Some(DeleteJob { control: Arc::new(JobControl::default()), run: DeleteRun::Admin(AdminProcess(process), failed), checked, roots, close: false });
    unsafe { show_progress(hwnd, app, true); }
}

unsafe fn show_progress(hwnd: HWND, app: &App, admin: bool) {
    unsafe {
        for h in [app.base, app.browse, app.depth, app.depth_spin, app.depth_zero, app.tree, app.settings] {
            EnableWindow(h, 0);
        }
        set_text(app.find, app.lang.text().pause);
        set_text(app.delete, app.lang.text().cancel);
        // The elevated helper has no pause or cancel, so these controls stay off until it ends.
        EnableWindow(app.find, !admin as i32);
        EnableWindow(app.delete, !admin as i32);
        ShowWindow(app.progress, SW_SHOW);
        let style = GetWindowLongPtrW(app.progress, GWL_STYLE);
        SetWindowLongPtrW(app.progress, GWL_STYLE, style | PBS_MARQUEE as isize);
        SendMessageW(app.progress, PBM_SETMARQUEE, 1, 30);
        set_status(app, if admin { app.lang.text().admin_progress } else { app.lang.text().preparing });
        if !admin { SetFocus(app.find); }
        SetTimer(hwnd, DELETE_TIMER, 100, None);
        fit_window(hwnd, app);
    }
}

pub(super) unsafe fn pause_delete(app: &App) {
    let Some(job) = &app.deletion else { return };
    if matches!(&job.run, DeleteRun::Admin(..)) { return; }
    let paused = job.control.toggle_pause();
    unsafe {
        set_text(app.find, if paused { app.lang.text().resume } else { app.lang.text().pause });
        if GetWindowLongPtrW(app.progress, GWL_STYLE) & PBS_MARQUEE as isize != 0 {
            SendMessageW(app.progress, PBM_SETMARQUEE, (!paused) as WPARAM, 30);
        }
    }
}

pub(super) unsafe fn cancel_delete(app: &mut App, close: bool) {
    let Some(job) = &mut app.deletion else { return };
    job.close |= close;
    if matches!(&job.run, DeleteRun::Admin(..)) { return; }
    job.control.cancel();
    unsafe {
        EnableWindow(app.find, 0);
        EnableWindow(app.delete, 0);
        SendMessageW(app.progress, PBM_SETMARQUEE, 0, 0);
        set_status(app, app.lang.text().cancelling);
    }
}

pub(super) unsafe fn poll_delete(hwnd: HWND, app: &mut App) {
    let Some(job) = &mut app.deletion else { return };
    let admin = matches!(&job.run, DeleteRun::Admin(..));
    let mut notice = None;
    let result = match &mut job.run {
        DeleteRun::Worker(result) => match result.try_recv() {
            Ok(failed) => Some(failed),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(vec![(app.scan_base.clone(), DeleteError::Unknown)]),
        },
        DeleteRun::Admin(process, prior) => unsafe {
            let handle = process.0 as *mut c_void;
            let mut code = 0;
            match WaitForSingleObject(handle, 0) {
                WAIT_TIMEOUT => None,
                WAIT_OBJECT_0 if GetExitCodeProcess(handle, &mut code) != 0 && code == 0 => Some(std::mem::take(prior)),
                _ => {
                    notice = Some(DeleteError::AdminFailed);
                    Some(std::mem::take(prior))
                }
            }
        },
    };
    if let Some(failed) = result {
        let job = app.deletion.take().unwrap();
        unsafe {
            KillTimer(hwnd, DELETE_TIMER);
            for h in [app.base, app.browse, app.depth, app.depth_spin, app.depth_zero, app.tree, app.settings, app.find, app.delete] {
                EnableWindow(h, 1);
            }
            set_text(app.find, app.lang.text().find);
            if job.close {
                super::scanning::discard_stale_results(app);
                super::close_window(hwnd, app);
                return;
            }
            finish_delete(hwnd, app, job.checked, job.roots, failed, job.control.cancelled.load(Ordering::Acquire), admin, notice);
        }
        return;
    }
    if admin { return; }
    let total = job.control.total.load(Ordering::Acquire);
    let completed = job.control.completed.load(Ordering::Acquire);
    let paused = *job.control.paused.lock().unwrap();
    unsafe {
        if total != 0 {
            let style = GetWindowLongPtrW(app.progress, GWL_STYLE);
            if style & PBS_MARQUEE as isize != 0 {
                SendMessageW(app.progress, PBM_SETMARQUEE, 0, 0);
                SetWindowLongPtrW(app.progress, GWL_STYLE, style & !(PBS_MARQUEE as isize));
                SendMessageW(app.progress, PBM_SETRANGE32, 0, 1000);
            }
            SendMessageW(app.progress, PBM_SETPOS, ((completed as u128 * 1000) / total as u128) as WPARAM, 0);
        }
        let tx = app.lang.text();
        let label = if job.control.cancelled.load(Ordering::Acquire) { tx.cancelling }
            else if total == 0 { if paused { tx.pause } else { tx.preparing } }
            else if paused { tx.paused } else { tx.deleting };
        set_status(app, &label.replace("{n}", &completed.to_string()).replace("{t}", &total.to_string()));
    }
}
