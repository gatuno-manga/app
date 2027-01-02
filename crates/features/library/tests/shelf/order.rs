//! The order of the rows: what each sort gives, and that nothing moves while sizes grow.

use gatuno_downloads::State;
use gatuno_library::domain::{Arrangement, Item, Sort};

use super::fakes::item;

fn sized(number: u32, title: &str, size: u64) -> Item {
    item((number, title), &[(State::Done, 1)], size)
}

fn titles(items: &[Item]) -> Vec<&str> {
    let titles = items.iter().map(|each| each.title().unwrap_or("?"));
    titles.collect()
}

fn sorted(sort: Sort, items: Vec<Item>) -> Vec<Item> {
    Arrangement::by(sort).arrange(items)
}

/// The newest first, as they are read.
fn three() -> Vec<Item> {
    vec![
        sized(1, "beta", 5),
        sized(2, "Alfa", 9),
        sized(3, "Gama", 7),
    ]
}

#[test]
fn each_sort_gives_its_order() {
    let largest = sorted(Sort::Largest, three());
    assert_eq!(titles(&largest), ["Alfa", "Gama", "beta"]);
    let title = sorted(Sort::Title, three());
    assert_eq!(titles(&title), ["Alfa", "beta", "Gama"]);
    let newest = sorted(Sort::Newest, three());
    assert_eq!(titles(&newest), ["beta", "Alfa", "Gama"]);
}

#[test]
fn a_book_with_no_title_is_last_by_title() {
    let unknown = Item {
        face: None,
        ..sized(4, "", 99)
    };
    let items = [vec![unknown], three()].concat();
    assert_eq!(
        titles(&sorted(Sort::Title, items)),
        ["Alfa", "beta", "Gama", "?"]
    );
}

#[test]
fn a_size_that_grows_moves_no_row_until_the_user_comes_back() {
    let mut order = Arrangement::by(Sort::Largest);
    order.arrange(three());
    let grown = vec![
        sized(1, "beta", 50),
        sized(2, "Alfa", 9),
        sized(3, "Gama", 7),
    ];
    let kept = order.arrange(grown.clone());
    assert_eq!(titles(&kept), ["Alfa", "Gama", "beta"]);
    let back = Arrangement::by(order.sort()).arrange(grown);
    assert_eq!(titles(&back), ["beta", "Alfa", "Gama"]);
}

#[test]
fn a_book_that_appears_goes_to_its_place_and_one_that_left_moves_no_other() {
    let mut order = Arrangement::by(Sort::Largest);
    order.arrange(three());
    let next = vec![
        sized(4, "Delta", 8),
        sized(2, "Alfa", 9),
        sized(1, "beta", 5),
    ];
    assert_eq!(titles(&order.arrange(next)), ["Alfa", "Delta", "beta"]);
}
