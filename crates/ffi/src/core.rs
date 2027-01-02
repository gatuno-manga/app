//! `UniFFI` bindings of the `gatuno-core` crate: the newtypes that cross the boundary as custom
//! types, and the shared error codes.
//!
//! A newtype crosses as ADR 0002 decided: a custom type over its primitive, mapped in
//! `uniffi.toml` to a Kotlin `@JvmInline value class`. `gatuno-core` cannot declare it
//! (std and `thiserror` only, and the field is private), so each is declared here as a custom
//! type of a foreign crate: lifted through the validating constructor, lowered through the
//! accessor. To add one, add a line to `crossing_newtypes!`, a `custom_types` block to
//! `uniffi.toml` and a value class to `android-native/core`; the test below fails until all
//! three agree.

use gatuno_app::config::{
    BootstrapDir, CoverDir, DownloadDir, LogDir, PageCacheDir, SettingsFile, StoreDir, TrashDir,
};
use gatuno_core::{BookId, ChapterId, DeviceId, ErrorCode, Generation, ServerOrigin, UserId};
use gatuno_device::ElapsedRealtime;
use gatuno_profile::domain::UploadId;
use gatuno_reader::domain::{ImageSource, LinkTarget};

use crate::gate::Gate;

/// The `core` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct CoreInfo {
    _inner: gatuno_core::CoreInfo,
    _gate: Gate,
}

impl CoreInfo {
    /// Builds the object over the crate's own.
    pub(crate) const fn build(gate: Gate) -> Self {
        Self {
            _inner: gatuno_core::CoreInfo::build(),
            _gate: gate,
        }
    }
}

/// Declares each crossing newtype as a `UniFFI` custom type, and lists their names.
macro_rules! crossing_newtypes {
    ($($name:ident: $primitive:ty, try_lift: |$raw:ident| $lift:expr, lower: |$value:ident| $lower:expr;)+) => {
        $(
            uniffi::custom_type!($name, $primitive, {
                remote,
                try_lift: |$raw| $lift,
                lower: |$value| $lower,
            });
        )+

        /// The name of every newtype declared above.
        #[cfg(test)]
        const CROSSING_NEWTYPES: &[&str] = &[$(stringify!($name)),+];
    };
}

crossing_newtypes! {
    UserId: String, try_lift: |text| Ok(UserId::new(&text)?), lower: |value| value.as_str().to_owned();
    BookId: String, try_lift: |text| Ok(BookId::new(&text)?), lower: |value| value.as_str().to_owned();
    ChapterId: String, try_lift: |text| Ok(ChapterId::new(&text)?), lower: |value| value.as_str().to_owned();
    DeviceId: String, try_lift: |text| Ok(DeviceId::new(&text)?), lower: |value| value.as_str().to_owned();
    ServerOrigin: String, try_lift: |text| Ok(ServerOrigin::new(&text)?), lower: |value| value.as_str().to_owned();
    Generation: u64, try_lift: |number| Ok(Generation::new(number)), lower: |value| value.value();
    ElapsedRealtime: u64, try_lift: |millis| Ok(ElapsedRealtime::from_millis(millis)), lower: |value| value.as_millis();
    BootstrapDir: String, try_lift: |text| Ok(BootstrapDir::new(text)), lower: |value| value.as_path().to_string_lossy().into_owned();
    SettingsFile: String, try_lift: |text| Ok(SettingsFile::new(text)), lower: |value| value.as_path().to_string_lossy().into_owned();
    StoreDir: String, try_lift: |text| Ok(StoreDir::new(text)), lower: |value| value.as_path().to_string_lossy().into_owned();
    CoverDir: String, try_lift: |text| Ok(CoverDir::new(text)), lower: |value| value.as_path().to_string_lossy().into_owned();
    PageCacheDir: String, try_lift: |text| Ok(PageCacheDir::new(text)), lower: |value| value.as_path().to_string_lossy().into_owned();
    DownloadDir: String, try_lift: |text| Ok(DownloadDir::new(text)), lower: |value| value.as_path().to_string_lossy().into_owned();
    LogDir: String, try_lift: |text| Ok(LogDir::new(text)), lower: |value| value.as_path().to_string_lossy().into_owned();
    TrashDir: String, try_lift: |text| Ok(TrashDir::new(text)), lower: |value| value.as_path().to_string_lossy().into_owned();
    LinkTarget: String, try_lift: |text| Ok(LinkTarget::new(&text)?), lower: |value| value.as_str().to_owned();
    UploadId: u64, try_lift: |number| Ok(UploadId::new(number)), lower: |value| value.value();
    ImageSource: String, try_lift: |text| Ok(ImageSource::new(&text)?), lower: |value| value.as_str().to_owned();
}

/// The shared error codes. Declared again here so `UniFFI` implements its traits for the core
/// type itself; the compiler checks that the list matches the enum.
#[uniffi::remote(Error)]
pub enum ErrorCode {
    Offline,
    Transient,
    Unauthorized,
    NoAccess,
    SessionEnded,
    Validation,
    TooManyRequests,
    ServerError,
    NotFound,
    ChangingServer,
    NoServer,
    Tls,
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs::{read_dir, read_to_string};
    use std::path::{Path, PathBuf};

    use gatuno_core::{BookId, ChapterId, DeviceId, ErrorCode, Generation, ServerOrigin, UserId};
    use uniffi::{Lift, Lower};

    use super::CROSSING_NEWTYPES;
    use crate::UniFfiTag;

    const SAMPLE: &str = "123e4567-e89b-12d3-a456-426614174000";

    fn lift_text<T: Lift<UniFfiTag>>(text: &str) -> uniffi::Result<T> {
        let mut buffer = Vec::new();
        <String as Lower<UniFfiTag>>::write(text.to_owned(), &mut buffer);
        T::try_read(&mut buffer.as_slice())
    }

    fn lower_text<T: Lower<UniFfiTag>>(value: T) -> String {
        let mut buffer = Vec::new();
        T::write(value, &mut buffer);
        <String as Lift<UniFfiTag>>::try_read(&mut buffer.as_slice()).unwrap()
    }

    #[test]
    fn a_valid_value_lifts_and_lowers_to_its_text() {
        let upper = SAMPLE.to_ascii_uppercase();
        assert_eq!(lower_text(lift_text::<UserId>(&upper).unwrap()), SAMPLE);
        assert_eq!(lower_text(lift_text::<BookId>(SAMPLE).unwrap()), SAMPLE);
        assert_eq!(lower_text(lift_text::<ChapterId>(SAMPLE).unwrap()), SAMPLE);
        assert_eq!(lower_text(lift_text::<DeviceId>(SAMPLE).unwrap()), SAMPLE);
        assert_eq!(
            lower_text(lift_text::<ServerOrigin>("HTTPS://Example.com:443").unwrap()),
            "https://example.com"
        );
    }

    #[test]
    fn an_invalid_value_fails_the_lift_with_an_error() {
        assert!(lift_text::<UserId>("42").is_err());
        assert!(lift_text::<BookId>("").is_err());
        assert!(lift_text::<ChapterId>("not-a-uuid").is_err());
        assert!(lift_text::<DeviceId>(&format!("{SAMPLE}0")).is_err());
        assert!(lift_text::<ServerOrigin>("https://example.com/api").is_err());
    }

    #[test]
    fn a_generation_round_trips_as_its_number() {
        let mut buffer = Vec::new();
        <Generation as Lower<UniFfiTag>>::write(Generation::new(7), &mut buffer);
        let lifted = <Generation as Lift<UniFfiTag>>::try_read(&mut buffer.as_slice()).unwrap();
        assert_eq!(lifted, Generation::new(7));
    }

    /// The position `UniFFI` gives each variant, counted from 1 in declaration order.
    const fn expected_discriminant(code: ErrorCode) -> i32 {
        match code {
            ErrorCode::Offline => 1,
            ErrorCode::Transient => 2,
            ErrorCode::Unauthorized => 3,
            ErrorCode::NoAccess => 4,
            ErrorCode::SessionEnded => 5,
            ErrorCode::Validation => 6,
            ErrorCode::TooManyRequests => 7,
            ErrorCode::ServerError => 8,
            ErrorCode::NotFound => 9,
            ErrorCode::ChangingServer => 10,
            ErrorCode::NoServer => 11,
            ErrorCode::Tls => 12,
        }
    }

    fn assert_crosses_as_its_variant(code: ErrorCode) {
        let mut buffer = Vec::new();
        <ErrorCode as Lower<UniFfiTag>>::write(code, &mut buffer);
        assert_eq!(
            buffer,
            expected_discriminant(code).to_be_bytes(),
            "{code:?} writes its variant and nothing else, no message"
        );
    }

    #[test]
    fn each_error_code_crosses_as_its_own_typed_variant() {
        [
            ErrorCode::Offline,
            ErrorCode::Transient,
            ErrorCode::Unauthorized,
            ErrorCode::NoAccess,
            ErrorCode::SessionEnded,
            ErrorCode::Validation,
            ErrorCode::TooManyRequests,
            ErrorCode::ServerError,
            ErrorCode::NotFound,
            ErrorCode::ChangingServer,
            ErrorCode::NoServer,
            ErrorCode::Tls,
        ]
        .into_iter()
        .for_each(assert_crosses_as_its_variant);
    }

    fn repository_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn kotlin_files(directory: &Path) -> Vec<PathBuf> {
        let paths: Vec<PathBuf> = read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        let (directories, files): (Vec<PathBuf>, Vec<PathBuf>) =
            paths.into_iter().partition(|path| path.is_dir());
        directories
            .iter()
            .flat_map(|path| kotlin_files(path))
            .chain(
                files
                    .into_iter()
                    .filter(|path| path.extension().is_some_and(|extension| extension == "kt")),
            )
            .collect()
    }

    /// The class name when `line` is `value class Name(` and `previous` is `@JvmInline`, or the
    /// two are on one line.
    fn value_class_name(previous: &str, line: &str) -> Option<String> {
        let rest = match line.strip_prefix("@JvmInline value class ") {
            Some(rest) => rest,
            None if previous == "@JvmInline" => line.strip_prefix("value class ")?,
            None => return None,
        };
        Some(
            rest.chars()
                .take_while(|letter| letter.is_alphanumeric())
                .collect(),
        )
    }

    fn value_classes_of(file: &Path) -> BTreeSet<String> {
        let text = read_to_string(file).unwrap();
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        lines
            .iter()
            .zip(std::iter::once(&"").chain(lines.iter()))
            .filter_map(|(line, previous)| value_class_name(previous, line))
            .collect()
    }

    /// Names declared as `@JvmInline value class Name(` in the hand-written Kotlin of
    /// `android-native/core`.
    fn kotlin_value_classes() -> BTreeSet<String> {
        kotlin_files(&repository_root().join("android-native/core/src/main"))
            .iter()
            .flat_map(|file| value_classes_of(file))
            .collect()
    }

    fn uniffi_toml_blocks() -> BTreeSet<String> {
        let text = read_to_string(repository_root().join("crates/ffi/uniffi.toml")).unwrap();
        let table: toml::Table = text.parse().unwrap();
        let custom_types = table["crates"]["gatuno_ffi"]["bindings"]["kotlin"]["custom_types"]
            .as_table()
            .unwrap();
        custom_types.keys().cloned().collect()
    }

    #[test]
    fn crossing_newtypes_toml_blocks_and_kotlin_value_classes_agree() {
        let declared: BTreeSet<String> = CROSSING_NEWTYPES
            .iter()
            .map(|name| (*name).to_owned())
            .collect();
        assert_eq!(
            declared.len(),
            CROSSING_NEWTYPES.len(),
            "a newtype is listed twice"
        );
        assert_eq!(declared, uniffi_toml_blocks(), "Rust list vs uniffi.toml");
        assert_eq!(declared, kotlin_value_classes(), "Rust list vs Kotlin");
    }
}
