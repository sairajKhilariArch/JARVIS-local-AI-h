//! Convert Markdown to readable blocks for the Slint chat view.
//! The original message remains untouched for persistence and clipboard copying.
use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub kind: String,
    pub text: String,
    pub language: String,
    pub level: i32,
}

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

fn heading_level(level: HeadingLevel) -> i32 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

fn flush_text(
    out: &mut Vec<Block>,
    buf: &mut String,
    kind: &str,
    level: i32,
    prefix: Option<&str>,
) {
    let trimmed = buf.trim();
    if trimmed.is_empty() {
        buf.clear();
        return;
    }
    let mut text = trimmed.to_string();
    if let Some(prefix) = prefix {
        if !prefix.is_empty() {
            text = format!("{prefix}{text}");
        }
    }
    out.push(Block {
        kind: kind.to_string(),
        text,
        language: String::new(),
        level,
    });
    buf.clear();
}

fn flush_current(
    out: &mut Vec<Block>,
    buf: &mut String,
    kind: &str,
    level: i32,
    item_prefixes: &[String],
) {
    let prefix = if kind == "list" {
        item_prefixes.last().map(String::as_str)
    } else {
        None
    };
    flush_text(out, buf, kind, level, prefix);
}

pub fn blocks(source: &str) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut buf = String::new();
    let mut buf_kind = String::from("paragraph");
    let mut buf_level = 0i32;
    let mut in_code = false;
    let mut code = String::new();
    let mut code_lang = String::new();
    let mut lists: Vec<Option<u64>> = Vec::new();
    let mut item_prefixes: Vec<String> = Vec::new();
    let mut blockquote_depth = 0i32;
    let mut links: Vec<(usize, String)> = Vec::new();
    let mut in_table = false;
    let mut in_cell = false;
    let mut table = String::new();
    let mut cell = String::new();
    let mut table_row_cells = 0usize;

    for event in Parser::new_ext(source, Options::all()) {
        match event {
            Event::Start(Tag::CodeBlock(kind)) => {
                flush_current(&mut out, &mut buf, &buf_kind, buf_level, &item_prefixes);
                in_code = true;
                code.clear();
                code_lang = match kind {
                    CodeBlockKind::Fenced(info) => {
                        info.split_whitespace().next().unwrap_or("").to_string()
                    }
                    CodeBlockKind::Indented => String::new(),
                };
            }
            Event::End(TagEnd::CodeBlock) => {
                let text = code.trim_end_matches(['\n', '\r']).to_string();
                if !text.is_empty() {
                    out.push(Block {
                        kind: "code".into(),
                        text,
                        language: std::mem::take(&mut code_lang),
                        level: 0,
                    });
                }
                code.clear();
                code_lang.clear();
                in_code = false;
            }
            Event::Start(Tag::Paragraph) => {
                flush_current(&mut out, &mut buf, &buf_kind, buf_level, &item_prefixes);
                if blockquote_depth > 0 {
                    buf_kind = "quote".into();
                    buf_level = blockquote_depth;
                } else if !item_prefixes.is_empty() {
                    buf_kind = "list".into();
                    buf_level = item_prefixes.len().saturating_sub(1) as i32;
                } else {
                    buf_kind = "paragraph".into();
                    buf_level = 0;
                }
            }
            Event::End(TagEnd::Paragraph) => {
                flush_current(&mut out, &mut buf, &buf_kind, buf_level, &item_prefixes);
            }
            Event::Start(Tag::Heading { level, .. }) => {
                flush_current(&mut out, &mut buf, &buf_kind, buf_level, &item_prefixes);
                buf_kind = "heading".into();
                buf_level = heading_level(level);
            }
            Event::End(TagEnd::Heading(_)) => {
                flush_current(&mut out, &mut buf, &buf_kind, buf_level, &item_prefixes);
            }
            Event::Start(Tag::List(start)) => {
                flush_current(&mut out, &mut buf, &buf_kind, buf_level, &item_prefixes);
                lists.push(start);
            }
            Event::End(TagEnd::List(_)) => {
                flush_current(&mut out, &mut buf, &buf_kind, buf_level, &item_prefixes);
                lists.pop();
            }
            Event::Start(Tag::Item) => {
                flush_current(&mut out, &mut buf, &buf_kind, buf_level, &item_prefixes);
                let depth = lists.len().saturating_sub(1);
                let bullet = match lists.last_mut() {
                    Some(Some(n)) => {
                        let label = format!("{n}. ");
                        *n = n.saturating_add(1);
                        label
                    }
                    _ => "• ".to_string(),
                };
                item_prefixes.push(format!("{}{}", "  ".repeat(depth), bullet));
                buf_kind = "list".into();
                buf_level = depth as i32;
            }
            Event::End(TagEnd::Item) => {
                flush_current(&mut out, &mut buf, &buf_kind, buf_level, &item_prefixes);
                item_prefixes.pop();
                if let Some(prefix) = item_prefixes.last() {
                    buf_level = item_prefixes.len().saturating_sub(1) as i32;
                    buf_kind = "list".into();
                    let _ = prefix;
                }
            }
            Event::Start(Tag::BlockQuote(_)) => {
                flush_current(&mut out, &mut buf, &buf_kind, buf_level, &item_prefixes);
                blockquote_depth += 1;
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                flush_current(&mut out, &mut buf, &buf_kind, buf_level, &item_prefixes);
                blockquote_depth = (blockquote_depth - 1).max(0);
            }
            Event::Start(Tag::Link { dest_url, .. }) | Event::Start(Tag::Image { dest_url, .. }) => {
                let start = if in_cell { cell.len() } else { buf.len() };
                links.push((start, dest_url.to_string()));
            }
            Event::End(TagEnd::Link) | Event::End(TagEnd::Image) => {
                if let Some((start, destination)) = links.pop() {
                    if !destination.is_empty() {
                        let target = if in_cell { &mut cell } else { &mut buf };
                        let label = target.get(start..).unwrap_or("").trim().to_string();
                        if label != destination {
                            target.push_str(&format!(" ({destination})"));
                        }
                    }
                }
            }
            Event::Start(Tag::Table(_)) => {
                flush_current(&mut out, &mut buf, &buf_kind, buf_level, &item_prefixes);
                in_table = true;
                in_cell = false;
                table.clear();
                cell.clear();
            }
            Event::Start(Tag::TableHead) | Event::Start(Tag::TableRow) => {
                table_row_cells = 0;
            }
            Event::Start(Tag::TableCell) => {
                in_cell = true;
                cell.clear();
            }
            Event::End(TagEnd::TableCell) => {
                in_cell = false;
                table.push_str("| ");
                table.push_str(cell.trim());
                table.push(' ');
                table_row_cells += 1;
                cell.clear();
            }
            Event::End(TagEnd::TableHead) => {
                table.push_str("|\n");
                if table_row_cells > 0 {
                    table.push('|');
                    for _ in 0..table_row_cells {
                        table.push_str(" --- |");
                    }
                    table.push('\n');
                }
                table_row_cells = 0;
            }
            Event::End(TagEnd::TableRow) => {
                table.push_str("|\n");
                table_row_cells = 0;
            }
            Event::End(TagEnd::Table) => {
                in_table = false;
                in_cell = false;
                let text = table.trim_end().to_string();
                if !text.is_empty() {
                    out.push(Block {
                        kind: "table".into(),
                        text,
                        language: String::new(),
                        level: 0,
                    });
                }
                table.clear();
                cell.clear();
            }
            Event::Text(text) | Event::Html(text) | Event::InlineHtml(text) => {
                if in_code {
                    code.push_str(&text);
                } else if in_table && in_cell {
                    cell.push_str(&text);
                } else {
                    buf.push_str(&text);
                }
            }
            Event::Code(text) => {
                if in_code {
                    code.push_str(&text);
                } else if in_table && in_cell {
                    cell.push('`');
                    cell.push_str(&text);
                    cell.push('`');
                } else {
                    buf.push('`');
                    buf.push_str(&text);
                    buf.push('`');
                }
            }
            Event::SoftBreak => {
                if in_code {
                    code.push('\n');
                } else if in_table && in_cell {
                    cell.push(' ');
                } else {
                    buf.push(' ');
                }
            }
            Event::HardBreak => {
                if in_code {
                    code.push('\n');
                } else if in_table && in_cell {
                    cell.push(' ');
                } else {
                    buf.push('\n');
                }
            }
            Event::Rule => {
                flush_current(&mut out, &mut buf, &buf_kind, buf_level, &item_prefixes);
                out.push(Block {
                    kind: "rule".into(),
                    text: String::new(),
                    language: String::new(),
                    level: 0,
                });
            }
            Event::TaskListMarker(done) => {
                let marker = if done { "☑ " } else { "☐ " };
                if in_table && in_cell {
                    cell.push_str(marker);
                } else {
                    buf.push_str(marker);
                }
            }
            Event::InlineMath(text) => {
                buf.push('$');
                buf.push_str(&text);
                buf.push('$');
            }
            Event::DisplayMath(text) => {
                flush_current(&mut out, &mut buf, &buf_kind, buf_level, &item_prefixes);
                out.push(Block {
                    kind: "code".into(),
                    text: text.to_string(),
                    language: "math".into(),
                    level: 0,
                });
            }
            Event::FootnoteReference(name) => buf.push_str(&format!("[^{name}]")),
            _ => {}
        }
    }
    if in_code {
        let text = code.trim_end_matches(['\n', '\r']).to_string();
        if !text.is_empty() {
            out.push(Block {
                kind: "code".into(),
                text,
                language: code_lang,
                level: 0,
            });
        }
    } else {
        flush_current(&mut out, &mut buf, &buf_kind, buf_level, &item_prefixes);
    }
    out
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
    #[test]
    fn blocks_split_headings_code_paragraphs_and_lists() {
        let source = "# Title\n\nHello **world**\n\n- one\n- two\n\n```python\nprint('hi')\n\nprint('bye')\n```\n";
        let blocks = blocks(source);
        assert!(blocks.iter().any(|b| b.kind == "heading" && b.level == 1 && b.text == "Title"));
        assert!(blocks.iter().any(|b| b.kind == "paragraph" && b.text == "Hello world"));
        assert!(blocks.iter().any(|b| b.kind == "list" && b.text == "• one"));
        assert!(blocks.iter().any(|b| b.kind == "list" && b.text == "• two"));
        let code = blocks.iter().find(|b| b.kind == "code").unwrap();
        assert_eq!(code.language, "python");
        assert_eq!(code.text, "print('hi')\n\nprint('bye')");
    }
    #[test]
    fn blocks_render_quotes_tables_links_inline_code_and_rules() {
        let blocks = blocks(
            "> quoted text\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\nSee [docs](https://example.com) and `code`.\n\n---\n",
        );
        assert!(blocks.iter().any(|b| b.kind == "quote" && b.text == "quoted text"));
        let table = blocks.iter().find(|b| b.kind == "table").unwrap();
        assert_eq!(table.text, "| A | B |\n| --- | --- |\n| 1 | 2 |");
        assert!(blocks.iter().any(|b| b.kind == "paragraph"
            && b.text.contains("docs (https://example.com)")
            && b.text.contains("`code`")));
        assert!(blocks.iter().any(|b| b.kind == "rule"));
    }
    #[test]
    fn blocks_keep_nested_list_depth() {
        let blocks = blocks("3. outer\n   - inner\n4. next");
        let texts: Vec<_> = blocks.iter().map(|b| (b.level, b.text.as_str())).collect();
        assert!(texts.contains(&(0, "3. outer")));
        assert!(texts.contains(&(1, "  • inner")));
        assert!(texts.contains(&(0, "4. next")));
    }
}
