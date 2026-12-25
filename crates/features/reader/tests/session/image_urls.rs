//! The URL of an image reference of a text chapter (#785), as a pure function of the server, the
//! chapter and the reference.

use gatuno_core::ServerAddress;
use gatuno_reader::adapters::{MAX_IMAGE_URL_BYTES, image_url};
use gatuno_reader::domain::ImageSource;

use super::common::chapter;

const BASE: &str = "https://host.example/api/chapters/c0000000-0000-4000-8000-000000000001/";

fn url_on(server: &str, reference: &str) -> Option<String> {
    let source = ImageSource::new(reference).expect(reference);
    let server = ServerAddress::new(server).expect("address");
    image_url(&server, &chapter(1), &source)
}

fn url(reference: &str) -> Option<String> {
    url_on("https://host.example/api", reference)
}

#[test]
fn a_relative_reference_is_under_its_chapter_and_the_base_path_of_the_server() {
    for (reference, rest) in [
        ("x.png", "x.png"),
        ("./img/x.png", "img/x.png"),
        ("img//x.png", "img//x.png"),
        ("img\\x.png", "img/x.png"),
        ("x.png?w=1&u=http%3A%2F%2Fh", "x.png?w=1&u=http%3A%2F%2Fh"),
        ("x.png#part", "x.png"),
        ("a;b/x.png", "a;b/x.png"),
        ("a/b:c@evil.example", "a/b:c@evil.example"),
        ("@evil.example/x.png", "@evil.example/x.png"),
    ] {
        assert_eq!(url(reference), Some(format!("{BASE}{rest}")), "{reference}");
    }
    let bare = url_on("http://host.example:8080", "x.png").expect("resolves");
    assert_eq!(
        bare,
        "http://host.example:8080/chapters/c0000000-0000-4000-8000-000000000001/x.png"
    );
}

#[test]
fn an_escape_is_sent_as_it_was_written_and_never_decoded() {
    for reference in [
        "a%20b.png",
        "%C3%A9.png",
        "a%3Fb.png",
        "a%23b.png",
        "a%41.png",
    ] {
        assert_eq!(url(reference), Some(format!("{BASE}{reference}")));
    }
}

#[test]
fn a_reference_that_names_nothing_under_the_chapter_has_no_url() {
    for reference in [".", "./", "?x=1", "#x"] {
        assert_eq!(url(reference), None, "{reference}");
    }
}

#[test]
fn a_full_url_is_kept_with_its_port_and_without_its_fragment() {
    for (reference, expected) in [
        ("https://cdn.example/x.png#a", "https://cdn.example/x.png"),
        ("http://cdn.example:81/x.png", "http://cdn.example:81/x.png"),
        ("HTTPS://CDN.example/x.png", "https://cdn.example/x.png"),
        // The parser that decides the host is the one that sends: the host is the first name.
        (
            "https://cdn.example\\@host.example/x.png",
            "https://cdn.example/@host.example/x.png",
        ),
    ] {
        assert_eq!(url(reference).as_deref(), Some(expected), "{reference}");
    }
}

#[test]
fn a_url_with_a_user_name_or_a_password_is_refused() {
    for reference in [
        "https://user@host.example/x.png",
        "https://user:secret@host.example/x.png",
        "https://:secret@cdn.example/x.png",
        "https://host.example@evil.example/x.png",
    ] {
        assert_eq!(url(reference), None, "{reference}");
    }
}

#[test]
fn a_text_that_is_not_a_url_is_refused() {
    for reference in [
        "https://",
        "http://[::1",
        "https://a b/x.png",
        "http://h:99999/x",
    ] {
        assert_eq!(url(reference), None, "{reference}");
    }
}

#[test]
fn a_url_over_the_limit_is_refused_as_written_and_as_sent() {
    let fits = "a".repeat(MAX_IMAGE_URL_BYTES - BASE.len());
    assert!(url(&fits).is_some());
    assert_eq!(url(&format!("{fits}a")), None);
    // Every letter is two bytes as written and six as sent.
    assert_eq!(url(&"\u{e9}".repeat(MAX_IMAGE_URL_BYTES / 4)), None);
    let long = format!("https://cdn.example/{}", "a".repeat(2_000_000));
    assert_eq!(url(&long), None);
}

#[test]
fn a_reference_with_another_scheme_or_a_way_out_never_becomes_a_source() {
    for reference in [
        "data:image/png;base64,AAAA",
        "file:///etc/passwd",
        "content://media/1",
        "javascript:x",
        "//evil.example/x.png",
        "\\\\evil.example\\x.png",
        "/\\evil.example/x.png",
        "/users/me",
        "https:evil.example/x.png",
        "../x.png",
        "a/../../x.png",
        "a\\..\\x.png",
        "%2e%2e/x.png",
        "..;/x.png",
        "..%3b/x.png",
        "..%2fx.png",
        "%252e%252e/x.png",
    ] {
        assert!(ImageSource::new(reference).is_err(), "{reference}");
    }
}
