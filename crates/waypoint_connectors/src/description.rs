//! Bounded plain text from provider descriptions and escaped board fragments.
use html5ever::tokenizer::states::RawKind;
use html5ever::tokenizer::{BufferQueue, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer};
use std::cell::{Cell, RefCell};

pub const SOURCE_CHAR_LIMIT: usize = 200_000;
pub const TEXT_CHAR_LIMIT: usize = 100_000;

#[derive(Default)]
struct DescriptionText {
    text: RefCell<String>,
    in_raw_element: Cell<bool>,
}

impl TokenSink for DescriptionText {
    type Handle = ();

    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<Self::Handle> {
        match token {
            Token::TagToken(tag) => {
                self.text.borrow_mut().push(' ');
                let raw_kind = match tag.name.as_ref() {
                    "script" => RawKind::ScriptData,
                    "style" => RawKind::Rawtext,
                    _ => return TokenSinkResult::Continue,
                };
                self.in_raw_element.set(tag.kind == TagKind::StartTag);
                if tag.kind == TagKind::StartTag {
                    return TokenSinkResult::RawData(raw_kind);
                }
            }
            Token::CharacterTokens(text) if !self.in_raw_element.get() => {
                self.text.borrow_mut().push_str(text.as_ref());
            }
            Token::CommentToken(_) | Token::DoctypeToken(_) => self.text.borrow_mut().push(' '),
            _ => {}
        }
        TokenSinkResult::Continue
    }
}

fn tokenize(source: &str) -> String {
    let tokens = Tokenizer::new(DescriptionText::default(), Default::default());
    let buffer = BufferQueue::default();
    buffer.push_back(source.into());
    let _ = tokens.feed(&buffer);
    tokens.end();
    tokens.sink.text.into_inner()
}

/// Some job-board endpoints escape an entire HTML fragment as text. Recognize
/// a structural wrapper only when none of the opening tags are raw HTML.
fn has_escaped_wrapper(source: &str, allow_plain_intro: bool) -> bool {
    if source.contains('<') || !source.contains("&lt;") {
        return false;
    }
    let lower = source.trim_start().to_ascii_lowercase();
    [
        "div",
        "p",
        "section",
        "article",
        "ul",
        "ol",
        "table",
        "h1",
        "h2",
        "h3",
        "span",
        "pre",
        "blockquote",
        "a",
        "strong",
        "em",
    ]
    .iter()
    .any(|tag| {
        let opening = format!("&lt;{tag}");
        let closing = format!("&lt;/{tag}&gt;");
        lower.contains(&closing)
            && lower.match_indices(&opening).any(|(start, tag)| {
                let rest = &lower[start + tag.len()..];
                (allow_plain_intro || start == 0)
                    && (rest.starts_with("&gt;") || rest.starts_with(char::is_whitespace))
            })
    })
}

/// Keep text tokens as text, even when a decoded symbol resembles markup.
pub fn description_text(input: &str) -> String {
    normalize(input, false)
}

/// Greenhouse joins plain introductions with markup escaped by its editor.
pub(super) fn greenhouse_text(input: &str) -> String {
    normalize(input, true)
}

fn normalize(input: &str, allow_plain_intro: bool) -> String {
    let source = input
        .char_indices()
        .nth(SOURCE_CHAR_LIMIT)
        .map_or(input, |(end, _)| &input[..end]);
    let text = if has_escaped_wrapper(source, allow_plain_intro) {
        tokenize(&tokenize(source))
    } else {
        tokenize(source)
    };
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(TEXT_CHAR_LIMIT)
        .collect()
}
