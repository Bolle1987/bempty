// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use super::*;
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::Controls::TVM_GETIMAGELIST;

pub(super) struct RetiredTree {
    tree: HWND,
    items: Vec<HTREEITEM>,
    images: HIMAGELIST,
    font: HFONT,
}

impl Drop for RetiredTree {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.tree);
            if self.images != 0 { ImageList_Destroy(self.images); }
        }
    }
}

/// Delete leaves first in bounded batches: native bulk destruction can block for seconds.
pub(super) unsafe fn retire_tree(hwnd: HWND, app: &mut App, tree: HWND, items: Vec<HTREEITEM>) {
    if tree.is_null() { return; }
    unsafe {
        ShowWindow(tree, SW_HIDE);
        SendMessageW(tree, WM_SETREDRAW, 0, 0);
        // Keep resources alive until the empty control is destroyed; detaching them remeasures it.
        SetWindowLongPtrW(tree, GWLP_ID, 0);
        let images = SendMessageW(tree, TVM_GETIMAGELIST, TVSIL_STATE as WPARAM, 0);
        let font = SendMessageW(tree, WM_GETFONT, 0, 0) as HFONT;
        if images != 0 && images == app.state_images { app.state_images = 0; }
        app.retired_trees.push(RetiredTree { tree, items, images, font });
        SetTimer(hwnd, TREE_CLEANUP_TIMER, 16, None);
    }
}

fn font_in_use(app: &App, font: HFONT) -> bool {
    app.retired_trees.iter().any(|tree| tree.font == font) || scanning::uses_font(app, font)
}

pub(super) unsafe fn release_font(hwnd: HWND, app: &mut App, font: HFONT) {
    if font_in_use(app, font) {
        app.pending_fonts.push(font);
        unsafe { SetTimer(hwnd, TREE_CLEANUP_TIMER, 16, None); }
    } else {
        unsafe { DeleteObject(font); }
    }
}

pub(super) unsafe fn poll_cleanup(hwnd: HWND, app: &mut App) {
    let until = Instant::now() + Duration::from_millis(8);
    unsafe {
        while Instant::now() < until {
            let Some(tree) = app.retired_trees.last_mut() else { break };
            if let Some(item) = tree.items.pop() {
                SendMessageW(tree.tree, TVM_DELETEITEM, 0, item);
            } else {
                app.retired_trees.pop();
            }
        }
        for font in std::mem::take(&mut app.pending_fonts) {
            if font_in_use(app, font) { app.pending_fonts.push(font); } else { DeleteObject(font); }
        }
        if app.retired_trees.is_empty() && app.pending_fonts.is_empty() { KillTimer(hwnd, TREE_CLEANUP_TIMER); }
    }
}
