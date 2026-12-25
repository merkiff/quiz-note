use pulldown_cmark::{html, CodeBlockKind, CowStr, Event, Options, Parser, Tag};
use yew::prelude::*;

#[derive(Properties, PartialEq)]
pub struct MarkdownProps {
    pub content: String,
}

fn is_safe_url(url: &str) -> bool {
    let cleaned: String = url
        .chars()
        .filter(|c| !c.is_ascii_control() && !c.is_whitespace())
        .collect();

    if cleaned.is_empty() || cleaned.starts_with('#') {
        return true;
    }

    if cleaned.starts_with("//") {
        return false;
    }

    let lower = cleaned.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("mailto:")
    {
        return true;
    }

    let prefix = lower.split(['/', '?', '#']).next().unwrap_or_default();
    !prefix.contains(':')
}

fn sanitize_url(url: CowStr<'_>) -> CowStr<'_> {
    if is_safe_url(&url) {
        url
    } else {
        CowStr::Borrowed("")
    }
}

fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn is_keyword(word: &str, lang: &str) -> bool {
    let lower_lang = lang.to_ascii_lowercase();
    let lower = word.to_ascii_lowercase();
    match lower_lang.as_str() {
        "sql" => matches!(
            lower.as_str(),
            "select"
                | "from"
                | "where"
                | "join"
                | "inner"
                | "left"
                | "right"
                | "outer"
                | "on"
                | "group"
                | "by"
                | "order"
                | "having"
                | "insert"
                | "into"
                | "values"
                | "update"
                | "set"
                | "delete"
                | "create"
                | "table"
                | "alter"
                | "drop"
                | "index"
                | "primary"
                | "foreign"
                | "key"
                | "references"
                | "null"
                | "not"
                | "and"
                | "or"
                | "as"
                | "distinct"
                | "limit"
                | "union"
                | "all"
                | "case"
                | "when"
                | "then"
                | "else"
                | "end"
                | "true"
                | "false"
        ),
        "rs" | "rust" => matches!(
            word,
            "fn" | "let"
                | "mut"
                | "pub"
                | "struct"
                | "enum"
                | "impl"
                | "trait"
                | "match"
                | "if"
                | "else"
                | "for"
                | "while"
                | "loop"
                | "return"
                | "use"
                | "mod"
                | "async"
                | "await"
                | "where"
                | "true"
                | "false"
                | "self"
                | "Self"
                | "Some"
                | "None"
                | "Ok"
                | "Err"
        ),
        "py" | "python" => matches!(
            word,
            "def" | "class"
                | "import"
                | "from"
                | "return"
                | "if"
                | "elif"
                | "else"
                | "for"
                | "while"
                | "in"
                | "and"
                | "or"
                | "not"
                | "True"
                | "False"
                | "None"
                | "try"
                | "except"
                | "finally"
                | "with"
                | "as"
                | "lambda"
        ),
        _ => matches!(
            word,
            "if" | "else"
                | "for"
                | "while"
                | "do"
                | "switch"
                | "case"
                | "break"
                | "continue"
                | "return"
                | "function"
                | "const"
                | "let"
                | "var"
                | "class"
                | "public"
                | "private"
                | "protected"
                | "static"
                | "void"
                | "int"
                | "float"
                | "double"
                | "char"
                | "bool"
                | "boolean"
                | "true"
                | "false"
                | "null"
                | "new"
                | "try"
                | "catch"
                | "finally"
                | "async"
                | "await"
                | "SELECT"
                | "FROM"
                | "WHERE"
                | "INSERT"
                | "UPDATE"
                | "DELETE"
        ),
    }
}

/// Pure-Rust, XSS-safe tokenizer for lightweight code block highlighting.
/// Every raw character is HTML-escaped before wrapping in `<span class="tok-*">`.
fn highlight_code(code: &str, lang: &str) -> String {
    let chars: Vec<char> = code.chars().collect();
    let len = chars.len();
    let mut i = 0;
    let mut out = String::with_capacity(code.len() * 2);
    let lower_lang = lang.to_ascii_lowercase();

    while i < len {
        let ch = chars[i];

        // Line comments: //, -- (SQL), # (Python/Shell)
        let is_slash_comment = ch == '/' && i + 1 < len && chars[i + 1] == '/';
        let is_dash_comment =
            lower_lang == "sql" && ch == '-' && i + 1 < len && chars[i + 1] == '-';
        let is_hash_comment =
            matches!(lower_lang.as_str(), "py" | "python" | "sh" | "bash" | "yaml") && ch == '#';

        if is_slash_comment || is_dash_comment || is_hash_comment {
            let start = i;
            while i < len && chars[i] != '\n' {
                i += 1;
            }
            let segment: String = chars[start..i].iter().collect();
            out.push_str("<span class=\"tok-com\">");
            out.push_str(&escape_html(&segment));
            out.push_str("</span>");
            continue;
        }

        // Block comments: /* ... */
        if ch == '/' && i + 1 < len && chars[i + 1] == '*' {
            let start = i;
            i += 2;
            while i + 1 < len && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            if i + 1 < len {
                i += 2;
            } else {
                i = len;
            }
            let segment: String = chars[start..i].iter().collect();
            out.push_str("<span class=\"tok-com\">");
            out.push_str(&escape_html(&segment));
            out.push_str("</span>");
            continue;
        }

        // Quoted strings: "..." or '...'
        if ch == '"' || ch == '\'' {
            let quote = ch;
            let start = i;
            i += 1;
            while i < len {
                if chars[i] == '\\' && i + 1 < len {
                    i += 2;
                    continue;
                }
                if chars[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            let segment: String = chars[start..i].iter().collect();
            out.push_str("<span class=\"tok-str\">");
            out.push_str(&escape_html(&segment));
            out.push_str("</span>");
            continue;
        }

        // Numbers
        if ch.is_ascii_digit()
            && (i == 0 || (!chars[i - 1].is_ascii_alphanumeric() && chars[i - 1] != '_'))
        {
            let start = i;
            while i < len && (chars[i].is_ascii_alphanumeric() || chars[i] == '.') {
                i += 1;
            }
            let segment: String = chars[start..i].iter().collect();
            out.push_str("<span class=\"tok-num\">");
            out.push_str(&escape_html(&segment));
            out.push_str("</span>");
            continue;
        }

        // Identifiers / keywords
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = i;
            while i < len && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            if is_keyword(&word, lang) {
                out.push_str("<span class=\"tok-kw\">");
                out.push_str(&escape_html(&word));
                out.push_str("</span>");
            } else {
                out.push_str(&escape_html(&word));
            }
            continue;
        }

        out.push_str(&escape_html(&ch.to_string()));
        i += 1;
    }

    out
}

fn render_safe_markdown(content: &str) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_FOOTNOTES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);

    let mut html_output = String::new();
    let mut other_events = Vec::new();
    let mut in_code_block = false;
    let mut code_lang = String::new();
    let mut code_buf = String::new();

    for event in Parser::new_ext(content, options) {
        if in_code_block {
            match event {
                Event::End(Tag::CodeBlock(_)) => {
                    in_code_block = false;
                    let safe_lang = code_lang
                        .chars()
                        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '+' || *c == '#')
                        .collect::<String>();
                    html_output.push_str("<pre>");
                    if !safe_lang.is_empty() {
                        html_output.push_str("<div class=\"code-lang-badge\">");
                        html_output.push_str(&escape_html(&safe_lang));
                        html_output.push_str("</div>");
                    }
                    html_output.push_str("<code");
                    if !safe_lang.is_empty() {
                        html_output.push_str(" class=\"language-");
                        html_output.push_str(&escape_html(&safe_lang));
                        html_output.push('"');
                    }
                    html_output.push('>');
                    html_output.push_str(&highlight_code(&code_buf, &safe_lang));
                    html_output.push_str("</code></pre>\n");
                    code_buf.clear();
                    code_lang.clear();
                }
                Event::Text(text) => code_buf.push_str(&text),
                Event::Html(raw) => code_buf.push_str(&raw),
                _ => {}
            }
            continue;
        }

        match event {
            Event::Start(Tag::CodeBlock(kind)) => {
                if !other_events.is_empty() {
                    html::push_html(&mut html_output, other_events.drain(..));
                }
                in_code_block = true;
                code_buf.clear();
                code_lang = match kind {
                    CodeBlockKind::Fenced(info) => info
                        .split_whitespace()
                        .next()
                        .unwrap_or_default()
                        .to_string(),
                    CodeBlockKind::Indented => String::new(),
                };
            }
            Event::Html(raw_html) => other_events.push(Event::Text(raw_html)),
            Event::Start(Tag::Link(link_type, dest_url, title)) => {
                other_events.push(Event::Start(Tag::Link(
                    link_type,
                    sanitize_url(dest_url),
                    title,
                )));
            }
            Event::Start(Tag::Image(link_type, dest_url, title)) => {
                other_events.push(Event::Start(Tag::Image(
                    link_type,
                    sanitize_url(dest_url),
                    title,
                )));
            }
            other => other_events.push(other),
        }
    }

    if !other_events.is_empty() {
        html::push_html(&mut html_output, other_events.into_iter());
    }

    html_output
}

#[function_component(Markdown)]
pub fn markdown(props: &MarkdownProps) -> Html {
    let html_output = use_memo(props.content.clone(), |content| render_safe_markdown(content));

    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return html! { <div class="prose prose-sm max-w-none break-words">{&props.content}</div> };
    };

    let Ok(div) = document.create_element("div") else {
        return html! { <div class="prose prose-sm max-w-none break-words">{&props.content}</div> };
    };

    div.set_inner_html(&html_output);
    div.set_class_name("prose prose-sm max-w-none break-words");

    Html::VRef(div.into())
}

#[cfg(test)]
mod tests {
    use super::{is_safe_url, render_safe_markdown};

    #[test]
    fn allows_safe_urls() {
        assert!(is_safe_url("https://example.com/path?a=1#frag"));
        assert!(is_safe_url("http://example.com"));
        assert!(is_safe_url("mailto:user@example.com"));
        assert!(is_safe_url("#section-1"));
        assert!(is_safe_url("/relative/path"));
        assert!(is_safe_url("docs/guide.md"));
        assert!(is_safe_url(""));
    }

    #[test]
    fn blocks_dangerous_and_obfuscated_urls() {
        assert!(!is_safe_url("javascript:alert(1)"));
        assert!(!is_safe_url("JaVaScRiPt:alert(1)"));
        assert!(!is_safe_url("java\tscript:alert(1)"));
        assert!(!is_safe_url("data:text/html,<script>alert(1)</script>"));
        assert!(!is_safe_url("vbscript:msgbox(1)"));
        assert!(!is_safe_url("//evil.example/payload"));
    }

    #[test]
    fn escapes_raw_html_and_strips_unsafe_links() {
        let html = render_safe_markdown(
            "Hello <script>alert(1)</script> <img src=x onerror=alert(1)> [click](javascript:alert(1)) [ok](https://example.com)",
        );
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(!html.contains("<img"));
        assert!(!html.contains("javascript:"));
        assert!(html.contains("href=\"https://example.com\""));
    }

    #[test]
    fn keeps_standard_markdown_features() {
        let html = render_safe_markdown("**bold** ~~strike~~\n\n| A | B |\n| - | - |\n| 1 | 2 |");
        assert!(html.contains("<strong>bold</strong>"));
        assert!(html.contains("<del>strike</del>"));
        assert!(html.contains("<table>"));
    }

    #[test]
    fn highlights_code_blocks_safely() {
        let html = render_safe_markdown("```sql\nSELECT * FROM users WHERE name = '<script>'\n```");
        assert!(html.contains("class=\"tok-kw\">SELECT</span>"));
        assert!(html.contains("class=\"code-lang-badge\">sql</div>"));
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;"));
    }
}
