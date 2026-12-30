//! Convert Markdown to a readable plain-text presentation for Slint's Text widget.
//! The original message remains untouched for persistence and clipboard copying.
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

pub fn display(source: &str) -> String {
    let mut out = String::new();
    let mut lists: Vec<Option<u64>> = Vec::new();
    for event in Parser::new_ext(source, Options::all()) {
        match event {
            Event::Start(Tag::CodeBlock(kind)) => {
                newline(&mut out);
                let language = match kind {
                    CodeBlockKind::Fenced(info) => {
                        info.split_whitespace().next().unwrap_or("").to_owned()
                    }
                    CodeBlockKind::Indented => String::new(),
                };
                out.push_str("── code");
                if !language.is_empty() {
                    out.push_str(" · ");
                    out.push_str(&language);
                }
                out.push_str(" ──\n");
            }
            Event::End(TagEnd::CodeBlock) => {
                newline(&mut out);
                out.push_str("──────────\n");
            }
            Event::Start(Tag::List(start)) => lists.push(start),
            Event::End(TagEnd::List(_)) => {
                lists.pop();
            }
            Event::Start(Tag::Item) => {
                newline(&mut out);
                for _ in 1..lists.len() {
                    out.push_str("  ");
                }
                match lists.last_mut() {
                    Some(Some(n)) => {
                        out.push_str(&format!("{n}. "));
                        *n = n.saturating_add(1);
                    }
                    _ => out.push_str("• "),
                }
            }
            Event::End(TagEnd::Paragraph) | Event::End(TagEnd::Heading(_)) => newline(&mut out),
            Event::End(TagEnd::Item) => newline(&mut out),
            Event::Text(text) | Event::Html(text) | Event::InlineHtml(text) => out.push_str(&text),
            Event::Code(text) => {
                out.push('‘');
                out.push_str(&text);
                out.push('’');
            }
            Event::SoftBreak => out.push(' '),
            Event::HardBreak => out.push('\n'),
            Event::Rule => {
                newline(&mut out);
                out.push_str("──────────\n");
            }
            Event::TaskListMarker(done) => out.push_str(if done { "☑ " } else { "☐ " }),
            _ => {}
        }
    }
    out.trim_end().to_owned()
}
fn newline(out: &mut String) {
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fenced_code_is_visible_and_language_is_labelled() {
        let text = display("Example\n\n```rust\nfn main() {}\n```");
        assert!(text.contains("code · rust"));
        assert!(text.contains("fn main() {}"));
    }
    #[test]
    fn markdown_lists_and_inline_code_are_readable() {
        let text = display("- first\n- `second`");
        assert!(text.contains("• first"));
        assert!(text.contains("‘second’"));
    }
    #[test]
    fn nested_lists_are_indented_and_ordered_lists_keep_start() {
        let text = display("3. outer\n   - inner\n4. next");
        assert!(text.contains("3. outer"));
        assert!(text.contains("  • inner"));
        assert!(text.contains("4. next"));
    }
    #[test]
    fn plain_text_and_empty_input_are_safe() {
        assert_eq!(display("hello"), "hello");
        assert_eq!(display(""), "");
    }
}
