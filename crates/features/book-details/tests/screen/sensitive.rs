//! The sensitive content of the book (#937): apart from its tags, the same online and from the
//! cache, and not known is not none.

use gatuno_book_details::domain::{BookInfo, Source};
use serde_json::{Value, json};

use super::common::{Rig, akira, loaded, rig, run, same};

/// The book of the screen of `rig`, and where it came from.
async fn opened(rig: &Rig) -> (BookInfo, Source) {
    let screen = rig.details.open(akira());
    let details = loaded(&screen).await;
    screen.close();
    (details.book.clone(), details.book_source)
}

/// The book while the server answers `classes`, and as this device keeps it after that.
fn online_then_saved(classes: Value) -> [BookInfo; 2] {
    run(kept_run(classes))
}

async fn kept_run(classes: Value) -> [BookInfo; 2] {
    let rig = rig().await;
    rig.classifies(classes).await;
    let (online, source) = opened(&rig).await;
    same(source, Source::Server);
    let (saved, source) = opened(&rig.offline()).await;
    same(source, Source::Cache);
    [online, saved]
}

/// A `SensitiveContent` of the api.
fn class(name: &str) -> Value {
    json!({"id": format!("s-{name}"), "name": name, "altNames": null, "aliases": null, "weight": 4})
}

#[test]
fn the_names_are_in_one_order_online_and_from_saved_data_and_no_tag_is_among_them() {
    let classes = json!([class("Violence"), class("ecchi"), class("Gore")]);
    for book in online_then_saved(classes) {
        let names = ["ecchi", "Gore", "Violence"].map(str::to_owned).to_vec();
        same(book.sensitive_content, Some(names));
        same(book.tags.len(), 1);
    }
}

#[test]
fn a_name_is_given_once_and_a_class_without_one_gives_none() {
    let nameless = json!({"id": "s-0", "name": null, "weight": 1});
    let classes = json!([class("Gore"), nameless, class("Ecchi"), class("Gore")]);
    for book in online_then_saved(classes) {
        let names = ["Ecchi", "Gore"].map(str::to_owned).to_vec();
        same(book.sensitive_content, Some(names));
    }
}

#[test]
fn a_book_with_none_is_not_a_book_of_which_it_is_not_known() {
    for book in online_then_saved(json!([])) {
        same(book.sensitive_content, Some(Vec::new()));
    }
    for book in online_then_saved(Value::Null) {
        same(book.sensitive_content, None);
    }
}
