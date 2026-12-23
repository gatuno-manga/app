//! The settings file as a JSON value tree, typed on read. A write patches one key and leaves
//! every other key, known or not, as it was.

use serde_json::{Map, Value};

use super::reader_document;
use crate::domain::{
    BookType, DownloadNetwork, DownloadRules, ReaderValues, SensitiveContent, Theme,
};

/// The version this build writes into a file that has none.
const VERSION: u64 = 1;

const THEME: [&str; 2] = ["appearance", "theme"];
const SENSITIVE: [&str; 2] = ["content", "sensitive_content"];
const DOWNLOADS: &str = "downloads";
const READER: &str = "reader";

/// The parsed file. Anything that is not a JSON object is an empty document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Document(Map<String, Value>);

fn stamped(mut map: Map<String, Value>) -> Map<String, Value> {
    // A file with no integer version is stamped; a higher version is never lowered.
    if !map.get("version").is_some_and(Value::is_u64) {
        map.insert("version".to_owned(), Value::from(VERSION));
    }
    map
}

fn object_of(value: Option<Value>) -> Map<String, Value> {
    match value {
        Some(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

const fn with_rule(rules: DownloadRules, rule: (BookType, DownloadNetwork)) -> DownloadRules {
    rules.with(rule.0, rule.1)
}

impl Document {
    pub(crate) fn parse(text: Option<&str>) -> Self {
        let parsed = text.and_then(|raw| serde_json::from_str::<Value>(raw).ok());
        Self(object_of(parsed))
    }

    /// Whether `text` is a JSON object, the only shape that is a settings file.
    pub(crate) fn is_object(text: &str) -> bool {
        matches!(serde_json::from_str::<Value>(text), Ok(Value::Object(_)))
    }

    pub(crate) fn render(&self) -> String {
        let map = stamped(self.0.clone());
        serde_json::to_string_pretty(&Value::Object(map)).unwrap_or_default()
    }

    fn text(&self, path: [&str; 2]) -> Option<&str> {
        let [group, key] = path;
        self.0.get(group)?.get(key)?.as_str()
    }

    /// Sets `path` to `wire`; a group that is not an object is replaced by one.
    fn put(&mut self, path: [&str; 2], wire: &str) {
        let [group, key] = path;
        let mut object = object_of(self.0.remove(group));
        object.insert(key.to_owned(), Value::from(wire));
        self.0.insert(group.to_owned(), Value::Object(object));
    }

    pub(crate) fn theme(&self) -> Theme {
        self.text(THEME)
            .and_then(Theme::from_wire)
            .unwrap_or_default()
    }

    pub(crate) fn sensitive_content(&self) -> SensitiveContent {
        self.text(SENSITIVE)
            .and_then(SensitiveContent::from_wire)
            .unwrap_or_default()
    }

    fn download_rule(&self, book_type: BookType) -> DownloadNetwork {
        self.text([DOWNLOADS, book_type.as_wire()])
            .and_then(DownloadNetwork::from_wire)
            .unwrap_or_default()
    }

    pub(crate) fn download_rules(&self) -> DownloadRules {
        BookType::ALL
            .into_iter()
            .map(|book_type| (book_type, self.download_rule(book_type)))
            .fold(DownloadRules::default(), with_rule)
    }

    pub(crate) fn set_theme(&mut self, theme: Theme) {
        self.put(THEME, theme.as_wire());
    }

    pub(crate) fn set_sensitive_content(&mut self, value: SensitiveContent) {
        self.put(SENSITIVE, value.as_wire());
    }

    pub(crate) fn set_download_rule(&mut self, book_type: BookType, network: DownloadNetwork) {
        self.put([DOWNLOADS, book_type.as_wire()], network.as_wire());
    }

    pub(crate) fn reader(&self) -> ReaderValues {
        reader_document::read(self.0.get(READER).and_then(Value::as_object))
    }

    /// A copy with the reader values that differ between `was` and `now` stored; a `reader`
    /// group that is not an object is replaced by one.
    pub(crate) fn with_reader(&self, was: &ReaderValues, now: &ReaderValues) -> Self {
        let mut map = self.0.clone();
        let mut object = object_of(map.remove(READER));
        reader_document::write(&mut object, was, now);
        map.insert(READER.to_owned(), Value::Object(object));
        Self(map)
    }
}
