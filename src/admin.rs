// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use super::{ARG_DELETE, HWND, IsUserAnAdmin, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, SW_HIDE, ShellExecuteExW, exe_path, wide};
use std::path::{Path, PathBuf};
use bempty_core::{DeleteError, Snapshot, topmost};

pub(super) fn is_elevated() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}

fn quote_arg(arg: &str) -> String {
    let mut out = String::from("\"");
    let mut slashes = 0;
    for ch in arg.chars() {
        if ch == '\\' {
            slashes += 1;
            continue;
        }
        out.extend(std::iter::repeat_n('\\', if ch == '"' { slashes * 2 + 1 } else { slashes }));
        out.push(ch);
        slashes = 0;
    }
    out.extend(std::iter::repeat_n('\\', slashes * 2));
    out.push('"');
    out
}

pub(super) fn admin_arguments(base: &Path, roots: &[PathBuf], known: &Snapshot, hidden: bool) -> Result<(String, Vec<PathBuf>), DeleteError> {
    let Ok(base) = std::path::absolute(base) else { return Err(DeleteError::UnsafeName) };
    let Some(base_text) = base.to_str() else { return Err(DeleteError::UnsafeName) };
    let mut params = format!("{ARG_DELETE} {} {}", quote_arg(base_text), u8::from(hidden));
    let mut submitted = Vec::new();
    let selected: Snapshot = roots.iter().cloned().collect();
    let mut length = params.encode_utf16().count();
    for root in roots.iter().chain(known.iter().filter(|p| !selected.contains(*p) && p.ancestors().skip(1).any(|q| selected.contains(q)))) {
        submitted.push(root.clone());
        let Ok(root) = std::path::absolute(root) else { return Err(DeleteError::UnsafeName) };
        if !valid_delete_path(&base, &root) { return Err(DeleteError::UnsafeName); }
        let Some(text) = root.to_str() else { return Err(DeleteError::UnsafeName) };
        let quoted = quote_arg(text);
        length += 1 + quoted.encode_utf16().count();
        if length > 30_000 { return Err(DeleteError::ArgumentLimit); }
        params.push(' ');
        params.push_str(&quoted);
    }
    Ok((params, submitted))
}

pub(super) unsafe fn delete_elevated(hwnd: HWND, params: &str) -> Option<isize> {
    let verb = wide("runas");
    let file = wide(&exe_path());
    let params = wide(params);
    let ok = unsafe {
        let mut sei: SHELLEXECUTEINFOW = std::mem::zeroed();
        sei.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        sei.fMask = SEE_MASK_NOCLOSEPROCESS;
        sei.hwnd = hwnd;
        sei.lpVerb = verb.as_ptr();
        sei.lpFile = file.as_ptr();
        sei.lpParameters = params.as_ptr();
        sei.nShow = SW_HIDE;
        (ShellExecuteExW(&mut sei) != 0 && !sei.hProcess.is_null()).then_some(sei.hProcess as isize)
    };
    ok
}

fn valid_delete_path(base: &Path, path: &Path) -> bool {
    use std::path::{Component, Prefix};
    let ordinary = |p: &Path| p.is_absolute() && p.components().all(|c| match c {
        Component::Prefix(p) => matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_) | Prefix::UNC(_, _) | Prefix::VerbatimUNC(_, _)),
        Component::ParentDir | Component::CurDir => false,
        _ => true,
    });
    ordinary(base) && ordinary(path) && path.starts_with(base)
}

pub(super) fn delete_from_args(args: &[String]) -> i32 {
    if args.len() < 3 || !matches!(args[1].as_str(), "0" | "1") { return 2; }
    let base = Path::new(&args[0]);
    let roots: Vec<_> = args[2..].iter().map(PathBuf::from).collect();
    if roots.iter().any(|p| !valid_delete_path(base, p)) { return 2; }
    let selected = topmost(&roots);
    let known: Snapshot = roots.into_iter().collect();
    let mut failed = Vec::new();
    let paths = bempty_core::plan(&selected, true, &known, args[1] == "0", || true, &mut failed);
    failed.extend(bempty_core::delete_selected(&paths, true, &known, args[1] == "0", || false));
    i32::from(!failed.is_empty())
}
