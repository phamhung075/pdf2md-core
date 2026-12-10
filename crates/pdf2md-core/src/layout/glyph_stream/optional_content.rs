// Copyright (c) 2026 Dai Hung PHAM. All rights reserved.
// SPDX-License-Identifier: BSL-1.1
// Licensed under the Business Source License 1.1 (BSL-1.1).

//! Optional content (layers) as far as covers are concerned: what a hidden
//! layer paints is not on the page, so it hides nothing. Layout producers put
//! every page object in a layer that is visible by default, so a layer only
//! disables a cover when the document's default configuration may switch it
//! off: an optional-content group listed in `/D /OFF` (or not in `/D /ON`
//! under `/BaseState /OFF`), a membership dictionary (its visibility policy is
//! not evaluated), or anything unresolvable (including the `/OFF` and `/ON`
//! arrays themselves).

use super::*;

fn dict<'a>(doc: &'a Document, obj: &'a Object) -> Option<&'a Dictionary> {
    crate::text_extract::deref(doc, obj)?.as_dict().ok()
}

/// The `/OC` property list named `name` in the resource chain, unresolved so
/// its object number is kept.
fn property<'a>(doc: &'a Document, chain: &[&'a Dictionary], name: &[u8]) -> Option<&'a Object> {
    chain.iter().find_map(|res| dict(doc, res.get(b"Properties").ok()?)?.get(name).ok())
}

/// The default optional-content configuration `/OCProperties /D`.
fn default_config(doc: &Document) -> Option<&Dictionary> {
    let root = dict(doc, doc.trailer.get(b"Root").ok()?)?;
    let props = dict(doc, root.get(b"OCProperties").ok()?)?;
    dict(doc, props.get(b"D").ok()?)
}

/// Whether the array `key` of `config` lists `id`; `None` when the entry is
/// present but does not resolve to an array (membership unknown).
fn lists(doc: &Document, config: &Dictionary, key: &[u8], id: ObjectId) -> Option<bool> {
    let Ok(entry) = config.get(key) else { return Some(false) };
    let array = crate::text_extract::deref(doc, entry)?.as_array().ok()?;
    Some(array.iter().any(|o| o.as_reference().ok() == Some(id)))
}

/// Whether content marked with the optional-content object `oc` (an indirect
/// OCG or OCMD) may be hidden in the default configuration.
pub(super) fn may_be_hidden(doc: &Document, oc: &Object) -> bool {
    let Ok(id) = oc.as_reference() else { return true };
    let Some(group) = dict(doc, oc) else { return true };
    if !matches!(group.get(b"Type").and_then(|t| t.as_name()), Ok(b"OCG")) {
        return true;
    }
    let Some(config) = default_config(doc) else { return true };
    let base_off = matches!(config.get(b"BaseState").and_then(|b| b.as_name()), Ok(b"OFF"));
    let Some(off) = lists(doc, config, b"OFF", id) else { return true };
    off || (base_off && lists(doc, config, b"ON", id) != Some(true))
}

/// The marked-content operator `BDC /OC <props>` opens content that may be
/// hidden; `props` is a name in the `/Properties` resources or inline.
pub(super) fn bdc_may_be_hidden(doc: &Document, chain: &[&Dictionary], op: &Operation) -> bool {
    if op.operands.first().and_then(|o| o.as_name().ok()) != Some(b"OC") {
        return false;
    }
    match op.operands.get(1) {
        Some(Object::Name(name)) => property(doc, chain, name).map_or(true, |oc| may_be_hidden(doc, oc)),
        _ => true,
    }
}
