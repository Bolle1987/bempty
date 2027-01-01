// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use super::{
    App, DeleteCompletion, DestroyWindow, EnableWindow, GWL_STYLE, GetWindowLongPtrW, HFONT, HIMAGELIST,
    HTREEITEM, HWND, ID_TREE, ImageList_Destroy, KillTimer, SCAN_TIMER, SW_HIDE, SW_SHOW, Selection,
    SendMessageW, SetFocus, SetTimer, SetWindowLongPtrW, ShowWindow, TVE_EXPAND, TVGN_CARET, TVI_ROOT,
    TVM_EXPAND, TVM_SELECTITEM, TVS_HASBUTTONS, TVS_HASLINES, TVS_LINESATROOT, WM_SETFONT, WM_SETREDRAW, WPARAM,
    WS_BORDER, WS_EX_CLIENTEDGE, WS_TABSTOP, child, complete_delete, delete_label, depth_value,
    fit_window, retire_tree, retry_delete, set_base, set_status, set_status_at, set_text, theme_tree, tv_insert,
    update_delete, update_status,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::collections::HashMap;
use bempty_core::{DeleteError, Scan, Snapshot, topmost};
use super::deletion::JobControl;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::Controls::{PBM_SETMARQUEE, PBS_MARQUEE};

use super::selection::{Prepared, prepare};

struct Refresh {
    known: Arc<Snapshot>,
    skip_hidden: bool,
    shown: Arc<Vec<PathBuf>>,
    on: Vec<bool>,
    has_sub: Vec<bool>,
    protect: bool,
    unreadable: usize,
    completion: DeleteCompletion,
}

enum Outcome { Complete(Prepared), Cancelled, InvalidBase, Failed, LowMemory }

pub(super) fn memory_available() -> bool {
    use windows_sys::Win32::System::JobObjects::{JobObjectExtendedLimitInformation, QueryInformationJobObject,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_PROCESS_MEMORY};
    use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    use std::mem::size_of_val;
    use std::ptr::null_mut;

    const HEADROOM: usize = 512 * 1024;
    let mut system = MEMORYSTATUSEX::default();
    system.dwLength = size_of_val(&system) as u32;
    if unsafe { GlobalMemoryStatusEx(&mut system) } != 0 && system.ullAvailPageFile < HEADROOM as u64 {
        return false;
    }
    let mut job = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    let queried = unsafe { QueryInformationJobObject(null_mut(), JobObjectExtendedLimitInformation,
        (&mut job as *mut JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(), size_of_val(&job) as u32, null_mut()) };
    if queried == 0 || job.BasicLimitInformation.LimitFlags & JOB_OBJECT_LIMIT_PROCESS_MEMORY == 0 {
        return true;
    }
    let mut usage = PROCESS_MEMORY_COUNTERS_EX::default();
    let size = size_of_val(&usage) as u32;
    let measured = unsafe { GetProcessMemoryInfo(GetCurrentProcess(),
        (&mut usage as *mut PROCESS_MEMORY_COUNTERS_EX).cast(), size) };
    measured != 0 && job.ProcessMemoryLimit.saturating_sub(usage.PrivateUsage) >= HEADROOM
}

fn result(prepared: Option<Prepared>, control: &JobControl) -> Outcome {
    match prepared {
        Some(prepared) => Outcome::Complete(prepared),
        None if control.is_cancelled() => Outcome::Cancelled,
        None => Outcome::LowMemory,
    }
}

struct Building {
    prepared: Prepared,
    tree: HWND,
    font: HFONT,
    images: HIMAGELIST,
    dpi: i32,
    theme_revision: u64,
    items: Vec<HTREEITEM>,
    expanded: usize,
}

enum Phase { Searching(mpsc::Receiver<Outcome>), Building(Building) }

pub(super) fn uses_font(app: &App, font: HFONT) -> bool {
    app.scanning.as_ref().is_some_and(|job| matches!(&job.phase, Phase::Building(build) if build.font == font))
}

pub(super) struct ScanJob {
    pub(super) control: Arc<JobControl>,
    visited: Arc<AtomicUsize>,
    base: PathBuf,
    phase: Phase,
    close: bool,
    after_delete: bool,
}

pub(super) unsafe fn start_scan(hwnd: HWND, app: &mut App, base: PathBuf) {
    unsafe { start(hwnd, app, base, None); }
}

pub(super) unsafe fn start_after_delete(hwnd: HWND, app: &mut App, completion: DeleteCompletion) {
    let refresh = Refresh { known: app.known.clone(), skip_hidden: !app.hidden, shown: app.selection.shown.clone(), on: app.selection.on.clone(),
        has_sub: app.selection.has_sub.clone(), protect: app.selection.protect, unreadable: app.unreadable, completion };
    let base = app.scan_base.clone();
    unsafe { start(hwnd, app, base, Some(Rescan::Deleted(refresh))); }
}

fn still_present(path: &Path, result: std::io::Result<bool>, failed: &mut Vec<(PathBuf, DeleteError)>) -> bool {
    result.unwrap_or_else(|e| {
        if !failed.iter().any(|(p, _)| p == path) {
            failed.push((path.to_owned(), DeleteError::Io(e)));
        }
        true
    })
}

fn verify_admin_paths(completion: &mut DeleteCompletion, remaining: &mut HashMap<PathBuf, bool>,
    control: &JobControl, visited: &AtomicUsize) -> Option<()> {
    for path in &completion.roots {
        if !control.ready() { return None; }
        if !remaining.contains_key(path) {
            visited.fetch_add(1, Ordering::Release);
            remaining.insert(path.clone(), still_present(path, path.try_exists(), &mut completion.failed));
        }
    }
    let mut reported: Snapshot = completion.failed.iter().map(|(p, _)| p.clone()).collect();
    let mut any_left = false;
    for path in &completion.roots {
        if remaining[path] {
            any_left = true;
            if reported.insert(path.clone()) {
                completion.failed.push((path.clone(), DeleteError::AdminFailed));
            }
        }
    }
    if any_left { completion.notice = None; }
    Some(())
}

fn refresh_after_delete(base: &Path, refresh: Refresh, control: &JobControl, visited: &AtomicUsize) -> Option<Prepared> {
    let mut completion = refresh.completion;
    let mut remaining = HashMap::new();
    for path in &completion.checked {
        if !control.ready() { return None; }
        visited.fetch_add(1, Ordering::Release);
        remaining.insert(path.clone(), still_present(path, path.try_exists(), &mut completion.failed));
    }
    completion.checked.retain(|p| remaining.get(p) == Some(&true));
    completion.left = completion.checked.len();
    if completion.used_admin {
        verify_admin_paths(&mut completion, &mut remaining, control, visited)?;
    }
    completion.roots.retain(|p| remaining.get(p) == Some(&true));
    let known = refresh.known;
    let roots = topmost(&refresh.shown);
    let selected: HashMap<_, _> = refresh.shown.iter().zip(refresh.on).zip(refresh.has_sub)
        .map(|((path, on), has_sub)| (path.as_path(), on && !(refresh.protect && has_sub))).collect();
    let mut scan = Scan::default();

    for root in roots {
        if !control.ready() { return None; }
        if matches!(remaining.get(&root), Some(false)) { continue; }
        let current = bempty_core::scan_confirmed(&root, &known, refresh.skip_hidden,
            || control.ready(), |_| { visited.fetch_add(1, Ordering::Release); })?;
        scan.unreadable.extend(current.unreadable);
        scan.with_subfolders.extend(current.with_subfolders);
        for path in current.empty {
            if selected.contains_key(path.as_path()) { scan.empty.push(path); }
            else { scan.below_limit.push(path); }
        }
    }
    let mut prepared = prepare(base, scan, control, Some((&selected, refresh.protect)))?;
    prepared.unreadable += refresh.unreadable;
    prepared.completion = Some(completion);
    Some(prepared)
}

enum Rescan {
    Deleted(Refresh),
    Missing { path: PathBuf, known: Arc<Snapshot>, selection: Selection, unreadable: usize },
}

pub(super) unsafe fn remove_missing(hwnd: HWND, app: &mut App, path: PathBuf) {
    let mut selection = Selection::default();
    selection.shown = app.selection.shown.clone();
    selection.on = app.selection.on.clone();
    selection.has_sub = app.selection.has_sub.clone();
    selection.protect = app.selection.protect;
    let rescan = Rescan::Missing { path, known: app.known.clone(), selection, unreadable: app.unreadable };
    unsafe { start(hwnd, app, app.scan_base.clone(), Some(rescan)); }
}

fn without_missing(base: &Path, path: &Path, known: &Snapshot, selection: &Selection, control: &JobControl) -> Option<Prepared> {
    let mut scan = Scan::default();
    let mut selected = HashMap::new();
    selected.try_reserve(selection.shown.len()).ok()?;
    for (i, p) in selection.shown.iter().enumerate() {
        if i % 128 == 0 && (!control.ready() || !memory_available()) { return None; }
        if p.starts_with(path) { continue; }
        selected.insert(p.as_path(), selection.on[i]);
        scan.empty.push(p.clone());
        if selection.has_sub[i] { scan.with_subfolders.push(p.clone()); }
    }
    let parent = path.parent();
    let mut sibling = false;
    for p in known {
        if !control.ready() { return None; }
        if p.starts_with(path) { continue; }
        if !sibling && p.parent() == parent { sibling = true; }
        if !selected.contains_key(p.as_path()) { scan.below_limit.push(p.clone()); }
    }
    if !sibling { scan.with_subfolders.retain(|p| Some(p.as_path()) != parent); }
    prepare(base, scan, control, Some((&selected, selection.protect)))
}

unsafe fn start(hwnd: HWND, app: &mut App, base: PathBuf, refresh: Option<Rescan>) {
    let after_delete = matches!(refresh, Some(Rescan::Deleted(_)));
    let control = Arc::new(JobControl::default());
    let visited = Arc::new(AtomicUsize::new(0));
    let worker = control.clone();
    let counter = visited.clone();
    let work_base = base.clone();
    let depth = unsafe { depth_value(app) };
    let skip_hidden = !app.hidden;
    let (sender, receiver) = mpsc::channel();
    if let Err(error) = std::thread::Builder::new().name("bempty-scan".into()).spawn(move || {
        let outcome = if !memory_available() {
            Outcome::LowMemory
        } else if let Some(Rescan::Missing { path, known, selection, unreadable }) = refresh {
            let mut prepared = without_missing(&work_base, &path, &known, &selection, &worker);
            if let Some(data) = &mut prepared { data.unreadable = unreadable; }
            result(prepared, &worker)
        } else if let Some(Rescan::Deleted(refresh)) = refresh {
            result(refresh_after_delete(&work_base, refresh, &worker, &counter), &worker)
        } else if !work_base.is_dir() { Outcome::InvalidBase } else {
            let mut steps = 0usize;
            let prepared = bempty_core::scan_with_progress(&work_base, depth, skip_hidden,
                || {
                    steps += 1;
                    worker.ready() && (steps % 128 != 0 || memory_available())
                }, |_| { counter.fetch_add(1, Ordering::Release); })
                .and_then(|scan| prepare(&work_base, scan, &worker, None));
            result(prepared, &worker)
        };
        let _ = sender.send(outcome);
    }) {
        unsafe {
            if after_delete { discard_stale_results(app); fit_window(hwnd, app); }
            set_status(app, &error.to_string());
        }
        return;
    }
    app.scanning = Some(ScanJob { control, visited, base, phase: Phase::Searching(receiver), close: false, after_delete });
    unsafe {
        for h in [app.base, app.browse, app.depth, app.depth_spin, app.depth_zero, app.tree, app.settings] { EnableWindow(h, 0); }
        set_text(app.find, app.lang.text().pause);
        set_text(app.delete, app.lang.text().cancel);
        EnableWindow(app.delete, 1);
        if after_delete { EnableWindow(app.find, 0); EnableWindow(app.delete, 0); }
        let style = GetWindowLongPtrW(app.progress, GWL_STYLE);
        SetWindowLongPtrW(app.progress, GWL_STYLE, style | PBS_MARQUEE as isize);
        SendMessageW(app.progress, PBM_SETMARQUEE, 1, 30);
        ShowWindow(app.progress, SW_SHOW);
        set_status(app, &app.lang.text().scanning.replace("{n}", "0"));
        if !after_delete { SetFocus(app.find); }
        SetTimer(hwnd, SCAN_TIMER, 100, None);
        fit_window(hwnd, app);
    }
}

pub(super) unsafe fn pause_scan(app: &App) {
    let Some(job) = &app.scanning else { return };
    if job.after_delete { return; }
    let paused = job.control.toggle_pause();
    unsafe {
        set_text(app.find, if paused { app.lang.text().resume } else { app.lang.text().pause });
        SendMessageW(app.progress, PBM_SETMARQUEE, (!paused) as WPARAM, 30);
    }
}

pub(super) unsafe fn cancel_scan(app: &mut App, close: bool) {
    let Some(job) = &mut app.scanning else { return };
    if job.after_delete && !close { return; }
    job.close |= close;
    job.control.cancel();
    unsafe {
        EnableWindow(app.find, 0);
        EnableWindow(app.delete, 0);
        SendMessageW(app.progress, PBM_SETMARQUEE, 0, 0);
        set_status(app, app.lang.text().cancelling);
    }
}

/// A failed refresh must not re-enable deletion against rows for paths already removed.
pub(super) unsafe fn discard_stale_results(app: &mut App) {
    app.known = Default::default();
    let items = std::mem::take(&mut app.selection.items);
    app.selection = Selection::default();
    app.selection.items = items;
    app.unreadable = 0;
    app.scanned = false;
    unsafe { ShowWindow(app.tree, SW_HIDE); EnableWindow(app.delete, 0); }
}

unsafe fn restore_controls(hwnd: HWND, app: &App) {
    unsafe {
        KillTimer(hwnd, SCAN_TIMER);
        for h in [app.base, app.browse, app.depth, app.depth_spin, app.depth_zero, app.tree, app.settings, app.find] { EnableWindow(h, 1); }
        update_delete(app);
        set_text(app.find, app.lang.text().find);
        set_text(app.delete, &delete_label(app));
    }
}

unsafe fn begin_build(hwnd: HWND, app: &App, prepared: Prepared) -> Option<Building> {
    unsafe {
        let tree = child(hwnd, "SysTreeView32", "", WS_TABSTOP | WS_BORDER | TVS_HASBUTTONS | TVS_HASLINES | TVS_LINESATROOT, WS_EX_CLIENTEDGE, ID_TREE, app.font);
        if tree.is_null() { return None; }
        ShowWindow(tree, SW_HIDE);
        SendMessageW(tree, WM_SETREDRAW, 0, 0);
        let images = theme_tree(tree, app.dpi);
        if images == 0 {
            DestroyWindow(tree);
            return None;
        }
        Some(Building { prepared, tree, font: app.font, images,
            dpi: app.dpi, theme_revision: app.theme_revision, items: Vec::new(), expanded: 0 })
    }
}

pub(super) unsafe fn poll_scan(hwnd: HWND, app: &mut App) {
    let Some(mut job) = app.scanning.take() else { return };
    let cancelled = job.control.is_cancelled();
    let mut outcome = None;
    match &mut job.phase {
        Phase::Searching(receiver) => match receiver.try_recv() {
            Ok(Outcome::Complete(mut prepared)) if !cancelled => unsafe {
                if prepared.completion.as_mut().is_some_and(|completion| retry_delete(hwnd, app, completion)) {
                    KillTimer(hwnd, SCAN_TIMER);
                    return;
                }
                if let Some(build) = begin_build(hwnd, app, prepared) {
                    job.phase = Phase::Building(build);
                    SetTimer(hwnd, SCAN_TIMER, 16, None);
                } else {
                    outcome = Some(Outcome::Failed);
                }
            },
            Ok(result) => outcome = Some(result),
            Err(mpsc::TryRecvError::Disconnected) => {
                outcome = Some(Outcome::Failed);
            }
            Err(mpsc::TryRecvError::Empty) => {}
        },
        Phase::Building(build) => {
            if cancelled {
                outcome = Some(Outcome::Cancelled);
            } else if !job.control.is_paused() {
                // Keep native control work bounded too, without pumping messages reentrantly.
                let until = Instant::now() + Duration::from_millis(8);
                if build.font != app.font {
                    unsafe { SendMessageW(build.tree, WM_SETFONT, app.font as WPARAM, 0); }
                    build.font = app.font;
                }
                if build.dpi != app.dpi || build.theme_revision != app.theme_revision {
                    let images = unsafe { theme_tree(build.tree, app.dpi) };
                    if images == 0 {
                        outcome = Some(Outcome::Failed);
                    } else {
                        unsafe { ImageList_Destroy(build.images); }
                        build.images = images;
                        build.dpi = app.dpi;
                        build.theme_revision = app.theme_revision;
                    }
                }
                while outcome.is_none() && Instant::now() < until {
                    let inserting = build.items.len() < build.prepared.nodes.len();
                    let index = if inserting { build.items.len() } else { build.expanded };
                    if (index % 128 == 0 || index == build.prepared.nodes.len()) && !memory_available() {
                        outcome = Some(Outcome::LowMemory);
                        break;
                    }
                    if inserting {
                        if build.items.try_reserve(1).is_err() {
                            outcome = Some(Outcome::LowMemory);
                            break;
                        }
                        let node = &build.prepared.nodes[index];
                        let parent = if index == 0 { TVI_ROOT } else { build.items[node.parent] };
                        let item = unsafe { tv_insert(build.tree, parent, &node.text, index as isize, node.state) };
                        if item == 0 {
                            outcome = Some(Outcome::Failed);
                            break;
                        }
                        build.items.push(item);
                    } else if build.expanded < build.items.len() {
                        if build.prepared.nodes[index].expand {
                            unsafe { SendMessageW(build.tree, TVM_EXPAND, TVE_EXPAND as WPARAM, build.items[index]); }
                        }
                        build.expanded += 1;
                    } else {
                        let Phase::Building(build) = job.phase else { unreachable!() };
                        let old_tree = app.tree;
                        let old_items = std::mem::take(&mut app.selection.items);
                        app.tree = build.tree;
                        app.state_images = build.images;
                        app.scan_base = job.base;
                        app.known = build.prepared.known;
                        app.unreadable = build.prepared.unreadable;
                        app.selection = build.prepared.selection;
                        app.selection.items = build.items;
                        app.scanned = true;
                        unsafe {
                            retire_tree(hwnd, app, old_tree, old_items);
                            SendMessageW(app.tree, TVM_SELECTITEM, TVGN_CARET as WPARAM, 0);
                            SendMessageW(app.tree, WM_SETREDRAW, 1, 0);
                            restore_controls(hwnd, app);
                            if let Some(completion) = build.prepared.completion {
                                complete_delete(hwnd, app, completion);
                            } else {
                                update_status(app);
                                fit_window(hwnd, app);
                            }
                        }
                        return;
                    }
                }
            }
        }
    }
    if let Some(outcome) = outcome {
        unsafe {
            if let Phase::Building(build) = job.phase {
                retire_tree(hwnd, app, build.tree, build.items);
            }
            if job.after_delete || matches!(outcome, Outcome::LowMemory) { discard_stale_results(app); }
            if app.scanned { set_base(app, &app.scan_base); }
            restore_controls(hwnd, app);
            let tx = app.lang.text();
            match outcome {
                Outcome::InvalidBase if !cancelled => set_status(app, &tx.not_folder.replace("{p}", &job.base.display().to_string())),
                Outcome::LowMemory => set_status(app, tx.scan_memory),
                Outcome::Failed if !cancelled => set_status(app, tx.scan_failed),
                _ => set_status_at(app, tx.scan_cancelled, true),
            }
            if job.close { super::close_window(hwnd, app); } else { fit_window(hwnd, app); }
        }
        return;
    }
    let tx = app.lang.text();
    let text = if cancelled { tx.cancelling.to_string() }
        else if let Phase::Building(build) = &job.phase {
            if job.control.is_paused() { tx.pause.to_string() }
            else { tx.building.replace("{n}", &build.items.len().to_string()).replace("{t}", &build.prepared.nodes.len().to_string()) }
        } else {
            (if job.control.is_paused() { tx.scan_paused } else { tx.scanning }).replace("{n}", &job.visited.load(Ordering::Acquire).to_string())
        };
    app.scanning = Some(job);
    unsafe { set_status(app, &text); }
}
