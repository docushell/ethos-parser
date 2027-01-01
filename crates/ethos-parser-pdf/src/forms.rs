// Copyright 2026 The ethos-parser maintainers
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Form fields and annotations, as nodes of their own kind (v1-S4).
//!
//! # The one rule everything here serves: an annotation's text is not the page's text
//!
//! A form field's `/V` and an annotation's `/Contents` live in **dictionaries**, not in any
//! content stream. Nothing draws them; the page's operators never mention them. So they cannot be
//! text runs, and this module exists because without it they are simply absent from the record.
//!
//! LiteParse flattens widgets into the text layer, which is an undeclared document mutation
//! (checklist L13): downstream, a reviewer's private comment becomes indistinguishable from the
//! page's own words, and a citation "grounded" in the document is really grounded in a sticky
//! note. Two nodes of different kinds cost a consumer one match arm and buy that distinction back.
//!
//! **The converse is equally true and is not a loophole.** When a form is *flattened at save
//! time*, its values really were painted onto the page, and those glyphs are runs — read by the
//! interpreter like any other text. This module never touches them. The rule is about where this
//! engine reads a value *from*, not a claim that flattened ink is not ink.
//!
//! # Appearance streams are not page content
//!
//! A widget's `/AP` `/N` is a form XObject full of `Tj`s that draw the value into its box. It is
//! tempting to run the interpreter over it. This does not, for the same reason: the value is read
//! from `/V`, where the document states it, rather than from a rendering of it. Nothing here
//! rasterizes, and nothing OCRs.
//!
//! # Walked from the page, not from the form
//!
//! The obvious shape — recurse `/AcroForm` `/Fields` and emit a node per terminal field — has a
//! hole in it: a field's node needs a page, and a field dictionary does not name one. Its
//! *widget* does, by sitting in that page's `/Annots`.
//!
//! So the walk runs the other way. Each page's `/Annots` is read in order; a `/Widget` resolves
//! **up** its `/Parent` chain to gather the field's name, type and value, and everything else
//! becomes an annotation. Three things fall out of that rather than needing separate machinery:
//!
//! | Falls out | Why |
//! | --- | --- |
//! | Every node has a real page | it was found *on* one |
//! | One node per widget, not a field plus a clone | the widget *is* the field's visual |
//! | Orphans are detectable | a field whose widget no page carries is one no page walk reached |
//!
//! # No repair, ever
//!
//! LiteParse "repairs orphaned widgets in memory". If a widget's `/Parent` will not resolve, this
//! emits the widget with what it declares about *itself* and **declares the unresolved link**
//! (`form-field-parent-unresolved`). Source bytes are never touched and `/Kids` is never rewritten
//! — a repair nobody recorded is a document the reader was handed instead of the one they have.

use ethos_parser_core::{
    quantize, AnnotationAttributes, AnnotationRect, CheckState, CheckStateAbsence, EngineError,
    FieldValue, FormFieldAttributes, QRect, QUANTUM_PER_POINT,
};
use lopdf::{Dictionary, Object, ObjectId};

/// How deep a `/Parent` chain may be followed before this gives up on it.
///
/// Sixteen. A real field hierarchy is two or three deep — `form.address.line1`. The bound exists
/// because `/Parent` can cycle in a malformed file, and the answer to a cycle is a declared
/// unresolved parent rather than a hang.
pub const MAX_PARENT_DEPTH: usize = 16;

/// `/Ff` bits this profile names, by bit position (1-based, as PDF 32000-1 numbers them).
///
/// Only the bits that change how a **value** should be read. Presentation bits are left in
/// `unrecognized_flag_bits` rather than given names that imply this engine acts on them.
const FIELD_FLAGS: &[(u32, &str)] = &[
    (1, "read_only"),
    (2, "required"),
    (3, "no_export"),
    (13, "multiline"),
    (14, "password"),
    (15, "no_toggle_to_off"),
    (16, "radio"),
    (17, "pushbutton"),
    (18, "combo"),
    (22, "multi_select"),
    (26, "do_not_spell_check"),
];

/// `/F` annotation flags, by bit position (PDF 32000-1 §12.5.3).
///
/// `hidden` and `no_view` are **named and reported, never acted on**. An annotation the document
/// asks a viewer not to draw is still content the document contains, and dropping it would be an
/// edit this engine made silently (checklist O21).
const ANNOT_FLAGS: &[(u32, &str)] = &[
    (1, "invisible"),
    (2, "hidden"),
    (3, "print"),
    (4, "no_zoom"),
    (5, "no_rotate"),
    (6, "no_view"),
    (7, "read_only"),
    (8, "locked"),
    (9, "toggle_no_view"),
    (10, "locked_contents"),
];

/// One annotation or form field found on a page, before it becomes a node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageObject {
    /// The object this was read from.
    pub id: ObjectId,
    /// Its `/Rect`, or a typed reason there is none.
    pub rect: AnnotationRect,
    /// The text this object carries: a field's value, or an annotation's `/Contents`.
    pub text: String,
    /// Which of the two this is.
    pub detail: PageObjectDetail,
}

/// A page object's kind-specific facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageObjectDetail {
    /// A widget: the visual of an interactive form field.
    Field(FormFieldAttributes),
    /// Any other annotation.
    Annotation(AnnotationAttributes),
}

impl PageObject {
    /// The bytes of text and names it carries, which count toward what its page keeps
    /// ([`crate::budget::KEPT_BYTES_PER_RUN`], decision #213).
    fn carried(&self) -> usize {
        let of = |s: &Option<String>| s.as_ref().map_or(0, String::len);
        let own = match &self.detail {
            PageObjectDetail::Field(a) => {
                let value = match &a.value {
                    FieldValue::Text(s) | FieldValue::Name(s) => s.len(),
                    FieldValue::Choice(items) => items.iter().map(String::len).sum(),
                    _ => 0,
                };
                let state = match &a.state {
                    Some(CheckState::Checked(s)) => s.len(),
                    _ => 0,
                };
                of(&a.field_name) + of(&a.field_type) + of(&a.label) + value + state
            }
            PageObjectDetail::Annotation(a) => a.subtype.len() + of(&a.name) + of(&a.title),
        };
        self.text.len().saturating_add(own)
    }
}

/// What one page's `/Annots` produced.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageObjects {
    /// The objects, in the order the page lists them.
    ///
    /// **The document's own order**, not sorted by position. `/Annots` is an array the author
    /// wrote, and reordering it would be this engine imposing an order on annotations that came
    /// from a different source than the one governing the text.
    ///
    /// v1-S5 did not change this. Its rule orders `TextRun`s by page geometry; widgets are not
    /// runs and are not interleaved into that order by `/Rect`, because the two orders answer to
    /// two authorities — the page's whitespace and the author's array. They stay a documented
    /// second sequence, after all of a page's text and monotone within itself.
    pub objects: Vec<PageObject>,
    /// Widgets whose `/Parent` chain could not be resolved.
    pub unresolved_parents: u32,
    /// Field values and annotation `/Contents` holding bytes [`decode_content_strict`] refuses.
    pub undecodable_texts: u32,
    /// Check box and radio button widgets whose state is [`CheckState::NotDeterminable`]
    /// (decision #162).
    pub states_not_determinable: u32,
}

/// Read one page's annotations and widgets.
///
/// An annotation this profile cannot make sense of yields a node carrying what it *does* declare,
/// because refusing a page over one malformed comment would lose the whole page's markup to fix
/// nothing.
///
/// # Errors
///
/// The document's refusal once what its pages keep passes `kept`'s ceiling (decision #213): each
/// object counts as a run does, and each [`crate::budget::KEPT_BYTES_PER_RUN`] bytes of the text
/// and names it carries one more, charged as it is read. **An object is read once for each time
/// `/Annots` names it**, so one annotation named from a shared array thousands of times copied its
/// `/Contents` each time: 73 KB took 1.7 GB.
pub fn read_page_objects(
    doc: &lopdf::Document,
    page: &Dictionary,
    kept: &crate::budget::ContentBudget,
) -> Result<PageObjects, EngineError> {
    let mut out = PageObjects::default();

    let Some(annots) = resolve(doc, page.get(b"Annots").ok()) else {
        return Ok(out);
    };
    let Object::Array(items) = annots else {
        return Ok(out);
    };
    // Bytes carried so far, so short texts count together as a run's do.
    let mut carried = 0usize;

    for item in items {
        // Only a direct reference gives an object id, which is the address this node is published
        // under. An inline annotation dictionary has no id to cite, so it is skipped rather than
        // given a fabricated one.
        let Object::Reference(id) = item else {
            continue;
        };
        let Ok(dict) = doc.get_dictionary(*id) else {
            continue;
        };

        let rect = rect_of(doc, dict);
        let subtype = name_at(doc, dict, b"Subtype").unwrap_or_else(|| "Unknown".into());

        let object = if subtype == "Widget" {
            let (attrs, resolved) = field_attributes(doc, dict, *id, &mut out.undecodable_texts);
            if !resolved {
                out.unresolved_parents += 1;
            }
            if matches!(attrs.state, Some(CheckState::NotDeterminable(_))) {
                out.states_not_determinable += 1;
            }
            PageObject {
                id: *id,
                rect,
                text: attrs.value.as_text(),
                detail: PageObjectDetail::Field(attrs),
            }
        } else {
            PageObject {
                id: *id,
                rect,
                // `/Contents` is the annotation's own text: the comment, the note, the callout.
                // Absent means the annotation carries none, which is ordinary for a `/Link`.
                text: contents_at(doc, dict, &mut out.undecodable_texts),
                detail: PageObjectDetail::Annotation(AnnotationAttributes {
                    subtype,
                    name: text_at(doc, dict, b"NM"),
                    title: text_at(doc, dict, b"T"),
                    flags: named_bits(int_at(doc, dict, b"F").unwrap_or(0), ANNOT_FLAGS),
                    unrecognized_flag_bits: unnamed_bits(
                        int_at(doc, dict, b"F").unwrap_or(0),
                        ANNOT_FLAGS,
                    ),
                }),
            }
        };
        let per = crate::budget::KEPT_BYTES_PER_RUN;
        let before = carried / per;
        carried = carried.saturating_add(object.carried());
        kept.keep(1 + (carried / per - before))?;
        out.objects.push(object);
    }

    Ok(out)
}

/// Gather a widget's field facts by walking **up** its `/Parent` chain.
///
/// Returns the attributes and whether the chain resolved cleanly. `/T`, `/FT`, `/V` and `/Ff` are
/// all inheritable in PDF, so the nearest declaration wins and the search continues upward only
/// for what is still missing.
fn field_attributes(
    doc: &lopdf::Document,
    widget: &Dictionary,
    widget_id: ObjectId,
    undecodable: &mut u32,
) -> (FormFieldAttributes, bool) {
    let mut names: Vec<String> = Vec::new();
    // Decision #162: `/TU` of the field the widget belongs to — the widget itself where it names
    // itself as a field (`/T` or `/TU`), else its own parent (§12.7.3.1: a widget is a kid of its
    // field, named or not) — and never a group above that. Read strictly, as a title is: bytes it
    // will not decode leave the label absent and are counted.
    let own_field = widget.has(b"T") || widget.has(b"TU");
    let field_of_widget = if own_field {
        Some(widget)
    } else {
        resolve(doc, widget.get(b"Parent").ok()).and_then(|p| p.as_dict().ok())
    };
    let label = field_of_widget.and_then(|f| match resolve(doc, f.get(b"TU").ok()) {
        Some(Object::String(bytes, _)) => decode_text_strict(bytes).or_else(|| {
            *undecodable = undecodable.saturating_add(1);
            None
        }),
        _ => None,
    });
    let mut field_type: Option<String> = None;
    let mut value: Option<FieldValue> = None;
    // The nearest `/Ff` wins, an explicit 0 included.
    let mut flag_bits: Option<i64> = None;
    let mut resolved = true;

    let mut seen: Vec<ObjectId> = vec![widget_id];
    let mut current: Option<&Dictionary> = Some(widget);
    let mut depth = 0usize;

    while let Some(dict) = current {
        if let Some(t) = text_at(doc, dict, b"T") {
            names.push(t);
        }
        if field_type.is_none() {
            field_type = name_at(doc, dict, b"FT");
        }
        if value.is_none() {
            value = field_value(doc, dict, undecodable);
        }
        if flag_bits.is_none() {
            flag_bits = int_at(doc, dict, b"Ff");
        }

        depth += 1;
        if depth > MAX_PARENT_DEPTH {
            // A chain this deep is a cycle in practice. Declared, not followed further.
            resolved = false;
            break;
        }

        current = match dict.get(b"Parent").ok() {
            None => None,
            Some(Object::Reference(pid)) => {
                if seen.contains(pid) {
                    // `/Parent` points at an ancestor. Not repaired and not walked.
                    resolved = false;
                    break;
                }
                seen.push(*pid);
                match doc.get_dictionary(*pid) {
                    Ok(d) => Some(d),
                    Err(_) => {
                        // The orphan case: a widget naming a parent the file does not contain.
                        // The widget still becomes a node with whatever it declares itself.
                        resolved = false;
                        break;
                    }
                }
            }
            Some(Object::Dictionary(d)) => Some(d),
            Some(_) => {
                resolved = false;
                break;
            }
        };
    }

    // Root first, which is how PDF 32000-1 §12.7.3.2 spells a fully-qualified name. The walk
    // collected them leaf-first.
    names.reverse();

    let flag_bits = flag_bits.unwrap_or(0);
    // A check box or radio button: a button that is not a push button (§12.7.4.2).
    let toggles = field_type.as_deref() == Some("Btn") && !is_set(flag_bits, PUSHBUTTON_BIT);
    let state = toggles.then(|| check_state(doc, widget));

    (
        FormFieldAttributes {
            field_name: (!names.is_empty()).then(|| names.join(".")),
            field_type,
            label,
            value: value.unwrap_or(FieldValue::Absent),
            state,
            flags: named_bits(flag_bits, FIELD_FLAGS),
            unrecognized_flag_bits: unnamed_bits(flag_bits, FIELD_FLAGS),
        },
        resolved,
    )
}

/// `/Ff` bit 17: a push button, which has no on or off state (§12.7.4.2.1, Table 226).
const PUSHBUTTON_BIT: u32 = 17;

/// A check box's or radio button's state, from the widget's own `/AS` against the states its own
/// `/AP /N` declares (decision #162, §12.5.5, §12.7.4.2.3). `Off` is unchecked whatever the
/// appearance declares; any other state is checked only where the normal appearance draws it — an
/// entry that resolves to a stream, since a state it does not draw shows nothing a reader could
/// call on — and only where its name is UTF-8, since a name read lossily could make two options
/// one.
fn check_state(doc: &lopdf::Document, widget: &Dictionary) -> CheckState {
    let Some(Object::Name(shown)) = resolve(doc, widget.get(b"AS").ok()) else {
        return CheckState::NotDeterminable(CheckStateAbsence::NoAppearanceState);
    };
    if shown.as_slice() == b"Off" {
        return CheckState::Unchecked;
    }
    let drawn = resolve(doc, widget.get(b"AP").ok())
        .and_then(|ap| ap.as_dict().ok())
        .and_then(|ap| resolve(doc, ap.get(b"N").ok()))
        .and_then(|normal| normal.as_dict().ok())
        .and_then(|normal| resolve(doc, normal.get(shown).ok()))
        .is_some_and(|appearance| appearance.as_stream().is_ok());
    if !drawn {
        return CheckState::NotDeterminable(CheckStateAbsence::UndeclaredAppearanceState);
    }
    match String::from_utf8(shown.clone()) {
        Ok(name) => CheckState::Checked(name),
        Err(_) => CheckState::NotDeterminable(CheckStateAbsence::UndecodableAppearanceState),
    }
}

/// `/V`, in the shape the document wrote it.
///
/// **`/DV` is deliberately not a fallback.** A default value is what the field would hold if it
/// were reset, not what it holds — reporting one as the value would put a string in the record
/// that the document does not currently assert.
///
/// A string [`decode_content_strict`] refuses, or a name that is not UTF-8, makes the value
/// `Unsupported` and is counted in `undecodable` (review 2026-09-26): decoded as Latin-1 and
/// lossily they were, a byte `0xA0` read as a no-break space where the document means `€`.
fn field_value(
    doc: &lopdf::Document,
    dict: &Dictionary,
    undecodable: &mut u32,
) -> Option<FieldValue> {
    let v = resolve(doc, dict.get(b"V").ok())?;
    let name = |n: &[u8]| String::from_utf8(n.to_vec()).ok();
    let mut refused = || {
        *undecodable = undecodable.saturating_add(1);
        FieldValue::Unsupported
    };
    Some(match v {
        Object::String(bytes, _) => match decode_content_strict(bytes) {
            Some(text) => FieldValue::Text(text),
            None => refused(),
        },
        Object::Name(n) => match name(n) {
            Some(text) => FieldValue::Name(text),
            None => refused(),
        },
        Object::Integer(i) => FieldValue::Integer(*i),
        Object::Array(items) => {
            let mut out = Vec::new();
            for item in items {
                let text = match item {
                    Object::String(b, _) => decode_content_strict(b),
                    Object::Name(n) => name(n),
                    // A mixed array is a shape this profile does not express. Declared rather
                    // than partially reported, because a half-read selection is worse than a
                    // named refusal.
                    _ => return Some(FieldValue::Unsupported),
                };
                match text {
                    Some(text) => out.push(text),
                    None => return Some(refused()),
                }
            }
            FieldValue::Choice(out)
        }
        // A stream, a dictionary, a real number: legal PDF this profile has no shape for.
        _ => FieldValue::Unsupported,
    })
}

/// An annotation's `/Contents`, or empty where it carries none — or holds bytes
/// [`decode_content_strict`] refuses, which are counted in `undecodable` rather than read.
fn contents_at(doc: &lopdf::Document, dict: &Dictionary, undecodable: &mut u32) -> String {
    match resolve(doc, dict.get(b"Contents").ok()) {
        Some(Object::String(bytes, _)) => decode_content_strict(bytes).unwrap_or_else(|| {
            *undecodable = undecodable.saturating_add(1);
            String::new()
        }),
        _ => String::new(),
    }
}

/// Whether the catalog declares an XFA packet.
///
/// Detected so it can be **declared**, never parsed (checklist L15).
pub fn has_xfa(doc: &lopdf::Document) -> bool {
    doc.catalog()
        .ok()
        .and_then(|c| c.get(b"AcroForm").ok().cloned())
        .and_then(|a| match a {
            Object::Reference(id) => doc.get_dictionary(id).ok().cloned(),
            Object::Dictionary(d) => Some(d),
            _ => None,
        })
        .is_some_and(|form| form.get(b"XFA").is_ok())
}

/// Just the rectangles this page's **form-field widgets** declare, in user space (v1-S8).
///
/// # Why this exists beside [`read_page_objects`], which already reads them
///
/// The stroke-ruled table rule needs widget geometry to refuse a band whose cells are a form's
/// own field boxes (`crate::stroke_ruled`, step 6). It must not reach it through
/// [`read_page_objects`], for two reasons:
///
/// 1. **That walk is gated on a capability.** `extract` calls it only when `form_fields` or
///    `annotations` is on, and a table rule whose answer changed with an unrelated capability
///    would make one profile's tables silently different from another's for a reason no field on
///    the wire explains.
/// 2. **It reads text.** A field's `/V` and an annotation's `/Contents` are content, and the
///    detector has no business seeing either — v1-S4's one rule is that an annotation's text is
///    not the page's text. This reads `/Rect` and `/Subtype` and nothing else.
///
/// A widget whose `/Rect` is absent or unusable contributes nothing, exactly as elsewhere: no
/// box is invented to stand in for one nobody wrote.
pub fn widget_rects(doc: &lopdf::Document, page: &Dictionary) -> Vec<QRect> {
    let mut out = Vec::new();
    let Some(Object::Array(items)) = resolve(doc, page.get(b"Annots").ok()) else {
        return out;
    };
    for item in items {
        let Object::Reference(id) = item else {
            continue;
        };
        let Ok(dict) = doc.get_dictionary(*id) else {
            continue;
        };
        if name_at(doc, dict, b"Subtype").as_deref() != Some("Widget") {
            continue;
        }
        if let AnnotationRect::Declared(r) = rect_of(doc, dict) {
            out.push(r);
        }
    }
    out
}

/// `/Rect`, quantized, or a typed reason there is none.
///
/// Note what this does **not** do when `/Rect` is missing or unusable: invent a page-sized box.
/// A rectangle nobody wrote is a claim about where something sits, and a wrong one is worse than
/// an absent one because it looks like an answer.
fn rect_of(doc: &lopdf::Document, dict: &Dictionary) -> AnnotationRect {
    let Some(Object::Array(items)) = resolve(doc, dict.get(b"Rect").ok()) else {
        return AnnotationRect::NotDeclared;
    };
    if items.len() != 4 {
        return AnnotationRect::Malformed;
    }
    let mut q = [0i64; 4];
    for (i, item) in items.iter().enumerate() {
        let Some(f) = as_f64(item) else {
            return AnnotationRect::Malformed;
        };
        match quantize(f, QUANTUM_PER_POINT) {
            Ok(v) => q[i] = v,
            Err(_) => return AnnotationRect::Malformed,
        }
    }
    // PDF writes `/Rect` as two opposite corners in either order; normalizing is reading it, not
    // changing it. Note this is **user space** — the caller flips it into the artifact's
    // top-left system, exactly as a glyph origin is flipped.
    match QRect::new(
        q[0].min(q[2]),
        q[1].min(q[3]),
        q[0].max(q[2]),
        q[1].max(q[3]),
    ) {
        Ok(r) => AnnotationRect::Declared(r),
        Err(_) => AnnotationRect::Malformed,
    }
}

/// Bit positions set in `bits` that this profile names, in ascending order.
fn named_bits(bits: i64, table: &[(u32, &str)]) -> Vec<String> {
    table
        .iter()
        .filter(|(pos, _)| is_set(bits, *pos))
        .map(|(_, name)| (*name).to_string())
        .collect()
}

/// Bit positions set in `bits` that this profile has no name for.
fn unnamed_bits(bits: i64, table: &[(u32, &str)]) -> Vec<u32> {
    (1..=32)
        .filter(|pos| is_set(bits, *pos) && !table.iter().any(|(p, _)| p == pos))
        .collect()
}

fn is_set(bits: i64, position: u32) -> bool {
    (1..=32).contains(&position) && (bits >> (position - 1)) & 1 == 1
}

fn as_f64(o: &Object) -> Option<f64> {
    match o {
        Object::Integer(i) => Some(*i as f64),
        Object::Real(r) => Some(f64::from(*r)),
        _ => None,
    }
}

/// Follow one level of indirection, if there is one.
fn resolve<'a>(doc: &'a lopdf::Document, o: Option<&'a Object>) -> Option<&'a Object> {
    match o? {
        Object::Reference(id) => doc.get_object(*id).ok(),
        other => Some(other),
    }
}

fn name_at(doc: &lopdf::Document, dict: &Dictionary, key: &[u8]) -> Option<String> {
    match resolve(doc, dict.get(key).ok())? {
        Object::Name(n) => Some(String::from_utf8_lossy(n).into_owned()),
        _ => None,
    }
}

fn int_at(doc: &lopdf::Document, dict: &Dictionary, key: &[u8]) -> Option<i64> {
    match resolve(doc, dict.get(key).ok())? {
        Object::Integer(i) => Some(*i),
        _ => None,
    }
}

fn text_at(doc: &lopdf::Document, dict: &Dictionary, key: &[u8]) -> Option<String> {
    match resolve(doc, dict.get(key).ok())? {
        Object::String(bytes, _) => Some(decode_text(bytes)),
        _ => None,
    }
}

/// Decode a PDF text string, **refusing the bytes this engine cannot decode** rather than
/// substituting for them.
///
/// The same two encodings as [`decode_text`] (§7.9.2.2), plus UTF-8 behind its byte-order mark
/// (ISO 32000-2 §7.9.2.2.1). Its UTF-16BE branch also refuses half a code unit and a language
/// escape rather than trimming or decoding them. Its PDFDocEncoding branch reads the derived
/// table in [`crate::pdfdoc`] and refuses the four codes that table's three sources disagree over
/// — `0x1B`, `0x7F`, `0x9F` and `0xAD` — and every control character, where [`decode_text`]
/// substitutes U+FFFD or keeps the control.
///
/// That difference is the reason there are two. A label may lose a byte to U+FFFD: losing a whole
/// annotation over one unmappable byte in its author's name would delete content to protect a
/// string nobody cites. An outline title is the document's own word on its structure, so a byte
/// this engine cannot read leaves the title absent and counted, which is the engine's ordinary
/// answer to *I could not read this* — never a title that reads as well-formed and is not.
pub(crate) fn decode_text_strict(bytes: &[u8]) -> Option<String> {
    strict(bytes, b"")
}

/// [`decode_text_strict`] for a field's value or an annotation's `/Contents` (review 2026-09-26),
/// which also admits the three line controls PDFDocEncoding shares with ASCII — tab, line
/// feed, carriage return — because a multi-line field or comment writes them, and they are text.
pub(crate) fn decode_content_strict(bytes: &[u8]) -> Option<String> {
    strict(bytes, b"\t\n\r")
}

/// The strict decode, admitting the C0 controls in `controls` besides.
fn strict(bytes: &[u8], controls: &[u8]) -> Option<String> {
    if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        // An odd trailing byte is half a code unit, and U+001B opens a language escape (§7.9.2.2)
        // whose code is not text: refused, not trimmed and not decoded as characters.
        if bytes.len() % 2 != 0 {
            return None;
        }
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16(&units)
            .ok()
            .filter(|text| !text.contains('\u{1b}'));
    }
    // ISO 32000-2 §7.9.2.2.1: UTF-8 behind its byte-order mark.
    if let Some(utf8) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8(utf8.to_vec()).ok();
    }
    // A UTF-16LE byte-order mark, which no PDF version lets a text string use. Read as
    // PDFDocEncoding, as the branch below would, it is `ÿþ` and mojibake after it, where qpdf
    // reads UTF-16LE: refused rather than read either way.
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return None;
    }
    // PDFDocEncoding, through the derived table: a code its three sources disagree over is
    // refused rather than guessed, and so is a control character `controls` does not admit.
    bytes
        .iter()
        .map(|&b| match crate::pdfdoc::PDFDOC[usize::from(b)] {
            Some(c) if !c.is_control() || controls.contains(&b) => Some(c),
            _ => None,
        })
        .collect()
}

/// Decode a PDF text string.
///
/// Two encodings are legal here (PDF 32000-1 §7.9.2.2): UTF-16BE behind a byte-order mark, and
/// PDFDocEncoding otherwise, read through the derived table in [`crate::pdfdoc`]. A code that
/// table cannot read becomes `U+FFFD` **only here**, in a dictionary string, and never in page
/// text, where an undecodable code refuses the run instead.
///
/// The asymmetry is deliberate. A run's text is evidence a citation is checked against, so a
/// substituted character there would be a character the document does not contain sitting in the
/// evidence. A field's title or an annotation's author name is a label, and losing the whole
/// annotation over one unmappable byte in its author's name would delete content to protect a
/// string nobody cites.
pub(crate) fn decode_text(bytes: &[u8]) -> String {
    if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    bytes
        .iter()
        .map(|&b| crate::pdfdoc::PDFDOC[usize::from(b)].unwrap_or('\u{FFFD}'))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_and_unnamed_flag_bits_partition_the_word() {
        // Bit 1 (read_only) and bit 20, which this profile does not name.
        let bits = 0b1000_0000_0000_0000_0001i64;
        assert_eq!(named_bits(bits, FIELD_FLAGS), vec!["read_only"]);
        assert_eq!(unnamed_bits(bits, FIELD_FLAGS), vec![20]);
    }

    #[test]
    fn an_unnamed_flag_is_kept_rather_than_dropped() {
        // A bit nobody named is still something the document said. Dropping it would make an
        // unread flag indistinguishable from an unset one.
        let bits = 1 << 27;
        assert!(named_bits(bits, ANNOT_FLAGS).is_empty());
        assert_eq!(unnamed_bits(bits, ANNOT_FLAGS), vec![28]);
    }

    #[test]
    fn hidden_is_reported_and_never_acted_on() {
        // `/F` bit 2. The flag is data; nothing in this module filters on it.
        assert!(named_bits(0b10, ANNOT_FLAGS).contains(&"hidden".to_string()));
        let src = include_str!("forms.rs");
        let code = src
            .split("\n#[cfg(test)]\nmod tests {")
            .next()
            .expect("split yields a first part");
        assert!(
            code.contains("pub fn read_page_objects"),
            "the guard did not reach the walk"
        );
        for dropping in ["if hidden", "!hidden", "retain(", "filter(|a|"] {
            assert!(
                !code.contains(dropping),
                "`{dropping}` looks like the walk filtering annotations. Flags are DATA: an \
                 annotation the document asked a viewer not to draw is still content it contains, \
                 and deleting it is an edit this engine made on the reader's behalf"
            );
        }
    }

    #[test]
    fn a_utf16_text_string_decodes_through_its_byte_order_mark() {
        let mut bytes = vec![0xFE, 0xFF];
        for u in "héllo".encode_utf16() {
            bytes.extend_from_slice(&u.to_be_bytes());
        }
        assert_eq!(decode_text(&bytes), "héllo");
    }

    /// **The strict decoder refuses what it used to guess** (review 2026-09-26): a code the
    /// derived PDFDocEncoding table's sources part over, a control character, half a UTF-16 code
    /// unit and a language escape, and a UTF-16LE byte-order mark; and it reads a
    /// UTF-8 title (ISO 32000-2 §7.9.2.2.1) as UTF-8. `0xA0`, refused here until
    /// `docs/29-OUTLINES-SCOPE.md` §9 `S-ENC`, reads as the euro sign it is.
    #[test]
    fn the_strict_decoder_refuses_what_it_would_have_guessed() {
        assert_eq!(
            decode_text_strict(b"Price \xa05").as_deref(),
            Some("Price \u{20ac}5"),
            "0xA0 is the euro sign"
        );
        assert_eq!(
            decode_text_strict(b"co\xadop"),
            None,
            "the decoders part over 0xAD"
        );
        assert_eq!(decode_text_strict(b"a\x01b"), None, "a control character");
        assert_eq!(
            decode_text_strict(b"\xef\xbb\xbfCaf\xc3\xa9").as_deref(),
            Some("Caf\u{e9}")
        );
        assert_eq!(
            decode_text_strict(b"\xfe\xff\x00\x1ben\x00\x1b\x00H\x00i"),
            None,
            "a language escape"
        );
        assert_eq!(
            decode_text_strict(b"\xfe\xff\x00A\x00"),
            None,
            "half a code unit"
        );
        assert_eq!(
            decode_text_strict(b"\xff\xfe-N\xfdV"),
            None,
            "a UTF-16LE byte-order mark, which qpdf reads as `中国` and PDFDocEncoding as `ÿþ-NýV`"
        );
        assert_eq!(decode_text_strict(b"Caf\xe9").as_deref(), Some("Caf\u{e9}"));
    }

    #[test]
    fn a_pdfdoc_text_string_decodes_as_latin1() {
        assert_eq!(decode_text(b"Total due"), "Total due");
        assert_eq!(decode_text(&[0x41, 0xE9]), "Aé");
    }

    /// **PDFDocEncoding is read through the derived table** (`docs/29-OUTLINES-SCOPE.md` §9
    /// `S-ENC`): the three codes this repository's outlines write, a diacritic, a bullet and the
    /// euro sign — and a code the table's three sources part over, which the strict decoder
    /// refuses and the lenient one reads as U+FFFD, as its doc comment always said it did.
    #[test]
    fn pdfdoc_codes_decode_through_the_derived_table() {
        assert_eq!(
            decode_text_strict(b"a\x85b\x84c\x90d").as_deref(),
            Some("a\u{2013}b\u{2014}c\u{2019}d")
        );
        assert_eq!(decode_text(b"\x18\x80\xa0"), "\u{2d8}\u{2022}\u{20ac}");
        for contested in [0x1B, 0x7F, 0x9F, 0xAD] {
            assert_eq!(
                decode_text_strict(&[b'a', contested]),
                None,
                "{contested:#04x}"
            );
            assert_eq!(
                decode_text(&[b'a', contested]),
                "a\u{fffd}",
                "{contested:#04x}"
            );
        }
    }

    /// **The table cannot move text this engine already read, nor yield a C1 control**
    /// (`docs/29-OUTLINES-SCOPE.md` §8 bar 3) — re-checked with no external source, as
    /// `crate::encoding` re-checks `crate::winansi_names`.
    #[test]
    fn the_derived_table_keeps_latin1_and_never_yields_c1() {
        for code in (0x20u8..=0x7E).chain(0xA1..=0xFF).filter(|&c| c != 0xAD) {
            assert_eq!(
                crate::pdfdoc::PDFDOC[usize::from(code)],
                Some(char::from(code)),
                "{code:#04x}"
            );
        }
        assert!(crate::pdfdoc::PDFDOC
            .iter()
            .flatten()
            .all(|c| !('\u{80}'..='\u{9f}').contains(c)));
    }

    #[test]
    fn a_field_value_never_becomes_a_boolean() {
        // `/Off` and `/Yes` are the common spellings and not the only legal ones. Converting them
        // would be this engine's reading rather than the document's text.
        let v = FieldValue::Name("Off".into());
        assert_eq!(v.as_text(), "Off");
        let s = format!("{v:?}");
        assert!(!s.contains("false") && !s.contains("true"), "{s}");
    }

    #[test]
    fn an_absent_value_is_not_an_empty_string() {
        // A blank form is a real state, and it is not the same as a field filled in with nothing.
        assert_eq!(FieldValue::Absent.as_text(), "");
        assert_ne!(FieldValue::Absent, FieldValue::Text(String::new()));
    }
}
