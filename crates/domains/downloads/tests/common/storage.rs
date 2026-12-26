//! A storage that serves one file, with ranges and validators, and the faults a test gives it.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::raw::{Gate, Raw, Step};

/// Where the storage departs from the standard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Manner {
    /// Nowhere: a range is served when `If-Range` names the version it has.
    #[default]
    Standard,
    /// It answers every request with the whole file.
    NoRanges,
    /// It serves the range of whatever version it has.
    IgnoresIfRange,
    /// It does that, and does not say which version it is.
    Nameless,
    /// It serves the range one byte late.
    Shifted,
    /// It names another total.
    OtherTotal,
    /// It serves the range of a compressed form.
    Compressed,
    /// It answers 416 to every range.
    Refuses,
    /// It answers 500 to every range.
    Fails,
    /// It takes a request for a range and says nothing.
    Hangs,
    /// It answers 429 to every range.
    Busy,
    /// Another host answers in its place: 200 with this type and a page of its own.
    Portal(&'static str),
}

/// A version of the file, and the header that names it, if any.
#[derive(Debug, Clone, Default)]
pub struct Edition {
    /// The bytes.
    pub bytes: Vec<u8>,
    /// The line with the validator, as `ETag: "one"`, with its line end.
    pub named: String,
}

#[derive(Debug, Default)]
struct Shelf {
    edition: Edition,
    manner: Manner,
    script: VecDeque<Manner>,
    cuts: VecDeque<usize>,
    gate: Option<Arc<Gate>>,
    heads: Vec<String>,
}

/// The page of a captive portal.
pub const PORTAL: &[u8] = b"<!DOCTYPE html><html><body>Sign in to the Wi-Fi</body></html>";

/// When every answer is given.
const DATE: &str = "Date: Tue, 01 Dec 2026 10:00:00 GMT\r\n";

/// The storage.
#[derive(Debug, Clone, Default)]
pub struct Storage(Arc<Mutex<Shelf>>);

/// What a request asks for: the first byte, and the version it wants it of.
struct Wanted {
    first: usize,
    version: String,
}

fn line<'head>(head: &'head str, name: &str) -> Option<&'head str> {
    let found = |line: &'head str| line.strip_prefix(name)?.strip_prefix(": ");
    head.lines().find_map(found)
}

fn wanted(head: &str) -> Option<Wanted> {
    let range = line(head, "range")?;
    let first = range.strip_prefix("bytes=")?.strip_suffix('-')?;
    Some(Wanted {
        first: first.parse().ok()?,
        version: line(head, "if-range").unwrap_or_default().to_owned(),
    })
}

fn response(status: &str, headers: &str, length: usize) -> Vec<u8> {
    format!("HTTP/1.1 {status}\r\n{headers}Content-Length: {length}\r\nConnection: close\r\n\r\n")
        .into_bytes()
}

fn portal(media: &str) -> (Vec<u8>, Vec<u8>) {
    let typed = format!("Content-Type: {media}\r\n");
    (response("200 OK", &typed, PORTAL.len()), PORTAL.to_vec())
}

impl Shelf {
    fn is_current(&self, wanted: &Wanted) -> bool {
        let named = self.edition.named.trim_end().to_lowercase();
        named.ends_with(&wanted.version) && !wanted.version.is_empty()
    }

    fn whole(&self) -> (Vec<u8>, Vec<u8>) {
        let bytes = self.edition.bytes.clone();
        let headers = format!("{DATE}{}", self.edition.named);
        (response("200 OK", &headers, bytes.len()), bytes)
    }

    fn part(&self, first: usize) -> (Vec<u8>, Vec<u8>) {
        let bytes = self.edition.bytes.get(first..).unwrap_or_default().to_vec();
        let last = self.edition.bytes.len().saturating_sub(1);
        let total = match self.manner {
            Manner::OtherTotal => last,
            _ => self.edition.bytes.len(),
        };
        let extra = match self.manner {
            Manner::Compressed => "Content-Encoding: gzip\r\n",
            _ => "",
        };
        let version = match self.manner {
            Manner::Nameless => "",
            _ => self.edition.named.as_str(),
        };
        let headers =
            format!("{DATE}Content-Range: bytes {first}-{last}/{total}\r\n{extra}{version}");
        (
            response("206 Partial Content", &headers, bytes.len()),
            bytes,
        )
    }

    fn answer(&self, head: &str) -> (Vec<u8>, Vec<u8>) {
        let empty = |status| (response(status, "", 0), Vec::new());
        match (self.manner, wanted(head)) {
            (Manner::Portal(media), _) => portal(media),
            (Manner::Busy, Some(_)) => empty("429 Too Many Requests"),
            (Manner::NoRanges, _) | (_, None) => self.whole(),
            (Manner::Refuses, _) => empty("416 Range Not Satisfiable"),
            (Manner::Fails, _) => empty("500 Internal Server Error"),
            (Manner::Hangs, _) => (Vec::new(), Vec::new()),
            (Manner::Shifted, Some(wanted)) => self.part(wanted.first.saturating_add(1)),
            (Manner::Standard, Some(wanted)) if !self.is_current(&wanted) => self.whole(),
            (_, Some(wanted)) => self.part(wanted.first),
        }
    }

    /// The answer, cut or held where the test said.
    fn steps(&mut self, asked: &str) -> Vec<Step> {
        self.heads.push(asked.to_owned());
        self.manner = self.script.pop_front().unwrap_or(self.manner);
        let (opening, bytes) = self.answer(asked);
        let cut = self.cuts.pop_front().unwrap_or(bytes.len());
        let (sent, rest) = bytes.split_at(cut.min(bytes.len()));
        let mut steps = vec![Step::Send([opening, sent.to_vec()].concat())];
        let held = self.gate.take_if(|_| !rest.is_empty());
        steps.extend(held.map(Step::Wait));
        let hangs = self.manner == Manner::Hangs && wanted(asked).is_some();
        steps.extend(hangs.then(|| Step::Wait(Gate::new())));
        steps
    }
}

impl Storage {
    /// A storage with `bytes`, whose version `named` names, at `path` of `raw`.
    #[must_use]
    pub fn at(raw: &Raw, path: &str, edition: Edition) -> Self {
        let storage = Self::default();
        storage.replace(edition);
        let shared = storage.clone();
        raw.serve_with(path, Arc::new(move |head| shared.shelf().steps(head)));
        storage
    }

    fn shelf(&self) -> MutexGuard<'_, Shelf> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Puts another version in place of the file.
    pub fn replace(&self, edition: Edition) {
        self.shelf().edition = edition;
    }

    /// Changes how it answers.
    pub fn behave(&self, manner: Manner) {
        self.shelf().manner = manner;
    }

    /// Changes how it answers the next requests, one each; it stays with the last.
    pub fn behave_in_turn(&self, manners: impl IntoIterator<Item = Manner>) {
        self.shelf().script.extend(manners);
    }

    /// Cuts the next answers after so many bytes of their bodies.
    pub fn cut(&self, after: impl IntoIterator<Item = usize>) {
        self.shelf().cuts.extend(after);
    }

    /// Cuts no answer any more.
    pub fn mend(&self) {
        self.shelf().cuts.clear();
    }

    /// Holds an answer after so many bytes: the one after the cuts there are.
    #[must_use]
    pub fn hold(&self, after: usize) -> Arc<Gate> {
        let gate = Gate::new();
        self.shelf().gate = Some(Arc::clone(&gate));
        self.cut([after]);
        gate
    }

    /// The first byte each request asked for: `None` for one of the whole file.
    #[must_use]
    pub fn asked(&self) -> Vec<Option<usize>> {
        let first = |head: &String| wanted(head).map(|wanted| wanted.first);
        self.heads().iter().map(first).collect()
    }

    /// The heads of the requests, in lower case.
    #[must_use]
    pub fn heads(&self) -> Vec<String> {
        self.shelf().heads.clone()
    }
}
