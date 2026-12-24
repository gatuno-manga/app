//! Plain text: blank lines separate paragraphs, a single newline is a line break.

use crate::domain::{Builder, Document, Event, Kind, Opening};

/// Whether a paragraph is being written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Paragraph {
    Open,
    Closed,
}

pub(super) fn parse(text: &str) -> Document {
    let mut builder = Builder::new();
    let mut state = Paragraph::Closed;
    for line in text.lines() {
        state = feed(&mut builder, state, line);
    }
    builder.finish()
}

fn feed(builder: &mut Builder, state: Paragraph, line: &str) -> Paragraph {
    if line.trim().is_empty() {
        return end_paragraph(builder, state);
    }
    builder.push(match state {
        Paragraph::Open => Event::LineBreak,
        Paragraph::Closed => Event::Begin(Opening::Paragraph),
    });
    builder.push(Event::Text(line));
    Paragraph::Open
}

fn end_paragraph(builder: &mut Builder, state: Paragraph) -> Paragraph {
    if state == Paragraph::Open {
        builder.push(Event::End(Kind::Paragraph));
    }
    Paragraph::Closed
}
