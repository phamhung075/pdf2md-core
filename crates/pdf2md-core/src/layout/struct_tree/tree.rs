// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Tagged-PDF structure-tree reader (ISO 32000 §14.7).
//!
//! When a PDF carries a `/StructTreeRoot` (tagged / PDF/UA documents, plus many
//! Word/LibreOffice/Acrobat exports), the document already encodes the reading
//! order and the semantic role of every element (`H1..H6`, `P`, `Table`, `TR`,
//! `TD`, `Figure`, `Header`, `Footer`, `L`, …) together with `/ActualText`
//! overrides. Re-deriving those from glyph geometry (XY-cut + font-size
//! heuristics) is a guess; the structure tree is ground truth.
//!
//! This reader therefore recovers the block list *and* the markdown for a page
//! directly from the structure tree, using the text layer only to fill in what
//! each marked-content item actually says. It is deliberately conservative: a
//! page only takes this path when the tagged structure resolves to real,
//! non-empty marked-content text, and the caller validates coverage against the
//! geometry fast-path so the (already-tuned) geometric engine is never regressed
//! by a broken/decorative structure tree.
//!
//! Role handling follows the standard PDF role set after expanding the
//! `/RoleMap` (which maps producer-specific role names — e.g. EDF's
//! `SIMM_Lieu_Conso_7.2` — to `TD`/`Text`/…).

use super::*;
use std::collections::HashSet;

/// Locate the `/StructTreeRoot` object id by scanning for its type marker.
pub(super) fn struct_root_id(doc: &Document) -> Option<ObjectId> {
    // We cache nothing: a fresh lookup per page is cheap relative to parsing.
    // Locate the /StructTreeRoot object by scanning for its type marker.
    for (id, obj) in doc.objects.iter() {
        if let Object::Dictionary(d) = obj {
            if d.get(b"Type").ok().and_then(|o| o.as_name().ok()).map(|n| n == b"StructTreeRoot").unwrap_or(false) {
                return Some(*id);
            }
        }
    }
    None
}

/// Cheap presence probe: does the document carry a tagged `/StructTreeRoot`?
/// Callers use this once to avoid re-scanning objects for every page of an
/// untagged document.
pub fn has_struct_tree(doc: &Document) -> bool {
    struct_root_id(doc).is_some()
}

/// Expand the `/RoleMap`: producer role name -> standard role name.
pub(super) fn rolemap(doc: &Document, root: &Dictionary) -> HashMap<Vec<u8>, Vec<u8>> {
    let mut map = HashMap::new();
    if let Ok(rm) = root.get(b"RoleMap") {
        if let Some(rmd) = as_dict(doc, rm) {
            for (k, v) in rmd {
                if let Some(Object::Name(n)) = deref(doc, v) {
                    map.insert(k.clone(), n.clone());
                }
            }
        }
    }
    map
}

pub(super) fn standard_role(role: &[u8], map: &HashMap<Vec<u8>, Vec<u8>>) -> Vec<u8> {
    map.get(role).cloned().unwrap_or_else(|| role.to_ascii_uppercase())
}

/// Hard recursion bounds for the two untrusted-input tree walks below.
///
/// `/K` (structure tree) and `/Kids` (number tree) are attacker-controlled: a
/// StructElem whose `/K` points at itself, or a number-tree node whose `/Kids`
/// contains itself, previously made the reader recurse until the process stack
/// overflowed and aborted the whole host. Each walk therefore carries both an
/// ancestor set of indirect object ids (only reference operands have identity,
/// so an inline dictionary may still legitimately appear twice) and a hard
/// depth cap for a pathological non-cyclic deep chain. The caps are far above
/// real documents — tagged structure trees are usually < 20 levels and number
/// trees 2–3 — yet small enough to stay well inside one thread's stack, so
/// well-formed trees are unaffected.
pub(super) const MAX_STRUCT_TREE_DEPTH: usize = 256;
pub(super) const MAX_NUMBER_TREE_DEPTH: usize = 64;

/// Parse one `/K` operand (array / integer / dict / ref) into `Node`s, in order.
///
/// Entry point: seeds the ancestor set and depth counter for [`parse_nodes_rec`].
pub(super) fn parse_nodes(doc: &Document, obj: &Object, role: &[u8], map: &HashMap<Vec<u8>, Vec<u8>>, out: &mut Vec<Node>) {
    let mut visited: std::collections::HashSet<ObjectId> = std::collections::HashSet::new();
    parse_nodes_rec(doc, obj, role, map, out, 0, &mut visited);
}

fn parse_nodes_rec(
    doc: &Document,
    obj: &Object,
    role: &[u8],
    map: &HashMap<Vec<u8>, Vec<u8>>,
    out: &mut Vec<Node>,
    depth: usize,
    visited: &mut std::collections::HashSet<ObjectId>,
) {
    if depth >= MAX_STRUCT_TREE_DEPTH {
        return;
    }
    // Cycle guard: only reference operands carry object identity.
    let ref_id = match obj {
        Object::Reference(id) => Some(*id),
        _ => None,
    };
    if let Some(id) = ref_id {
        if !visited.insert(id) {
            // This object is already on the current descent path: skip the
            // branch instead of recursing forever.
            return;
        }
    }
    match deref(doc, obj) {
        Some(Object::Array(items)) => {
            for it in items {
                parse_nodes_rec(doc, it, role, map, out, depth + 1, visited);
            }
        }
        Some(Object::Integer(i)) => {
            if *i >= 0 {
                out.push(Node::Mcid { role: role.to_vec(), mcid: *i as usize, actual_text: None });
            }
        }
        Some(Object::Dictionary(d)) => {
            // A marked-content reference (`/Type /MCR`).
            if let Some(mcid) = d.get(b"MCID").ok().and_then(|v| v.as_i64().ok()) {
                if mcid >= 0 {
                    out.push(Node::Mcid {
                        role: role.to_vec(),
                        mcid: mcid as usize,
                        actual_text: actual_text_of(d),
                    });
                    if let Some(id) = ref_id {
                        visited.remove(&id);
                    }
                    return;
                }
            }
            // A nested StructElem.
            let this_role = standard_role(get_name(d, b"S").unwrap_or(b""), map);
            let child_role = if this_role.is_empty() { role.to_vec() } else { this_role };
            let mut children = Vec::new();
            if let Ok(ks) = d.get(b"K") {
                parse_nodes_rec(doc, ks, &child_role, map, &mut children, depth + 1, visited);
            }
            out.push(Node::Elem {
                role: child_role.clone(),
                actual_text: actual_text_of(d),
                children,
            });
        }
        _ => {}
    }
    if let Some(id) = ref_id {
        visited.remove(&id);
    }
}

pub(super) fn actual_text_of(d: &Dictionary) -> Option<String> {
    if let Ok(o) = d.get(b"ActualText") {
        if let Ok(s) = o.as_str() {
            return Some(String::from_utf8_lossy(s).into_owned());
        }
    }
    if let Ok(a) = d.get(b"A") {
        if let Ok(ad) = a.as_dict() {
            if let Ok(o) = ad.get(b"ActualText") {
                if let Ok(s) = o.as_str() {
                    return Some(String::from_utf8_lossy(s).into_owned());
                }
            }
        }
    }
    None
}

/// The top-level structure elements for a page (in order), via `/ParentTree`.
///
/// The page's `/ParentTree` value is an array indexed by MCID whose items are
/// each run's *immediate parent* StructElem (ISO 32000 §14.7.4.4), so it lists
/// a paragraph once per line and a nested `Span` beside its own parent, and
/// producers (InDesign) often store the array as an indirect object. Walking
/// every item would re-emit the same marked-content text once per listing, so
/// the array is dereferenced, repeated references are collapsed (first
/// occurrence keeps the order) and an element nested inside another listed
/// element is dropped: walking its ancestor already emits its text.
pub(super) fn page_elements(doc: &Document, root: &Dictionary, page_id: ObjectId) -> Vec<Object> {
    let Some(pi) = doc.get_pages().iter().find(|(_, p)| **p == page_id).map(|(i, _)| (*i as i64).saturating_sub(1)) else {
        return Vec::new();
    };
    let Some(v) = root.get(b"ParentTree").ok().and_then(|pt| number_tree_value(doc, pt, pi)) else {
        return Vec::new();
    };
    let items = match deref(doc, &v) {
        Some(Object::Array(arr)) => arr.clone(),
        Some(_) => return vec![v],
        None => return Vec::new(),
    };
    // Some producers also repeat the same StructElem reference outright
    // (observed with GnuAccounting: `33 0 R 33 0 R 33 0 R`). Dedupe by object
    // identity (references) / structural form (inline dictionaries).
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let unique: Vec<Object> = items
        .into_iter()
        .filter(|it| !matches!(it, Object::Null))
        .filter(|it| {
            seen.insert(match it {
                Object::Reference(id) => format!("R{}:{}", id.0, id.1),
                _ => format!("{:?}", it),
            })
        })
        .collect();
    drop_nested_elements(doc, &rolemap(doc, root), unique)
}

/// Remove every listed element that the walk of another listed element
/// already emits (see [`collect_covered_refs`]). Two elements that cover each
/// other (a malformed cycle) are both kept, so a broken tree never loses text.
fn drop_nested_elements(doc: &Document, roles: &HashMap<Vec<u8>, Vec<u8>>, elems: Vec<Object>) -> Vec<Object> {
    let ids: Vec<Option<ObjectId>> = elems.iter().map(|e| e.as_reference().ok()).collect();
    let covered: Vec<HashSet<ObjectId>> = elems
        .iter()
        .map(|e| {
            let mut out = HashSet::new();
            if let Some(d) = as_dict(doc, e) {
                if let Ok(k) = d.get(b"K") {
                    let role = standard_role(get_name(d, b"S").unwrap_or(b""), roles);
                    let mut walk = CoverWalk { doc, roles, out: &mut out, expanded: HashSet::new() };
                    walk.kids(k, &role, 0);
                }
            }
            out
        })
        .collect();
    let is_nested = |i: usize| -> bool {
        let Some(id) = ids[i] else { return false };
        (0..elems.len()).any(|j| {
            j != i && covered[j].contains(&id) && !ids[j].map_or(false, |jid| covered[i].contains(&jid))
        })
    };
    let keep: Vec<bool> = (0..elems.len()).map(|i| !is_nested(i)).collect();
    elems.into_iter().zip(keep).filter_map(|(e, k)| k.then_some(e)).collect()
}

/// Collects the indirect StructElems whose whole text the render walk
/// (`render::walk`) of an ancestor emits. A container is walked, a block role
/// (`P`, `H*`, `LI`, `Figure`, …) gathers its whole subtree, but a `Table`
/// rendered as GFM keeps only `TD`/`TH` cells under a `TR`, dropping a
/// `Caption`, other non-cell children and every `TH` row but the last. So
/// under a walked `Table` only `TD` cells count as covered; anything else
/// listed in the ParentTree is still walked on its own (a possible repeat,
/// never a loss). `expanded` makes each reference expand once (the cycle
/// guard) and the walk is bounded by [`MAX_STRUCT_TREE_DEPTH`].
struct CoverWalk<'a> {
    doc: &'a Document,
    roles: &'a HashMap<Vec<u8>, Vec<u8>>,
    out: &'a mut HashSet<ObjectId>,
    expanded: HashSet<ObjectId>,
}

/// How `render::walk` treats the children of a node.
#[derive(Clone, Copy, PartialEq)]
enum CoverScope {
    /// A container: each child is rendered by its own role.
    Walk,
    /// A block role: every descendant's text is gathered.
    Gather,
    /// Inside a `Table`, outside any `TR`: nothing here is emitted directly.
    Table,
    /// A direct child of a table `TR`: only a `TD` cell is emitted whole.
    Row,
}

/// Roles whose `render::walk` arm gathers the whole subtree's text (the
/// exact role lists of its block arms).
const GATHER_ROLES: &[&[u8]] = &[
    b"H", b"H1", b"H2", b"H3", b"H4", b"H5", b"H6", b"P", b"Text", b"Span", b"Lbl", b"Note", b"Quote", b"BlockQuote", b"Sidebar", b"LI", b"Figure", b"Fig",
];

/// The scope a node of standard role `role` gives its children when the node
/// itself is reached from a walked container.
fn walked_scope(role: &[u8]) -> CoverScope {
    if role == b"Table" {
        CoverScope::Table
    } else if GATHER_ROLES.contains(&role) {
        CoverScope::Gather
    } else {
        CoverScope::Walk
    }
}

impl CoverWalk<'_> {
    /// Walk the `/K` operand of a listed element whose standard role is `role`.
    fn kids(&mut self, k: &Object, role: &[u8], depth: usize) {
        self.visit(k, role, walked_scope(role), depth);
    }

    fn visit(&mut self, obj: &Object, parent_role: &[u8], scope: CoverScope, depth: usize) {
        if depth >= MAX_STRUCT_TREE_DEPTH {
            return;
        }
        if let Object::Reference(id) = obj {
            if !self.expanded.insert(*id) {
                return;
            }
        }
        match deref(self.doc, obj) {
            Some(Object::Array(items)) => {
                for it in items {
                    self.visit(it, parent_role, scope, depth + 1);
                }
            }
            Some(Object::Dictionary(d)) if d.get(b"MCID").is_err() => {
                // Same inheritance as `parse_nodes_rec`: an element without
                // `/S` takes its parent's role.
                let own = standard_role(get_name(d, b"S").unwrap_or(b""), self.roles);
                let role = if own.is_empty() { parent_role.to_vec() } else { own };
                // (is this node's text emitted, scope for its children)
                let (emitted, next) = match scope {
                    CoverScope::Walk => (true, walked_scope(&role)),
                    CoverScope::Gather => (true, CoverScope::Gather),
                    CoverScope::Table if role == b"TR" => (false, CoverScope::Row),
                    CoverScope::Table => (false, CoverScope::Table),
                    CoverScope::Row if role == b"TD" => (true, CoverScope::Gather),
                    CoverScope::Row => return,
                };
                if let (true, Object::Reference(id)) = (emitted, obj) {
                    self.out.insert(*id);
                }
                if let Ok(k) = d.get(b"K") {
                    self.visit(k, &role, next, depth + 1);
                }
            }
            _ => {}
        }
    }
}

/// Look up a key in a PDF number tree (`/Nums` leaves with optional `/Kids`).
///
/// Entry point: seeds the ancestor set and depth counter for
/// [`number_tree_value_rec`]. A malformed `/Kids` that contains its own node
/// used to recurse until the stack overflowed; the ancestor set breaks the
/// cycle and [`MAX_NUMBER_TREE_DEPTH`] bounds a non-cyclic deep chain.
pub(super) fn number_tree_value(doc: &Document, root: &Object, key: i64) -> Option<Object> {
    let mut visited: std::collections::HashSet<ObjectId> = std::collections::HashSet::new();
    number_tree_value_rec(doc, root, key, 0, &mut visited)
}

fn number_tree_value_rec(
    doc: &Document,
    root: &Object,
    key: i64,
    depth: usize,
    visited: &mut std::collections::HashSet<ObjectId>,
) -> Option<Object> {
    if depth >= MAX_NUMBER_TREE_DEPTH {
        return None;
    }
    let ref_id = match root {
        Object::Reference(id) => Some(*id),
        _ => None,
    };
    if let Some(id) = ref_id {
        if !visited.insert(id) {
            return None;
        }
    }
    let result = match deref(doc, root) {
        Some(Object::Dictionary(d)) => {
            if let Ok(nums) = d.get(b"Nums") {
                if let Ok(arr) = nums.as_array() {
                    for pair in arr.chunks(2) {
                        if pair.len() == 2 {
                            if let Ok(k) = pair[0].as_i64() {
                                if k == key {
                                    if let Some(id) = ref_id {
                                        visited.remove(&id);
                                    }
                                    return Some(pair[1].clone());
                                }
                            }
                        }
                    }
                    if let Some(id) = ref_id {
                        visited.remove(&id);
                    }
                    return None;
                }
            }
            let mut found = None;
            if let Ok(kids) = d.get(b"Kids") {
                if let Ok(karr) = kids.as_array() {
                    for kid in karr {
                        if let Some(kd) = as_dict(doc, kid) {
                            let (lo, hi) = kd.get(b"Limits").ok().and_then(|l| l.as_array().ok()).and_then(|a| {
                                Some((a.first().and_then(|x| x.as_i64().ok()), a.get(1).and_then(|x| x.as_i64().ok())))
                            }).unwrap_or((None, None));
                            if let (Some(lo), Some(hi)) = (lo, hi) {
                                if key >= lo && key <= hi {
                                    // Recurse on the original operand (the
                                    // reference), not a cloned dictionary, so
                                    // the ancestor set can identify the node.
                                    if let Some(v) = number_tree_value_rec(doc, kid, key, depth + 1, visited) {
                                        found = Some(v);
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            found
        }
        _ => None,
    };
    if let Some(id) = ref_id {
        visited.remove(&id);
    }
    result
}

// ---------------------------------------------------------------------------
// Marked-content text extraction (per MCID)
// ---------------------------------------------------------------------------
