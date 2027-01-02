//! The position of a text chapter (#942): the website's count of words, and the page a screen
//! stands for.

use gatuno_reader::adapters::ParsedText;
use gatuno_reader::domain::{
    Fit, Place, Seen, TextFormat, TextParsing, TextPosition, TextReach, count_words,
};

const HTML: &str = include_str!("count/chapter.html");
const MARKDOWN: &str = include_str!("count/chapter.md");
const PLAIN: &str = include_str!("count/chapter.txt");

fn position_of(format: TextFormat, content: &str) -> TextPosition {
    let document = ParsedText::new().parse(format, content.as_bytes());
    TextPosition::of(content, document.ok().as_ref())
}

/// A text of `blocks` paragraphs of `words` words each.
fn paragraphs(blocks: usize, words: usize) -> TextPosition {
    let paragraph = vec!["w"; words].join(" ");
    let content = vec![paragraph; blocks].join("\n\n");
    position_of(TextFormat::Plain, &content)
}

const fn place(block: u32, thousandths: u16) -> Place {
    Place { block, thousandths }
}

/// The website's own function (`countWords` of `reading-time.ts`, v1.12.0, run with node 22 over
/// these files) gave these counts.
#[test]
fn the_words_of_each_format_are_those_the_website_counts() {
    let counts = [HTML, MARKDOWN, PLAIN].map(count_words);
    assert_eq!(counts, [355, 650, 320]);
    let pages = [
        (TextFormat::Html, HTML),
        (TextFormat::Markdown, MARKDOWN),
        (TextFormat::Plain, PLAIN),
    ]
    .map(|(format, content)| position_of(format, content).pages());
    assert_eq!(pages, [2, 3, 2]);
}

#[test]
fn a_tag_is_a_space_and_a_mark_is_nothing() {
    assert_eq!(count_words("a<br>b"), 2);
    assert_eq!(count_words("a <\nb> c"), 2, "a tag may hold a line break");
    assert_eq!(count_words("1 < 2"), 3, "a `<` with no `>` is no tag");
    assert_eq!(count_words("a < b <i>c"), 2, "from the first `<`");
    assert_eq!(count_words("a_b ## `` ~ * c"), 2);
    assert_eq!(count_words("a&nbsp;b"), 1, "an entity is not decoded");
}

#[test]
fn the_white_space_is_that_of_javascript() {
    assert_eq!(count_words("a\u{feff}b\u{a0}c\u{3000}d\u{2028}e"), 5);
    assert_eq!(count_words("a\u{85}b\u{200b}c\u{180e}d\u{1c}e"), 1);
}

#[test]
fn a_page_is_300_words_and_a_chapter_has_one_at_least() {
    let pages = |words: usize| position_of(TextFormat::Plain, &"w ".repeat(words)).pages();
    assert_eq!([0, 1, 300, 301, 600, 601].map(pages), [1, 1, 1, 2, 2, 3]);
}

/// `(position, pages)` for chapters of 1, 2 and 40 pages, as one block and as many.
fn chapters() -> Vec<(TextPosition, u32)> {
    vec![
        (paragraphs(1, 200), 1),
        (paragraphs(4, 120), 2),
        (paragraphs(1, 301), 2),
        (paragraphs(120, 100), 40),
        (paragraphs(1, 12_000), 40),
        (paragraphs(3, 3_901), 40),
    ]
}

#[test]
fn the_place_of_a_kept_page_gives_the_page_back() {
    for (position, pages) in chapters() {
        assert_eq!(position.pages(), pages);
        every_page_comes_back(&position, pages);
    }
}

fn every_page_comes_back(position: &TextPosition, pages: u32) {
    for page in 0..pages {
        let kept = position.place_of(page);
        let seen = position.seen(kept, kept).map(|each| each.page);
        assert_eq!(seen, Some(page), "page {page} of {pages} at {kept:?}");
    }
}

#[test]
fn page_zero_is_the_top_and_a_page_past_the_end_is_the_last() {
    let position = paragraphs(120, 100);
    assert_eq!(position.place_of(0), Place::TOP);
    assert_eq!(position.place_of(40), position.place_of(39));
    assert_eq!(position.place_of(u32::MAX), position.place_of(39));
    // (20 + 0.1) / 40 of 12,000 words is word 6,030.
    assert_eq!(position.place_of(20), place(60, 300));
}

#[test]
fn the_read_part_is_the_words_above_over_the_words_off_the_screen() {
    // 1,500 words, 5 pages; a screen of one block of 150 leaves 1,350 off it.
    let position = paragraphs(10, 150);
    let screen = |block: u32, thousandths| {
        let bottom = place(block.saturating_add(1), thousandths);
        position.seen(place(block, thousandths), bottom)
    };
    let seen = |page, reach| {
        Some(Seen {
            page,
            reach,
            fit: Fit::Part,
        })
    };
    assert_eq!(screen(0, 0), seen(0, TextReach::Partly));
    // 269 words of 1,350 is 19.9%, and 270 is 20%, the second page.
    assert_eq!(screen(1, 793), seen(0, TextReach::Partly));
    assert_eq!(screen(1, 800), seen(1, TextReach::Partly));
    // 79% and 80%.
    assert_eq!(screen(7, 110), seen(3, TextReach::Partly));
    assert_eq!(screen(7, 200), seen(4, TextReach::Most));
    let end = position.seen(place(9, 0), place(9, 1000));
    assert_eq!(end, seen(4, TextReach::End));
}

#[test]
fn a_text_that_is_all_on_the_screen_is_read_to_its_end() {
    let position = paragraphs(4, 120);
    let all = position.seen(Place::TOP, place(3, 1000));
    let expected = Seen {
        page: 1,
        reach: TextReach::End,
        fit: Fit::Whole,
    };
    assert_eq!(all, Some(expected));
}

#[test]
fn a_place_past_the_end_and_a_bottom_above_the_top_are_ignored() {
    let position = paragraphs(4, 120);
    let seen = |first, last| position.seen(first, last);
    assert_eq!(seen(Place::TOP, place(4, 0)), None);
    assert_eq!(seen(Place::TOP, place(3, 1001)), None);
    assert_eq!(seen(place(u32::MAX, 0), place(u32::MAX, 0)), None);
    assert_eq!(seen(place(2, 0), place(1, 0)), None);
}

#[test]
fn an_empty_text_has_one_page_and_no_place() {
    for content in ["", "   \n\n ", "<div></div>"] {
        let position = position_of(TextFormat::Html, content);
        assert_eq!(position.pages(), 1);
        assert_eq!(position.place_of(0), Place::TOP);
        assert_eq!(position.seen(Place::TOP, Place::TOP), None);
    }
}

#[test]
fn a_text_of_images_only_is_read_when_its_end_is_on_the_screen() {
    let content = "<img src=a.png><img src=b.png><img src=c.png>";
    let position = position_of(TextFormat::Html, content);
    assert_eq!(position.pages(), 1);
    let top = position.seen(Place::TOP, place(0, 500));
    assert_eq!(top.map(|each| each.reach), Some(TextReach::Partly));
    let middle = position.seen(place(1, 0), place(1, 1000));
    assert_eq!(middle.map(|each| each.reach), Some(TextReach::Partly));
    let end = position.seen(place(1, 500), place(2, 1000));
    assert_eq!(
        end.map(|each| (each.reach, each.fit)),
        Some((TextReach::End, Fit::Part))
    );
}

#[test]
fn a_text_that_is_not_drawn_keeps_its_pages() {
    let content = "w ".repeat(900);
    let position = TextPosition::of(&content, None);
    assert_eq!(position.pages(), 3);
    assert_eq!(position.place_of(2), Place::TOP);
    assert_eq!(position.seen(Place::TOP, Place::TOP), None);
}

#[test]
fn the_words_of_what_is_not_drawn_move_no_page_count_and_no_place() {
    // 600 words of a script count for the pages, as on the website, and are not drawn.
    let script = "w ".repeat(600);
    let text = "w ".repeat(100);
    let content = format!("<script>{script}</script><p>{text}</p><p>{text}</p>");
    let position = position_of(TextFormat::Html, &content);
    assert_eq!(position.pages(), 3);
    every_page_comes_back(&position, 3);
}

#[test]
fn the_words_of_lists_quotes_code_and_links_have_their_places() {
    let words = |count: usize| vec!["w"; count].join(" ");
    let (half, whole) = (words(150), words(300));
    // Five blocks of 300 words, 5 pages: block n starts page n.
    let content = format!(
        "<ul><li>{half}</li><li>{half}</li></ul>\
         <blockquote><p>{whole}</p></blockquote>\
         <pre><code>{whole}</code></pre>\
         <p><a href=\"https://example.test\">{half}</a> <em><strong>{half}</strong></em></p>\
         <p>{whole}</p>"
    );
    let position = position_of(TextFormat::Html, &content);
    assert_eq!(position.pages(), 5);
    let pages = [0, 1, 2, 3, 4].map(|block| {
        let start = place(block, 0);
        position.seen(start, start).map(|each| each.page)
    });
    assert_eq!(pages, [0, 1, 2, 3, 4].map(Some));
}
