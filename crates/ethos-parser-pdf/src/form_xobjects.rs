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

//! Form XObjects a page draws (`docs/30-FORM-XOBJECTS-SCOPE.md`).
//!
//! A `Do` naming a `/Form` runs a content stream the page draws, so the text it shows is page
//! text. A form is resolved the first time a page draws it — its operations, its `/Matrix` and its
//! own resources — and [`crate::content::Interpreter`] runs it where the `Do` stands. The
//! interpreter still holds no document: it asks a [`FormResolver`] by object id.
//!
//! What a page may cost is decision #34's, forms included: a form's operations come out of the
//! page's operation allowance when it is decoded, and again each time it is run, and its decoded
//! bytes are charged to the document's budget.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::sync::Arc;

use ethos_parser_core::EngineError;

use crate::fonts::Font;
use crate::text_state::Matrix;

/// How deep forms may nest before a `Do` is not entered and counted (§7). The deepest in
/// ParseBench's 2,078 pages is 3.
pub(crate) const MAX_FORM_DEPTH: usize = 8;

/// One form XObject, ready to run.
#[derive(Debug)]
pub(crate) struct Form {
    /// Its content stream's operations.
    pub(crate) operations: Vec<lopdf::content::Operation>,
    /// What holding them costs, and running them once: [`crate::budget::content_cost`].
    pub(crate) cost: usize,
    /// Its `/Matrix`, the identity where it states none.
    pub(crate) matrix: Matrix,
    /// The fonts its own `/Resources` name, or the page's where it has none (§4).
    pub(crate) fonts: BTreeMap<String, Arc<Font>>,
    /// The XObjects its own `/Resources` name, or the page's where it has none.
    pub(crate) xobjects: BTreeMap<String, lopdf::ObjectId>,
    /// What its own `/OC` makes of everything it draws (decision #139), `None` where a viewer
    /// shows it.
    pub(crate) layer: Option<crate::layers::Layer>,
    /// The names its resources' `/Properties` give content a viewer does not show, which a
    /// `BDC /OC` inside it names (decision #139).
    pub(crate) layers: BTreeMap<Vec<u8>, crate::layers::Layer>,
    /// Its `/BBox`, `[x0 y0 x1 y1]` in form space, where it states four numbers (decision #139).
    pub(crate) bbox: Option<[f64; 4]>,
    /// The names its resources' `/ExtGState` gives graphics states that change no fill's colour
    /// (decision #139).
    pub(crate) plain_states: std::collections::BTreeSet<Vec<u8>>,
    /// The names its resources' `/ColorSpace` gives spaces whose components read as a device
    /// colour's, each with how many it has (decision #156).
    pub(crate) colour_spaces: std::collections::BTreeMap<Vec<u8>, u8>,
}

/// What an XObject is to the interpreter.
pub(crate) enum Lookup {
    /// Not a form this profile runs: an image, a stream with no readable `/Subtype`, a form lost
    /// to its `/Length`, or one whose `/Matrix` is not six numbers. Placed and counted as before.
    NotRun,
    /// A form, ready to run.
    Form(Arc<Form>),
    /// A form whose operations pass what is left of the page's operation allowance.
    PastLimit,
}

/// Resolves an XObject's object id to what it is to the interpreter.
pub(crate) type FormResolver<'a> = dyn Fn(lopdf::ObjectId) -> Result<Lookup, EngineError> + 'a;

/// A form XObject's stream and matrix, or `None` when `id` is not a form this profile runs.
pub(crate) fn form_stream(
    doc: &lopdf::Document,
    id: lopdf::ObjectId,
) -> Option<(&lopdf::Stream, Matrix)> {
    let stream = doc.get_object(id).ok()?.as_stream().ok()?;
    if stream
        .dict
        .get(b"Subtype")
        .and_then(lopdf::Object::as_name)
        .ok()?
        != b"Form"
    {
        return None;
    }
    let matrix = match stream.dict.get(b"Matrix") {
        Err(_) => Matrix::IDENTITY,
        Ok(m) => {
            let items = m.as_array().ok().filter(|items| items.len() == 6)?;
            crate::content::matrix_operands(items).ok()?
        }
    };
    Some((stream, matrix))
}

/// A form's own `/Resources`, or the page's where it states none — PDF 32000-1 §7.8.3 permits
/// that and marks it obsolete.
pub(crate) fn form_resources(
    doc: &lopdf::Document,
    form: &lopdf::Dictionary,
    page_dict: &lopdf::Dictionary,
) -> Option<lopdf::Dictionary> {
    match form.get(b"Resources") {
        Ok(own) => crate::fonts::resolve_dict(doc, Some(own)),
        Err(_) => crate::extract::page_resources(doc, page_dict),
    }
}

/// The forms one page draws, each resolved the first time it is drawn.
pub(crate) struct PageForms<'d> {
    doc: &'d crate::document::Document,
    page_dict: &'d lopdf::Dictionary,
    page_number: u32,
    budget: &'d crate::budget::ContentBudget,
    /// What is left of the page's operation allowance for decoding forms.
    ops_left: Cell<usize>,
    /// Whether the page may be read again alone, past its allowance: what its forms decode is then
    /// held apart, not charged, and charged with the page once it is read through
    /// ([`Self::held`]), so a page read again is charged its forms once.
    again: bool,
    /// The bytes held apart for forms decoded whole, while `again`.
    held: Cell<usize>,
    cache: RefCell<BTreeMap<lopdf::ObjectId, Option<Arc<Form>>>>,
}

impl<'d> PageForms<'d> {
    /// The forms of the page `page_dict`, decoded within `ops_left` operations between them, for a
    /// page read `again` alone past them or not.
    pub(crate) fn new(
        doc: &'d crate::document::Document,
        page_dict: &'d lopdf::Dictionary,
        page_number: u32,
        budget: &'d crate::budget::ContentBudget,
        ops_left: usize,
        again: bool,
    ) -> Self {
        Self {
            doc,
            page_dict,
            page_number,
            budget,
            ops_left: Cell::new(ops_left),
            again,
            held: Cell::new(0),
            cache: RefCell::new(BTreeMap::new()),
        }
    }

    /// The bytes the page's forms decoded and held apart, for the page to charge once it is read
    /// through.
    pub(crate) fn held(&self) -> usize {
        self.held.get()
    }

    /// What `id` is to the interpreter.
    ///
    /// # Errors
    ///
    /// What the page's own stream would be refused for — a filter that does not decode, an
    /// operator outside Table A.1 — and a font of the form's that does not load.
    pub(crate) fn resolve(&self, id: lopdf::ObjectId) -> Result<Lookup, EngineError> {
        if let Some(hit) = self.cache.borrow().get(&id) {
            return Ok(hit.clone().map_or(Lookup::NotRun, Lookup::Form));
        }
        let doc = self.doc.inner();
        let Some((stream, matrix)) = form_stream(doc, id) else {
            self.cache.borrow_mut().insert(id, None);
            return Ok(Lookup::NotRun);
        };
        let label = format!("page {}, form {} {} R", self.page_number, id.0, id.1);
        let Some((operations, bytes, cost)) = crate::extract::content_operations(
            doc,
            &label,
            vec![id],
            self.ops_left.get(),
            self.budget,
            self.again,
        )?
        else {
            return Ok(Lookup::PastLimit);
        };
        self.ops_left.set(self.ops_left.get() - cost);
        if self.again {
            self.budget.set_aside(bytes)?;
            self.held.set(self.held.get().saturating_add(bytes));
        } else {
            self.budget.charge(bytes, 0)?;
        }
        let resources = form_resources(doc, &stream.dict, self.page_dict);
        let (fonts, xobjects) = match &resources {
            Some(r) => (
                crate::fonts::load_fonts(self.doc, r)?,
                crate::images::resource_xobjects(doc, r),
            ),
            None => (BTreeMap::new(), BTreeMap::new()),
        };
        let switches = self.doc.layers();
        let form = Arc::new(Form {
            operations,
            cost,
            matrix,
            fonts,
            xobjects,
            layer: (stream.dict.get(b"OC").ok()).and_then(|oc| switches.layer(doc, oc)),
            layers: switches.names(doc, resources.as_ref()),
            plain_states: crate::layers::plain_states(doc, resources.as_ref()),
            colour_spaces: crate::layers::device_like_spaces(doc, resources.as_ref()),
            // Each number read through its reference, and four of them or no box (review).
            bbox: crate::fonts::resolve_array(doc, stream.dict.get(b"BBox").ok()).and_then(|b| {
                let n: Vec<f64> = b
                    .iter()
                    .map(|o| crate::fonts::resolve_object(doc, Some(o))?.as_float().ok())
                    .map(|v| v.map(f64::from))
                    .collect::<Option<_>>()?;
                match n[..] {
                    [a, b, c, d] => Some([a.min(c), b.min(d), a.max(c), b.max(d)]),
                    _ => None,
                }
            }),
        });
        self.cache.borrow_mut().insert(id, Some(Arc::clone(&form)));
        Ok(Lookup::Form(form))
    }

    /// The forms this page resolved, which are the forms it drew.
    pub(crate) fn drawn(&self) -> Vec<Arc<Form>> {
        self.cache.borrow().values().flatten().cloned().collect()
    }
}
