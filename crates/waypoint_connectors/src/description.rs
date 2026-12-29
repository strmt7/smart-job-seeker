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
    separate_items: bool,
}

impl TokenSink for DescriptionText {
    type Handle = ();

    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<Self::Handle> {
        match token {
            Token::TagToken(tag) => {
                // Inline formatting can begin inside a word or a number. Only
                // structural boundaries need a separator in the stored text.
                match tag.name.as_ref() {
                    "a" | "abbr" | "b" | "bdi" | "bdo" | "big" | "cite" | "code" | "data"
                    | "del" | "dfn" | "em" | "font" | "i" | "ins" | "kbd" | "label" | "mark"
                    | "q" | "s" | "samp" | "small" | "span" | "strike" | "strong" | "sub"
                    | "sup" | "time" | "tt" | "u" | "var" | "wbr" => {
                        return TokenSinkResult::Continue
                    }
                    "li" if self.separate_items => self.text.borrow_mut().push('\n'),
                    _ => self.text.borrow_mut().push(' '),
                }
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
                // Reserve line breaks for actual list boundaries, independent
                // of source indentation and of tag-like text inside attributes.
                if self.separate_items && text.contains('\n') {
                    self.text.borrow_mut().push_str(&text.replace('\n', " "));
                } else {
                    self.text.borrow_mut().push_str(text.as_ref());
                }
            }
            Token::DoctypeToken(_) => self.text.borrow_mut().push(' '),
            _ => {}
        }
        TokenSinkResult::Continue
    }
}

fn tokenize(source: &str, separate_items: bool) -> String {
    let sink = DescriptionText {
        separate_items,
        ..Default::default()
    };
    let tokens = Tokenizer::new(sink, Default::default());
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
    normalize(input, Mode::Text)
}

/// Greenhouse joins plain introductions with markup escaped by its editor.
pub(super) fn greenhouse_text(input: &str) -> String {
    normalize(input, Mode::Greenhouse)
}

/// Keep independent requirements on separate lines using the HTML token stream.
pub(super) fn list_text(input: &str) -> String {
    normalize(input, Mode::List)
}

enum Mode {
    Text,
    Greenhouse,
    List,
}

fn normalize(input: &str, mode: Mode) -> String {
    let source = input
        .char_indices()
        .nth(SOURCE_CHAR_LIMIT)
        .map_or(input, |(end, _)| &input[..end]);
    let items = matches!(mode, Mode::List);
    let text = if has_escaped_wrapper(source, matches!(mode, Mode::Greenhouse)) {
        tokenize(&tokenize(source, false), items)
    } else {
        tokenize(source, items)
    };
    let mut result = String::new();
    let mut separator = None;
    for c in text.chars() {
        if c.is_whitespace() {
            if items && c == '\n' {
                separator = Some('\n');
            } else if separator.is_none() {
                separator = Some(' ');
            }
        } else {
            if let Some(space) = separator.take().filter(|_| !result.is_empty()) {
                result.push(space);
            }
            result.push(c);
        }
    }
    result.chars().take(TEXT_CHAR_LIMIT).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_formatting_preserves_pay_skills_and_punctuation() {
        let html = "<p>Σχεδιασμός: €4<span>8,000</span>–<b>52</b>,000.</p><div>Type<!-- note -->Script, C<strong>++</strong> &amp; R<em>&amp;</em>D</div>";
        let expected = "Σχεδιασμός: €48,000–52,000. TypeScript, C++ & R&D";
        assert_eq!(description_text(html), expected);
        let escaped = html
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        assert_eq!(greenhouse_text(&escaped), expected);
    }

    #[test]
    fn list_items_are_html_tokens_not_source_substrings() {
        let html = r#"<li title="</li>">A<span>WS</span> and
                <b>Rust</b></li><script>const text = "</li>hidden";</script>
                <li>Visa: <i>not</i> available<br>On site<li>学<span>歴</span>不問"#;
        assert_eq!(
            list_text(html),
            "AWS and Rust\nVisa: not available On site\n学歴不問"
        );
        assert_eq!(list_text("<ul><li>one<li>two</li ></ul>"), "one\ntwo");
        assert_eq!(
            list_text("&lt;ul&gt;&lt;li&gt;one&lt;/li&gt;&lt;li&gt;two&lt;/li&gt;&lt;/ul&gt;"),
            "one\ntwo"
        );
        assert_eq!(description_text("<p>one</p><p>two</p>"), "one two");
    }
}
