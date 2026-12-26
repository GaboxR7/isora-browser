//! A page as records for Blood, as `lib.rs` describes them.

use ego_tree::NodeRef;
use scraper::{Html, Node};

const MAX_DEPTH: usize = 256;

fn push_clean(out: &mut String, text: &str) {
    out.extend(text.chars().map(|c| if c == '\x1e' || c == '\x1f' { ' ' } else { c }));
}

/// A drawing inside the page as a file of its own, in one line: what it takes
/// from the rest of the page with `use` goes inside.
fn loose_drawing(node: NodeRef<Node>) -> String {
    let Some(e) = scraper::ElementRef::wrap(node) else { return String::new() };
    let mut text = e.html();
    if text.len() > 200_000 {
        return String::new();
    }
    if text.contains("<use") {
        let mut more = String::new();
        for u in node.descendants().filter_map(|n| n.value().as_element().filter(|e| e.name() == "use")) {
            let target = u.attrs().find(|(k, _)| *k == "href" || k.ends_with(":href")).and_then(|(_, v)| v.strip_prefix('#'));
            let Some(target) = target.filter(|t| !text.contains(&format!("id=\"{t}\""))) else { continue };
            let found = node.tree().root().descendants().find(|n| n.value().as_element().is_some_and(|e| e.id() == Some(target)));
            if let Some(f) = found.and_then(scraper::ElementRef::wrap).filter(|_| more.len() < 100_000) {
                more.push_str(&f.html());
            }
        }
        if let Some(end) = text.rfind("</svg>") {
            text.insert_str(end, &format!("<defs>{more}</defs>"));
        }
    }
    let mut extra = String::new();
    let head = &text[..text.find('>').unwrap_or(0)];
    if !head.contains("xmlns=") {
        extra.push_str(" xmlns=\"http://www.w3.org/2000/svg\"");
    }
    if text.contains("xlink:") && !text.contains("xmlns:xlink") {
        extra.push_str(" xmlns:xlink=\"http://www.w3.org/1999/xlink\"");
    }
    if text.starts_with("<svg") {
        text.insert_str(4, &extra);
    }
    text.replace("&nbsp;", " ").replace(['\n', '\r', '\t'], " ")
}

/// `seen` gets the node of each record.
pub fn write_node(node: NodeRef<Node>, depth: usize, out: &mut String, seen: &mut dyn FnMut(ego_tree::NodeId)) {
    match node.value() {
        Node::Element(element) => {
            seen(node.id());
            out.push_str("E\x1f");
            out.push_str(&depth.to_string());
            out.push('\x1f');
            push_clean(out, element.name());
            for (name, value) in element.attrs() {
                out.push('\x1f');
                push_clean(out, name);
                out.push('\x1f');
                push_clean(out, value);
            }
            let drawing = element.name() == "svg";
            if drawing {
                out.push_str("\x1fisora-svg\x1f");
                push_clean(out, &loose_drawing(node));
            }
            out.push('\x1e');
            if depth < MAX_DEPTH && !drawing {
                for child in node.children() {
                    write_node(child, depth + 1, out, seen);
                }
            }
        }
        Node::Text(text) => {
            seen(node.id());
            out.push_str("T\x1f");
            out.push_str(&depth.to_string());
            out.push('\x1f');
            push_clean(out, text);
            out.push('\x1e');
        }
        _ => {}
    }
}

#[allow(dead_code)]
pub fn serialize(source: &str) -> String {
    let document = Html::parse_document(source);
    let mut out = String::new();
    write_node(*document.root_element(), 0, &mut out, &mut |_| ());
    out
}
/// As in `load.blood`.
pub const MOST_SHEETS: usize = 24;

/// The sheets that a page starts with.
pub fn sheets(page: &scraper::Html, url: &str) -> Vec<String> {
    let (Ok(base), Ok(links)) = (url::Url::parse(url), scraper::Selector::parse("link[rel][href]")) else { return Vec::new() };
    let mut out: Vec<String> = Vec::new();
    for e in page.select(&links) {
        let rel = e.attr("rel").unwrap_or("").to_ascii_lowercase();
        let printed = e.attr("media").is_some_and(|m| m.trim().eq_ignore_ascii_case("print"));
        if printed || !rel.split(' ').any(|r| r == "stylesheet") || rel.split(' ').any(|r| r == "alternate") {
            continue;
        }
        let Some(to) = e.attr("href").and_then(|h| base.join(h).ok()).filter(|u| matches!(u.scheme(), "http" | "https")) else { continue };
        if out.len() < MOST_SHEETS && !out.iter().any(|o| o == to.as_str()) {
            out.push(to.to_string());
        }
    }
    out
}

/// The addresses of the sheets of a page, one per line, and its records. Done
/// in a cell: it is the first thing that reads what a site sent.
pub fn taken_apart(url: &str, source: &str) -> (String, String) {
    let page = scraper::Html::parse_document(source);
    let mut made = String::new();
    write_node(*page.root_element(), 0, &mut made, &mut |_| ());
    (sheets(&page, url).join("\n"), made)
}
