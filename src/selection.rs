// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use super::{
    BOX_CHECKED, BOX_GREY, BOX_GREY_CHECKED, BOX_GREY_MIXED, BOX_UNCHECKED, DeleteCompletion, HTREEITEM,
};
use std::path::{Path, PathBuf};
use std::collections::HashMap;
use bempty_core::{Scan, Snapshot};
use std::sync::Arc;

use super::deletion::JobControl;

#[derive(Default)]
pub(super) struct Selection {
    pub(super) shown: Arc<Vec<PathBuf>>,
    pub(super) on: Vec<bool>,
    pub(super) has_sub: Vec<bool>,
    pub(super) protect: bool,
    entries: Vec<Entry>,
    pub(super) items: Vec<HTREEITEM>,
}

#[derive(Default)]
struct Entry {
    parent: usize,
    end: usize,
    shown: Option<usize>,
    total: usize,
    checked: usize,
    state: u32,
}

impl Selection {
    pub(super) fn checked_paths(&self) -> Vec<PathBuf> {
        self.shown.iter().enumerate()
            .filter(|&(i, _)| self.on[i] && !(self.protect && self.has_sub[i]))
            .map(|(_, p)| p.clone()).collect()
    }

    pub(super) fn count(&self) -> usize {
        self.entries.first().map_or(0, |entry| entry.checked)
    }

    pub(super) fn toggle(&mut self, index: usize,
        mut paint: impl FnMut(HTREEITEM, u32)) {
        let (on, has_sub, protect) = (&mut self.on, &self.has_sub, &mut self.protect);
        let Some(clicked) = self.entries.get(index) else { return };
        let end = clicked.end;
        let mut parent = clicked.parent;
        let select = if index == 0 {
            let select = !*protect;
            *protect = select && on.iter().all(|&v| v);
            select
        } else {
            clicked.checked != clicked.total
        };
        let old = clicked.checked;
        for i in index..end {
            let entry = &mut self.entries[i];
            if let Some(k) = entry.shown { on[k] = select; }
            entry.total = usize::from(entry.shown.is_some_and(|k| !(*protect && has_sub[k])));
            entry.checked = if select { entry.total } else { 0 };
        }
        for i in (index..end).rev() {
            if i != index {
                let (p, total, checked) = (self.entries[i].parent, self.entries[i].total, self.entries[i].checked);
                self.entries[p].total += total;
                self.entries[p].checked += checked;
            }
        }
        let mut previous = old;
        let mut updated = self.entries[index].checked;
        let mut ancestors = Vec::new();
        if index != 0 {
            loop {
                ancestors.push(parent);
                let entry = &mut self.entries[parent];
                let original = entry.checked;
                entry.checked = original - previous + updated;
                if let Some(k) = entry.shown.filter(|&k| !(*protect && has_sub[k])) {
                    let value = entry.checked - usize::from(on[k]) == entry.total - 1;
                    entry.checked = entry.checked - usize::from(on[k]) + usize::from(value);
                    on[k] = value;
                }
                previous = original;
                updated = entry.checked;
                if parent == 0 { break; }
                parent = entry.parent;
            }
        }
        for i in (index..end).chain(ancestors) {
            let entry = &mut self.entries[i];
            let state = entry.state_for(i, on, has_sub, *protect);
            if state != entry.state {
                entry.state = state;
                paint(self.items[i], state);
            }
        }
    }
}

impl Entry {
    fn state_for(&self, index: usize, on: &[bool], has_sub: &[bool], protect: bool) -> u32 {
        if index == 0 {
            if protect { BOX_GREY_MIXED } else if self.checked == self.total { BOX_GREY_CHECKED } else { BOX_GREY }
        } else if let Some(k) = self.shown.filter(|&k| !(protect && has_sub[k])) {
            if on[k] { BOX_CHECKED } else { BOX_UNCHECKED }
        } else if self.checked == 0 { BOX_GREY }
        else if self.checked == self.total { BOX_GREY_CHECKED } else { BOX_GREY_MIXED }
    }
}

pub(super) struct Node {
    pub(super) parent: usize,
    pub(super) text: String,
    shown: Option<usize>,
    pub(super) expand: bool,
    pub(super) state: u32,
}

pub(super) struct Prepared {
    pub(super) known: Arc<Snapshot>,
    pub(super) selection: Selection,
    pub(super) nodes: Vec<Node>,
    pub(super) unreadable: usize,
    pub(super) completion: Option<DeleteCompletion>,
}

pub(super) fn prepare(base: &Path, mut scan: Scan, control: &JobControl, selection: Option<(&HashMap<&Path, bool>, bool)>) -> Option<Prepared> {
    if !super::scanning::memory_available() { return None; }
    let mut shown = Vec::new();
    shown.try_reserve_exact(scan.empty.len()).ok()?;
    for (i, path) in scan.empty.iter().enumerate() {
        if i % 128 == 0 && (!control.ready() || !super::scanning::memory_available()) { return None; }
        if path != base {
            let mut copy = PathBuf::new();
            copy.try_reserve_exact(path.as_os_str().len()).ok()?;
            copy.push(path);
            shown.push(copy);
        }
    }
    let key = |part: std::path::Component<'_>| {
        (part.as_os_str().to_string_lossy().to_lowercase(), part.as_os_str().to_owned())
    };
    shown.sort_unstable_by(|a, b| {
        let a = a.strip_prefix(base).unwrap_or(a);
        let b = b.strip_prefix(base).unwrap_or(b);
        a.components().map(key).cmp(b.components().map(key))
    });
    let mut non_leaf = Snapshot::new();
    non_leaf.try_reserve(scan.with_subfolders.len()).ok()?;
    non_leaf.extend(scan.with_subfolders.drain(..));
    let mut has_sub = Vec::new();
    has_sub.try_reserve_exact(shown.len()).ok()?;
    has_sub.extend(shown.iter().map(|p| non_leaf.contains(p)));
    drop(non_leaf);
    let protect = selection.is_some_and(|(_, protect)| protect);
    let mut on = Vec::new();
    on.try_reserve_exact(shown.len()).ok()?;
    on.extend(shown.iter().map(|p| selection.map_or(true, |(selected, _)| selected.get(p.as_path()).copied().unwrap_or(false))));
    let mut nodes = vec![Node { parent: 0, text: base.display().to_string(), shown: None, expand: false, state: BOX_GREY }];
    nodes.try_reserve_exact(shown.len()).ok()?;
    let mut indices = HashMap::new();
    indices.try_reserve(shown.len()).ok()?;
    for (i, path) in shown.iter().enumerate() {
        if !control.ready() || (i % 128 == 0 && !super::scanning::memory_available()) { return None; }
        let Ok(relative) = path.strip_prefix(base) else { continue };
        let mut parent = 0;
        let mut sub = PathBuf::new();
        for part in relative.components() {
            sub.push(part);
            parent = match indices.get(&sub) {
                Some(&index) => index,
                None => {
                    let index = nodes.len();
                    nodes.try_reserve(1).ok()?;
                    indices.try_reserve(1).ok()?;
                    nodes[parent].expand = true;
                    nodes.push(Node { parent, text: part.as_os_str().to_string_lossy().into_owned(), shown: (sub.as_path() == relative).then_some(i), expand: false, state: BOX_GREY });
                    indices.insert(sub.clone(), index);
                    index
                }
            };
        }
    }
    drop(indices);
    let mut entries = Vec::new();
    entries.try_reserve_exact(nodes.len()).ok()?;
    entries.extend(nodes.iter().enumerate().map(|(i, node)| Entry {
        parent: node.parent, end: i + 1, shown: node.shown, ..Default::default()
    }));
    for i in (0..nodes.len()).rev() {
        if !control.ready() || (i % 128 == 0 && !super::scanning::memory_available()) { return None; }
        let entry = &mut entries[i];
        if let Some(k) = entry.shown.filter(|&k| !(protect && has_sub[k])) {
            entry.total += 1;
            entry.checked += usize::from(on[k]);
        }
        entry.state = entry.state_for(i, &on, &has_sub, protect);
        nodes[i].state = entry.state;
        if i != 0 {
            let (p, end, total, checked) = (entry.parent, entry.end, entry.total, entry.checked);
            entries[p].total += total;
            entries[p].checked += checked;
            entries[p].end = entries[p].end.max(end);
        }
    }
    let unreadable = scan.unreadable.len();
    let mut known = Snapshot::new();
    known.try_reserve(scan.empty.len().checked_add(scan.below_limit.len())?).ok()?;
    known.extend(scan.empty);
    known.extend(scan.below_limit);
    let known = Arc::new(known);
    let selection = Selection { shown: Arc::new(shown), has_sub, entries, on, protect, items: Vec::new() };
    Some(Prepared { known, selection, nodes, unreadable, completion: None })
}
