// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use std::path::{Path, PathBuf};

// Deeper trees are reported as unreadable and never count as empty.
const MAX_SCAN_DEPTH: usize = 128;

/// Junctions are reparse points, not plain directories.
fn is_plain_directory(path: &Path) -> bool {
    plain_directory(path, false).unwrap_or(false)
}

pub fn plain_directory(path: &Path, skip_hidden: bool) -> std::io::Result<bool> {
    use std::os::windows::fs::MetadataExt;
    let m = std::fs::symlink_metadata(path)?;
    let excluded = if skip_hidden { 0x406 } else { 0x400 };
    Ok(m.is_dir() && m.file_attributes() & excluded == 0)
}

pub fn lock_delete_parents(path: &Path) -> std::io::Result<Vec<std::fs::File>> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    let path = std::path::absolute(path)?;
    let mut locks = Vec::new();
    let parents: Vec<_> = path.ancestors().skip(1).collect();
    for parent in parents.into_iter().rev() {
        // LIST_DIRECTORY participates in share checks; zero-access handles do not.
        let file = std::fs::OpenOptions::new().access_mode(0x1).share_mode(0x1)
            .custom_flags(0x02000000 | 0x00200000).open(parent)?; // BACKUP_SEMANTICS | OPEN_REPARSE_POINT
        let meta = file.metadata()?;
        if !meta.is_dir() || meta.file_attributes() & 0x400 != 0 {
            return Err(std::io::Error::other("Reparse point or non-directory in delete path"));
        }
        locks.push(file);
    }
    Ok(locks)
}

#[derive(Default, Debug)]
pub struct Scan {
    /// Empty folders in child-before-parent traversal order.
    pub empty: Vec<PathBuf>,
    pub below_limit: Vec<PathBuf>,
    pub first_error: Option<(PathBuf, std::io::Error)>,
    pub unreadable: Vec<PathBuf>,
    /// The entries of `empty` that hold empty subfolders.
    pub with_subfolders: Vec<PathBuf>,
}

/// Cancelling through `ready` discards the whole partial result.
pub fn scan_with_progress(base: &Path, max_depth: usize, skip_hidden: bool,
    mut ready: impl FnMut() -> bool, mut visited: impl FnMut(&Path)) -> Option<Scan> {
    let mut out = Scan::default();
    has_file(base, 0, max_depth, skip_hidden, None, &mut out, &mut ready, &mut visited)?;
    Some(out)
}

impl Scan {
    fn record_error(&mut self, path: &Path, error: std::io::Error) {
        self.first_error.get_or_insert_with(|| (path.to_owned(), error));
        self.unreadable.push(path.to_owned());
    }

    fn failure(self, root: &Path) -> DeleteError {
        match self.first_error {
            Some((path, e)) if path == root => DeleteError::Io(e),
            Some((path, e)) => DeleteError::Subfolder(path, e),
            None => DeleteError::NotEmpty,
        }
    }
}

pub fn scan_confirmed(root: &Path, known: &Snapshot, skip_hidden: bool,
    mut ready: impl FnMut() -> bool, mut visited: impl FnMut(&Path)) -> Option<Scan> {
    let mut out = Scan::default();
    has_file(root, 0, 0, skip_hidden, Some(known), &mut out, &mut ready, &mut visited)?;
    Some(out)
}

/// True also for links, skipped entries and unreadable paths; None means cancelled.
fn has_file(dir: &Path, depth: usize, max_depth: usize, skip_hidden: bool, known: Option<&Snapshot>, out: &mut Scan,
    ready: &mut impl FnMut() -> bool, visited: &mut impl FnMut(&Path)) -> Option<bool> {
    if !ready() { return None; }
    if known.is_some_and(|paths| !paths.contains(dir)) { return Some(true); }
    if known.is_none() { out.unreadable.try_reserve(1).ok()?; }
    visited(dir);
    let plain = match plain_directory(dir, skip_hidden && known.is_some() && depth == 0) {
        Ok(value) => value,
        Err(e) => {
            out.record_error(dir, e);
            return Some(true);
        }
    };
    if depth >= MAX_SCAN_DEPTH || !plain || dir.file_name().is_some_and(|name| name.to_str().is_none()) {
        out.unreadable.push(dir.to_path_buf());
        return Some(true);
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) => {
            out.record_error(dir, e);
            return Some(true);
        }
    };
    let mut file_here = false;
    let mut file_below = false;
    let mut had_entry = false;
    for entry in entries {
        if !ready() { return None; }
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                out.record_error(dir, e);
                file_here = true;
                had_entry = true;
                continue;
            }
        };
        had_entry = true;
        let path = entry.path();
        let ft = match entry.file_type() {
            Ok(ft) => ft,
            Err(e) => {
                out.record_error(&path, e);
                file_here = true;
                continue;
            }
        };
        if skip_hidden && ft.is_dir() {
            use std::os::windows::fs::MetadataExt;
            match entry.metadata() {
                Ok(metadata) if metadata.file_attributes() & 6 == 0 => {}
                result => {
                    if let Err(e) = result { out.record_error(&path, e); }
                    file_here = true;
                    continue;
                }
            }
        }
        if ft.is_dir() {
            if has_file(&path, depth + 1, max_depth, skip_hidden, known, out, ready, visited)? {
                file_below = true;
            }
        } else {
            file_here = true;
        }
    }
    let subtree_has_file = file_here || file_below;
    let empty = !subtree_has_file;
    if empty && (max_depth == 0 || depth <= max_depth) {
        if known.is_none() {
            out.empty.try_reserve(1).ok()?;
            if had_entry { out.with_subfolders.try_reserve(1).ok()?; }
        }
        out.empty.push(dir.to_path_buf());
        if had_entry { out.with_subfolders.push(dir.to_path_buf()); }
    } else if empty {
        if known.is_none() { out.below_limit.try_reserve(1).ok()?; }
        out.below_limit.push(dir.to_path_buf());
    }
    Some(subtree_has_file)
}

/// Only the immediate parent counts, not further ancestors.
pub fn topmost(paths: &[PathBuf]) -> Vec<PathBuf> {
    let set: std::collections::HashSet<&Path> = paths.iter().map(|p| p.as_path()).collect();
    paths
        .iter()
        .filter(|p| match p.parent() {
            Some(parent) => !set.contains(parent),
            None => true,
        })
        .cloned()
        .collect()
}

pub fn plan(roots: &[PathBuf], direct: bool, known: &Snapshot, skip_hidden: bool, mut ready: impl FnMut() -> bool,
    failed: &mut Vec<(PathBuf, DeleteError)>) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for root in roots {
        if !ready() { break; }
        if !direct {
            paths.push(root.clone());
            continue;
        }
        let Some(scan) = scan_confirmed(root, known, skip_hidden, &mut ready, |_| {}) else { break };
        if scan.empty.last() != Some(root) {
            failed.push((root.clone(), scan.failure(root)));
        } else {
            paths.extend(scan.empty);
        }
    }
    paths
}

#[derive(Debug)]
pub enum DeleteError {
    /// The name ends with a dot or a space, which the shell would change.
    UnsafeName,
    RecyclePathTooLong,
    ArgumentLimit,
    AdminFailed,
    NotEmpty,
    Io(std::io::Error),
    Subfolder(PathBuf, std::io::Error),
    /// A shell error code that is not a Windows error.
    Shell(i32),
    Unknown,
}

pub type Snapshot = std::collections::HashSet<PathBuf>;

pub fn delete_selected(paths: &[PathBuf], direct: bool, confirmed: &Snapshot, skip_hidden: bool,
    mut cancelled: impl FnMut() -> bool) -> Vec<(PathBuf, DeleteError)> {
    let mut failed = Vec::new();
    for p in paths {
        let _parents = match lock_delete_parents(p) {
            Ok(locks) => locks,
            Err(e) => { failed.push((p.clone(), DeleteError::Io(e))); continue; }
        };
        if !confirmed.contains(p) {
            failed.push((p.clone(), DeleteError::NotEmpty));
            continue;
        }
        let res = if direct {
            match plain_directory(p, skip_hidden) {
                Ok(true) => {}
                Ok(false) => { failed.push((p.clone(), DeleteError::NotEmpty)); continue; }
                Err(e) => { failed.push((p.clone(), DeleteError::Io(e))); continue; }
            }
            if cancelled() { break; }
            std::fs::remove_dir(p).map_err(DeleteError::Io)
        } else {
            let target = match windows_recycle::prepare(p) {
                Ok(target) => target,
                Err(e) => { failed.push((p.clone(), recycle_error(p, e, &mut cancelled))); continue; }
            };
            let Some(current) = scan_confirmed(p, confirmed, skip_hidden, || !cancelled(), |_| {}) else { break };
            if current.empty.last() != Some(p) {
                failed.push((p.clone(), current.failure(p)));
                continue;
            }
            if cancelled() { break; }
            target.recycle().map_err(|e| recycle_error(p, e, &mut cancelled))
        };
        if let Err(e) = res {
            failed.push((p.clone(), e));
        }
    }
    failed
}

fn recycle_error(path: &Path, error: windows_recycle::Error, cancelled: &mut impl FnMut() -> bool) -> DeleteError {
    match error.win32_error() {
        Some(206) => return DeleteError::RecyclePathTooLong,
        Some(123) if path.components().any(|part| matches!(part, std::path::Component::Normal(name)
            if matches!(name.as_encoded_bytes().last(), Some(b'.' | b' ')))) => return DeleteError::UnsafeName,
        Some(code) => return DeleteError::Io(std::io::Error::from_raw_os_error(code)),
        None => {}
    }
    match delete_blocker(path) {
        Some(e) => DeleteError::Io(e),
        None => subfolder_blocker(path, cancelled).map_or(DeleteError::Shell(error.code()), |(p, e)| DeleteError::Subfolder(p, e)),
    }
}

fn subfolder_blocker(root: &Path, mut cancelled: impl FnMut() -> bool) -> Option<(PathBuf, std::io::Error)> {
    const LIMIT: usize = 10_000;
    let mut pending = vec![root.to_path_buf()];
    let mut seen = 0;
    while let Some(dir) = pending.pop() {
        if cancelled() { return None; }
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            if cancelled() { return None; }
            let path = entry.path();
            if !is_plain_directory(&path) { continue; }
            seen += 1;
            if seen > LIMIT { return None; }
            match delete_blocker(&path) {
                Some(e) if e.kind() != std::io::ErrorKind::NotFound => return Some((path, e)),
                _ => pending.push(path),
            }
        }
    }
    None
}

fn delete_blocker(path: &Path) -> Option<std::io::Error> {
    use std::os::windows::fs::OpenOptionsExt;
    const DELETE: u32 = 0x0001_0000;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    std::fs::OpenOptions::new().access_mode(DELETE).share_mode(7).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(path).err()
}
