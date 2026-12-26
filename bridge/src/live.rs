//! A page of our own engine that runs its scripts. It has a cell for itself
//! (`cell.rs`), with its tree and its JavaScript (Boa, written in Rust), so that
//! a slow or bad script reaches nothing else. Blood gets the tree again, in the
//! form of `bb_parse`, each time the scripts change it, and does styles and drawing.
//! `live.js` makes `document` and `window` out of the functions below.

use boa_engine::module::{Module, ModuleLoader, ModuleRequest, Referrer};
use boa_engine::object::builtins::JsArray;
use boa_engine::object::{JsObject, ObjectInitializer};
use boa_engine::{js_string, Context, JsError, JsNativeError, JsResult, JsString, JsValue, NativeFunction, Source};
use ego_tree::{NodeId, NodeRef};
use html5ever::tendril::StrTendril;
use html5ever::{ns, LocalName, QualName};
use scraper::node::{Comment, Element, Text};
use scraper::{ElementRef, Html, Node, Selector};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::wire::{self, Parts};

const AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Isora/1.0";
const MAX_SCRIPTS: usize = 60;
const MAX_NODES: usize = 400_000;
/// Downloads a page may have under way.
const MAX_ASKED: usize = 24;
/// Turns of one loop: a script that never ends is stopped.
const MAX_TURNS: u64 = 30_000_000;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the window and other threads tell the page.
enum Say {
    Click(u32, i64, i64),
    Input(u32, String, bool),
    Script(u32, Option<String>),
    Answer(u32, Option<Answer>),
}

struct Answer {
    status: u32,
    headers: String,
    text: String,
    url: String,
}

/// The way to the browser.
struct Shared {
    out: Mutex<std::io::Stdout>,
    /// Who waits for each answer.
    waiting: Mutex<HashMap<u32, Sender<Vec<u8>>>>,
    next: AtomicU32,
}

impl Shared {
    fn tell(&self, kind: u8, body: &[u8]) {
        self.tell_as(kind, 0, body);
    }

    fn tell_as(&self, kind: u8, id: u32, body: &[u8]) {
        let mut out = lock(&self.out);
        if !wire::send(&mut *out, kind, id, body) || std::io::Write::flush(&mut *out).is_err() {
            // The browser is gone.
            std::process::exit(0);
        }
    }

    fn ask(&self, kind: u8, body: &[u8]) -> Vec<u8> {
        let (to, answer) = channel();
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        lock(&self.waiting).insert(id, to);
        self.tell_as(kind, id, body);
        answer.recv().unwrap_or_default()
    }
}

// ---- The tree ----

struct Dom {
    html: Html,
    /// The nodes by the number that scripts see, and back.
    ids: Vec<NodeId>,
    back: HashMap<NodeId, u32>,
    changed: bool,
    selectors: HashMap<String, Option<Rc<Selector>>>,
    timers: Vec<(Instant, u32)>,
    /// Scripts that were added to the page, and those that already ran.
    added: Vec<u32>,
    ran: Vec<u32>,
    url: String,
    width: f64,
    start: Instant,
    say: Sender<Say>,
    shared: Arc<Shared>,
    asked: usize,
}

thread_local!(static DOM: RefCell<Option<Dom>> = const { RefCell::new(None) });

fn dom<T>(f: impl FnOnce(&mut Dom) -> T) -> T {
    DOM.with(|d| f(d.borrow_mut().as_mut().expect("page")))
}

fn name_of(tag: &str, svg: bool) -> QualName {
    QualName::new(None, if svg { ns!(svg) } else { ns!(html) }, LocalName::from(tag))
}

impl Dom {
    fn num(&mut self, id: NodeId) -> u32 {
        let ids = &mut self.ids;
        *self.back.entry(id).or_insert_with(|| {
            ids.push(id);
            ids.len() as u32 - 1
        })
    }

    fn node(&self, n: u32) -> NodeRef<'_, Node> {
        self.html.tree.get(self.ids[n as usize]).expect("node")
    }

    fn new_node(&mut self, value: Node) -> u32 {
        let id = self.html.tree.orphan(value).id();
        self.num(id)
    }

    fn within(&self, up: NodeId, mut at: NodeId) -> bool {
        loop {
            if at == up {
                return true;
            }
            match self.html.tree.get(at).and_then(|n| n.parent()) {
                Some(p) => at = p.id(),
                None => return false,
            }
        }
    }

    fn attr(&self, n: u32, name: &str) -> Option<String> {
        self.node(n).value().as_element()?.attr(name).map(str::to_string)
    }

    /// Changes the attributes. The element is made again, because it keeps its
    /// id and classes apart once they were asked for.
    fn with_attrs(&mut self, n: u32, f: impl FnOnce(&mut Vec<(QualName, StrTendril)>)) {
        let id = self.ids[n as usize];
        let mut node = self.html.tree.get_mut(id).expect("node");
        if let Node::Element(e) = node.value() {
            let mut attrs = std::mem::take(&mut e.attrs);
            f(&mut attrs);
            let mut new = Element::new(e.name.clone(), Vec::new());
            // `scraper` looks attributes up by halves, so they have to be in order.
        attrs.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        new.attrs = attrs;
            *node.value() = Node::Element(new);
            self.changed = true;
        }
    }

    fn text(&self, n: u32) -> String {
        match self.node(n).value() {
            Node::Text(t) => t.to_string(),
            Node::Comment(c) => c.to_string(),
            _ => self.node(n).descendants().filter_map(|d| d.value().as_text().map(|t| &**t)).collect(),
        }
    }

    fn insert(&mut self, parent: u32, child: u32, before: Option<u32>) -> bool {
        let (up, id) = (self.ids[parent as usize], self.ids[child as usize]);
        let kind = self.node(parent).value();
        if self.within(id, up) || kind.is_text() || kind.is_comment() {
            return false;
        }
        let mut next = before.map(|b| self.ids[b as usize]);
        if next.is_some_and(|b| self.html.tree.get(b).and_then(|n| n.parent()).map(|p| p.id()) != Some(up)) {
            return false;
        }
        let all: Vec<NodeId> = if self.node(child).value().is_fragment() { self.node(child).children().map(|c| c.id()).collect() } else { vec![id] };
        if next.is_some_and(|b| all.contains(&b)) {
            next = self.html.tree.get(next.unwrap()).and_then(|n| n.next_sibling()).map(|n| n.id());
        }
        for c in all {
            self.html.tree.get_mut(c).expect("node").detach();
            match next {
                Some(b) => { self.html.tree.get_mut(b).expect("node").insert_id_before(c); }
                None => { self.html.tree.get_mut(up).expect("node").append_id(c); }
            }
        }
        self.changed = true;
        true
    }

    fn clear(&mut self, n: u32) {
        let kids: Vec<NodeId> = self.node(n).children().map(|c| c.id()).collect();
        for k in kids {
            self.html.tree.get_mut(k).expect("node").detach();
        }
        self.changed = true;
    }

    fn copy_into(&mut self, from: NodeRef<Node>, to: NodeId, depth: usize) {
        for c in from.children() {
            let id = self.html.tree.get_mut(to).expect("node").append(c.value().clone()).id();
            if depth < 512 {
                self.copy_into(c, id, depth + 1);
            }
        }
    }

    /// Scripts that come this way do not run unless `run`, as in every browser.
    fn set_inner(&mut self, n: u32, html: &str, run: bool) {
        self.clear(n);
        // Rows and cells alone are lost outside a table.
        let start = html.trim_start().to_ascii_lowercase();
        let wraps: &[(&[&str], &str, usize)] = &[
            (&["<td", "<th>", "<th "], "<table><tbody><tr>", 3),
            (&["<tr"], "<table><tbody>", 2),
            (&["<tbody", "<thead", "<tfoot", "<caption", "<colgroup"], "<table>", 1),
        ];
        let wrap = wraps.iter().find(|w| w.0.iter().any(|s| start.starts_with(s)));
        let part = Html::parse_fragment(&format!("{}{html}", wrap.map_or("", |w| w.1)));
        let mut from: NodeRef<Node> = *part.root_element();
        for _ in 0..wrap.map_or(0, |w| w.2) {
            from = from.first_child().unwrap_or(from);
        }
        let to = self.ids[n as usize];
        self.copy_into(from, to, 0);
        if !run && html.contains("<script") {
            let mut dead = self.find(n, "script", true).unwrap_or_default();
            self.ran.append(&mut dead);
        }
    }

    fn selector(&mut self, text: &str) -> Option<Rc<Selector>> {
        if self.selectors.len() > 2000 {
            self.selectors.clear();
        }
        self.selectors.entry(text.to_string()).or_insert_with(|| Selector::parse(text).ok().map(Rc::new)).clone()
    }

    fn find(&mut self, n: u32, text: &str, all: bool) -> Option<Vec<u32>> {
        let selector = self.selector(text)?;
        let root = self.node(n);
        let scope = ElementRef::wrap(root);
        let hits = root.descendants().skip(1).filter_map(ElementRef::wrap).filter(|e| selector.matches_with_scope(e, scope)).map(|e| e.id());
        let found: Vec<NodeId> = if all { hits.collect() } else { hits.take(1).collect() };
        Some(found.into_iter().map(|id| self.num(id)).collect())
    }

    fn tree(&mut self) -> (String, Vec<u32>) {
        let (mut out, mut order) = (String::new(), Vec::new());
        crate::tree::write_node(*self.html.root_element(), 0, &mut out, &mut |id| order.push(id));
        (out, order.into_iter().map(|id| self.num(id)).collect())
    }
}

// ---- What scripts can call ----

type Args<'a> = &'a [JsValue];

fn id(a: Args, i: usize) -> JsResult<u32> {
    maybe(a, i).ok_or_else(|| JsNativeError::typ().with_message("No es un nodo").into())
}

fn maybe(a: Args, i: usize) -> Option<u32> {
    let n = a.get(i)?.as_number()? as u32;
    dom(|d| ((n as usize) < d.ids.len()).then_some(n))
}

fn number(a: Args, i: usize) -> f64 {
    a.get(i).and_then(|v| v.as_number()).unwrap_or(0.0)
}

fn string(a: Args, i: usize, c: &mut Context) -> JsResult<String> {
    Ok(a.get(i).cloned().unwrap_or_default().to_string(c)?.to_std_string_lossy())
}

fn js(s: &str) -> JsValue {
    JsString::from(s).into()
}

fn or_null(v: Option<impl Into<JsValue>>) -> JsValue {
    v.map_or(JsValue::null(), Into::into)
}

fn array(items: impl IntoIterator<Item = JsValue>, c: &mut Context) -> JsValue {
    JsArray::from_iter(items, c).into()
}

fn address(text: &str, base: Option<&str>) -> Option<url::Url> {
    match base {
        Some(b) => url::Url::parse(b).ok()?.join(text).ok(),
        None => url::Url::parse(text).ok(),
    }
}

fn natives(c: &mut Context) -> JsObject {
    let mut o = ObjectInitializer::new(c);
    let mut add = |name: &str, f: fn(&JsValue, Args, &mut Context) -> JsResult<JsValue>| {
        o.function(NativeFunction::from_fn_ptr(f), JsString::from(name), 0);
    };
    add("root", |_, _, _| Ok(dom(|d| { let r = d.html.tree.root().id(); d.num(r) }).into()));
    add("kind", |_, a, _| {
        let n = id(a, 0)?;
        Ok(dom(|d| match d.node(n).value() {
            Node::Document => 9,
            Node::Fragment => 11,
            Node::Doctype(_) => 10,
            Node::Comment(_) => 8,
            Node::Text(_) => 3,
            Node::Element(_) => 1,
            Node::ProcessingInstruction(_) => 7,
        }).into())
    });
    add("html", |_, a, _| { let n = id(a, 0)?; Ok(dom(|d| d.node(n).value().as_element().is_some_and(|e| e.name.ns == ns!(html))).into()) });
    add("name", |_, a, _| { let n = id(a, 0)?; Ok(js(&dom(|d| d.node(n).value().as_element().map_or(String::new(), |e| e.name().to_string())))) });
    // 2 is an element of a drawing.
    add("create", |_, a, c| {
        let text = string(a, 1, c)?;
        let value = match number(a, 0) as u32 {
            1 => Node::Element(Element::new(name_of(&text, false), Vec::new())),
            2 => Node::Element(Element::new(name_of(&text, true), Vec::new())),
            3 => Node::Text(Text { text: StrTendril::from(text) }),
            8 => Node::Comment(Comment { comment: StrTendril::from(text) }),
            _ => Node::Fragment,
        };
        if dom(|d| d.ids.len()) > MAX_NODES {
            return Err(JsNativeError::range().with_message("Demasiados elementos").into());
        }
        Ok(dom(|d| d.new_node(value)).into())
    });
    add("parent", |_, a, _| { let n = id(a, 0)?; Ok(or_null(dom(|d| d.node(n).parent().map(|p| p.id()).map(|p| d.num(p))))) });
    add("kids", |_, a, c| {
        let n = id(a, 0)?;
        let kids: Vec<u32> = dom(|d| { let ids: Vec<NodeId> = d.node(n).children().filter(|k| !k.value().is_doctype()).map(|k| k.id()).collect(); ids.into_iter().map(|k| d.num(k)).collect() });
        Ok(array(kids.into_iter().map(JsValue::from), c))
    });
    // First child, last child, next, previous.
    add("step", |_, a, _| {
        let n = id(a, 0)?;
        let way = number(a, 1) as u32;
        Ok(or_null(dom(|d| {
            let node = d.node(n);
            let to = match way { 0 => node.first_child(), 1 => node.last_child(), 2 => node.next_sibling(), _ => node.prev_sibling() }.map(|t| t.id());
            to.map(|t| d.num(t))
        })))
    });
    add("contains", |_, a, _| { let (n, m) = (id(a, 0)?, id(a, 1)?); Ok(dom(|d| d.within(d.ids[n as usize], d.ids[m as usize])).into()) });
    add("insert", |_, a, _| { let (p, n, b) = (id(a, 0)?, id(a, 1)?, maybe(a, 2)); Ok(dom(|d| d.insert(p, n, b)).into()) });
    add("detach", |_, a, _| { let n = id(a, 0)?; dom(|d| { let i = d.ids[n as usize]; d.html.tree.get_mut(i).expect("node").detach(); d.changed = true; }); Ok(JsValue::undefined()) });
    add("clear", |_, a, _| { let n = id(a, 0)?; dom(|d| d.clear(n)); Ok(JsValue::undefined()) });
    add("clone", |_, a, _| {
        let n = id(a, 0)?;
        let deep = a.get(1).is_some_and(|v| v.to_boolean());
        Ok(dom(|d| {
            let from = d.ids[n as usize];
            if deep {
                let new = d.html.tree.get_mut(from).expect("node").clone_subtree().id();
                d.html.tree.get_mut(new).expect("node").detach();
                d.num(new)
            } else {
                let value = d.node(n).value().clone();
                d.new_node(value)
            }
        }).into())
    });
    add("text", |_, a, _| { let n = id(a, 0)?; Ok(js(&dom(|d| d.text(n)))) });
    add("setText", |_, a, c| {
        let (n, text) = (id(a, 0)?, StrTendril::from(string(a, 1, c)?));
        dom(|d| {
            let i = d.ids[n as usize];
            match d.html.tree.get_mut(i).expect("node").value() {
                Node::Text(t) => t.text = text,
                Node::Comment(t) => t.comment = text,
                _ => return,
            }
            d.changed = true;
        });
        Ok(JsValue::undefined())
    });
    add("attr", |_, a, c| { let (n, k) = (id(a, 0)?, string(a, 1, c)?); Ok(dom(|d| d.attr(n, &k)).map_or(JsValue::null(), |v| js(&v))) });
    add("attrs", |_, a, c| {
        let n = id(a, 0)?;
        let names: Vec<String> = dom(|d| d.node(n).value().as_element().map(|e| e.attrs().map(|(k, _)| k.to_string()).collect()).unwrap_or_default());
        Ok(array(names.iter().map(|k| js(k)), c))
    });
    add("setAttr", |_, a, c| {
        let (n, k, v) = (id(a, 0)?, string(a, 1, c)?, StrTendril::from(string(a, 2, c)?));
        dom(|d| d.with_attrs(n, |all| match all.iter_mut().find(|(name, _)| *name.local == *k) {
            Some(old) => old.1 = v,
            None => all.push((QualName::new(None, ns!(), LocalName::from(k.as_str())), v)),
        }));
        Ok(JsValue::undefined())
    });
    add("delAttr", |_, a, c| { let (n, k) = (id(a, 0)?, string(a, 1, c)?); dom(|d| d.with_attrs(n, |all| all.retain(|(name, _)| *name.local != *k))); Ok(JsValue::undefined()) });
    add("inner", |_, a, _| { let n = id(a, 0)?; Ok(js(&dom(|d| ElementRef::wrap(d.node(n)).map(|e| e.inner_html()).unwrap_or_default()))) });
    add("outer", |_, a, _| { let n = id(a, 0)?; Ok(js(&dom(|d| ElementRef::wrap(d.node(n)).map(|e| e.html()).unwrap_or_default()))) });
    add("setInner", |_, a, c| { let (n, html) = (id(a, 0)?, string(a, 1, c)?); let run = a.get(2).is_some_and(|v| v.to_boolean()); dom(|d| d.set_inner(n, &html, run)); Ok(JsValue::undefined()) });
    add("find", |_, a, c| {
        let (n, s) = (id(a, 0)?, string(a, 1, c)?);
        let all = a.get(2).is_some_and(|v| v.to_boolean());
        Ok(match dom(|d| d.find(n, &s, all)) { Some(l) => array(l.into_iter().map(JsValue::from), c), None => JsValue::null() })
    });
    add("matches", |_, a, c| {
        let (n, s) = (id(a, 0)?, string(a, 1, c)?);
        Ok(or_null(dom(|d| d.selector(&s).map(|s| ElementRef::wrap(d.node(n)).is_some_and(|e| s.matches(&e))))))
    });
    add("byId", |_, a, c| {
        let want = string(a, 0, c)?;
        Ok(or_null(dom(|d| {
            let hit = d.html.tree.root().descendants().find(|n| n.value().as_element().is_some_and(|e| e.attr("id") == Some(&want))).map(|n| n.id());
            hit.map(|h| d.num(h))
        })))
    });
    // An element that a script added starts another script.
    add("script", |_, a, _| { let n = id(a, 0)?; dom(|d| if !d.ran.contains(&n) { d.ran.push(n); d.added.push(n); }); Ok(JsValue::undefined()) });
    add("listen", |_, _, _| Ok(JsValue::undefined()));
    add("timer", |_, a, _| {
        let (n, ms) = (number(a, 0) as u32, number(a, 1).clamp(0.0, 2e9) as u64);
        dom(|d| if d.timers.len() < 10_000 { d.timers.push((Instant::now() + Duration::from_millis(ms), n)); });
        Ok(JsValue::undefined())
    });
    add("now", |_, _, _| Ok(dom(|d| (d.start.elapsed().as_micros() as f64 / 100.0).floor() / 10.0).into()));
    add("width", |_, _, _| Ok(dom(|d| d.width).into()));
    add("agent", |_, _, _| Ok(js(AGENT)));
    add("address", |_, _, _| Ok(js(&dom(|d| d.url.clone()))));
    add("log", |_, a, c| {
        let (level, text) = (string(a, 0, c)?, string(a, 1, c)?);
        if cfg!(debug_assertions) {
            eprintln!("js {level}: {}", text.chars().take(600).collect::<String>());
        }
        Ok(JsValue::undefined())
    });
    add("random", |_, a, c| {
        let mut bytes = vec![0u8; (number(a, 0) as usize).min(65536)];
        getrandom::fill(&mut bytes).map_err(|_| JsNativeError::error().with_message("Sin azar"))?;
        Ok(array(bytes.into_iter().map(|b| JsValue::from(b as u32)), c))
    });
    add("url", |_, a, c| {
        let text = string(a, 0, c)?;
        let base = match a.get(1) { Some(b) if !b.is_null_or_undefined() => Some(string(a, 1, c)?), _ => None };
        let Some(u) = address(&text, base.as_deref()) else { return Ok(JsValue::null()) };
        let port = u.port().map(|p| p.to_string()).unwrap_or_default();
        let host = u.host_str().unwrap_or("").to_string();
        let whole = if port.is_empty() { host.clone() } else { format!("{host}:{port}") };
        let mark = |sign: &str, v: Option<&str>| v.filter(|v| !v.is_empty()).map_or(String::new(), |v| format!("{sign}{v}"));
        let parts = [u.as_str().to_string(), u.origin().ascii_serialization(), format!("{}:", u.scheme()), whole, host, port, u.path().to_string(), mark("?", u.query()), mark("#", u.fragment())];
        Ok(array(parts.iter().map(|p| js(p)), c))
    });
    add("go", |_, a, c| { let url = string(a, 1, c)?; dom(|d| d.shared.tell(wire::GO, url.as_bytes())); Ok(JsValue::undefined()) });
    add("send", |_, a, c| {
        let n = number(a, 0) as u32;
        // Its method, address, headers and body.
        let mut ask = Vec::new();
        for i in 1..5 {
            wire::put(&mut ask, string(a, i, c)?.as_bytes());
        }
        dom(|d| {
            let (say, shared) = (d.say.clone(), d.shared.clone());
            if d.asked >= MAX_ASKED {
                let _ = say.send(Say::Answer(n, None));
                return;
            }
            let run = move || { let _ = say.send(Say::Answer(n, answer(&shared.ask(wire::ASK_REQUEST, &ask)))); };
            d.asked += std::thread::Builder::new().spawn(run).is_ok() as usize;
        });
        Ok(JsValue::undefined())
    });
    o.build()
}

fn answer(data: &[u8]) -> Option<Answer> {
    let mut parts = Parts(data);
    Some(Answer { status: parts.number()?, headers: parts.text()?, text: parts.text()?, url: parts.text()? })
}

/// Asks for scripts, all at the same time. None waits for more than `wait`.
fn download(shared: &Shared, urls: &[String], wait: u32) -> Vec<Option<String>> {
    let mut out = vec![None; urls.len()];
    if urls.is_empty() {
        return out;
    }
    let mut body = Vec::new();
    wire::put_number(&mut body, wait);
    for url in urls {
        wire::put(&mut body, url.as_bytes());
    }
    let data = shared.ask(wire::ASK_FILES, &body);
    let mut parts = Parts(&data);
    for place in &mut out {
        let (Some(got), Some(text)) = (parts.number(), parts.text()) else { break };
        *place = (got == 1).then_some(text);
    }
    out
}

/// `import` between files. Each is downloaded when it is asked for.
struct Modules {
    shared: Arc<Shared>,
    known: RefCell<HashMap<String, Module>>,
}

impl ModuleLoader for Modules {
    async fn load_imported_module(self: Rc<Self>, referrer: Referrer, request: ModuleRequest, context: &RefCell<&mut Context>) -> JsResult<Module> {
        let wanted = request.specifier().to_std_string_lossy();
        let lost = || JsError::from(JsNativeError::typ().with_message(format!("No se pudo importar {wanted}")));
        let from = referrer.path().and_then(|p| p.to_str()).map(str::to_string).unwrap_or_else(|| dom(|d| d.url.clone()));
        // A bare name needs a map of names, which is not read.
        if !wanted.starts_with(['.', '/']) && !wanted.contains("://") {
            return Err(lost());
        }
        let url = address(&wanted, Some(&from)).filter(|u| matches!(u.scheme(), "http" | "https")).ok_or_else(lost)?.to_string();
        if let Some(m) = self.known.borrow().get(&url) {
            return Ok(m.clone());
        }
        let source = download(&self.shared, std::slice::from_ref(&url), 10_000).pop().flatten().ok_or_else(lost)?;
        let module = Module::parse(Source::from_bytes(&source).with_path(Path::new(&url)), None, &mut context.borrow_mut())?;
        self.known.borrow_mut().insert(url, module.clone());
        Ok(module)
    }

    fn init_import_meta(self: Rc<Self>, meta: &JsObject, module: &Module, context: &mut Context) {
        if let Some(path) = module.path().and_then(|p| p.to_str()) {
            let _ = meta.create_data_property(js_string!("url"), js(path), context);
        }
    }
}

// ---- The life of a page ----

struct Page {
    context: Context,
    /// What `live.js` returned.
    calls: JsObject,
    modules: Rc<Modules>,
    shared: Arc<Shared>,
    /// How many typings the scripts have seen.
    heard: u32,
    sent: Instant,
}

/// How a script of the page starts.
#[derive(Clone, Copy, PartialEq)]
enum Kind { Plain, Later, Module, Not }

fn kind(d: &Dom, n: u32) -> Kind {
    let what = d.attr(n, "type").unwrap_or_default().trim().to_ascii_lowercase();
    match what.as_str() {
        "module" => Kind::Module,
        _ if d.attr(n, "nomodule").is_some() => Kind::Not,
        "" | "text/javascript" | "application/javascript" | "application/x-javascript" | "text/ecmascript" => {
            if d.attr(n, "defer").is_some() && d.attr(n, "src").is_some() { Kind::Later } else { Kind::Plain }
        }
        _ => Kind::Not,
    }
}

fn source_url(d: &Dom, n: u32) -> Option<String> {
    let src = d.attr(n, "src")?;
    address(src.trim(), Some(&d.url)).filter(|u| matches!(u.scheme(), "http" | "https")).map(|u| u.to_string())
}

impl Page {
    fn new(d: Dom) -> JsResult<Page> {
        let shared = d.shared.clone();
        DOM.with(|p| *p.borrow_mut() = Some(d));
        let modules = Rc::new(Modules { shared: shared.clone(), known: RefCell::default() });
        let mut context = Context::builder().module_loader(modules.clone()).build()?;
        let limits = context.runtime_limits_mut();
        limits.set_loop_iteration_limit(MAX_TURNS);
        limits.set_recursion_limit(2000);
        let start = context.eval(Source::from_bytes(include_str!("live.js")))?;
        let start = start.as_callable().ok_or_else(|| JsNativeError::typ().with_message("live.js"))?;
        let (natives, global) = (natives(&mut context), context.global_object());
        let calls = start.call(&JsValue::undefined(), &[natives.into(), global.into()], &mut context)?;
        let calls = calls.as_object().ok_or_else(|| JsNativeError::typ().with_message("live.js"))?;
        Ok(Page { context, calls, modules, shared, heard: 0, sent: Instant::now() })
    }

    fn call(&mut self, name: &str, args: &[JsValue]) {
        let done = self.calls.get(JsString::from(name), &mut self.context).and_then(|f| match f.as_callable() {
            Some(f) => f.call(&JsValue::undefined(), args, &mut self.context),
            None => Ok(JsValue::undefined()),
        });
        if let Err(e) = done {
            self.failed(name, e);
        }
        self.jobs();
    }

    fn jobs(&mut self) {
        if let Err(e) = self.context.run_jobs() {
            self.failed("promesa", e);
        }
    }

    fn failed(&mut self, place: &str, e: JsError) {
        if cfg!(debug_assertions) {
            eprintln!("js {place}: {e}");
        }
    }

    fn run(&mut self, n: u32, source: &str, url: &str, module: bool) {
        self.call("script", &[if module { JsValue::null() } else { n.into() }]);
        let input = Source::from_bytes(source).with_path(Path::new(url));
        let done = if module {
            Module::parse(input, None, &mut self.context).map(|m| {
                self.modules.known.borrow_mut().insert(url.to_string(), m.clone());
                let _ = m.load_link_evaluate(&mut self.context);
            })
        } else {
            self.context.eval(input).map(|_| ())
        };
        if let Err(e) = done {
            self.failed(url, e.clone());
            if let Ok(value) = e.into_opaque(&mut self.context) {
                self.call("error", &[value]);
            }
        }
        self.jobs();
        self.call("script", &[JsValue::null()]);
        self.start_added();
    }

    /// Scripts that other scripts put in the page.
    fn start_added(&mut self) {
        for n in dom(|d| std::mem::take(&mut d.added)) {
            let (how, url, text) = dom(|d| (kind(d, n), source_url(d, n), d.text(n)));
            if how == Kind::Not {
                continue;
            }
            if dom(|d| d.attr(n, "src")).is_none() {
                let base = dom(|d| d.url.clone());
                self.run(n, &text, &base, how == Kind::Module);
                continue;
            }
            let (say, shared) = (dom(|d| d.say.clone()), self.shared.clone());
            let get = move || {
                let text = url.and_then(|u| download(&shared, &[u], 15_000).pop().flatten());
                let _ = say.send(Say::Script(n, text));
            };
            if dom(|d| d.ran.len()) < 500 {
                let _ = std::thread::Builder::new().spawn(get);
            }
        }
    }

    /// Runs the scripts that came with the page, in order.
    fn start(&mut self) {
        let mut list: Vec<(u32, Kind, Option<String>)> = dom(|d| {
            let root = d.html.tree.root().id();
            let root = d.num(root);
            let all = d.find(root, "script", true).unwrap_or_default();
            d.ran.extend(&all);
            all.into_iter().map(|n| (n, kind(d, n), d.attr(n, "src").map(|_| source_url(d, n).unwrap_or_default()))).filter(|s| s.1 != Kind::Not).take(MAX_SCRIPTS).collect()
        });
        list.sort_by_key(|s| s.1 != Kind::Plain);
        let urls: Vec<String> = list.iter().filter_map(|s| s.2.clone()).collect();
        let mut texts = download(&self.shared, &urls, 8000).into_iter();
        let base = dom(|d| d.url.clone());
        for (n, how, url) in list {
            let text = match url { Some(_) => texts.next().flatten(), None => Some(dom(|d| d.text(n))) };
            if let Some(text) = &text {
                self.run(n, text, url.as_deref().unwrap_or(&base), how == Kind::Module);
            }
            if url.is_some() {
                self.call("loaded", &[n.into(), text.is_some().into()]);
            }
        }
        self.call("ready", &[js("interactive")]);
        self.start_added();
        self.call("ready", &[js("complete")]);
        self.start_added();
    }

    fn hear(&mut self, said: Say) {
        match said {
            Say::Click(n, x, y) => self.call("click", &[n.into(), (x as f64).into(), (y as f64).into()]),
            Say::Input(n, text, done) => {
                self.heard += 1;
                self.call("input", &[n.into(), js(&text), done.into()]);
            }
            Say::Script(n, text) => {
                if let Some(text) = &text {
                    let (url, how) = dom(|d| (source_url(d, n).unwrap_or_default(), kind(d, n)));
                    self.run(n, text, &url, how == Kind::Module);
                }
                self.call("loaded", &[n.into(), text.is_some().into()]);
            }
            Say::Answer(n, answer) => {
                dom(|d| d.asked = d.asked.saturating_sub(1));
                let a = answer.unwrap_or(Answer { status: 0, headers: String::new(), text: String::new(), url: String::new() });
                self.call("answer", &[n.into(), a.status.into(), js(&a.headers), js(&a.text), js(&a.url)]);
            }
        }
        self.start_added();
    }

    /// Sends the tree if it changed, but not too often: Blood has to work out
    /// its styles each time.
    fn show(&mut self) -> Option<Duration> {
        if !dom(|d| d.changed) {
            return None;
        }
        let wait = Duration::from_millis(120).saturating_sub(self.sent.elapsed());
        if !wait.is_zero() {
            return Some(wait);
        }
        let (text, order) = dom(|d| { d.changed = false; d.tree() });
        let mut body = Vec::with_capacity(text.len() + order.len() * 4 + 12);
        wire::put_number(&mut body, self.heard);
        wire::put(&mut body, &numbers(&order));
        wire::put(&mut body, text.as_bytes());
        self.shared.tell(wire::TREE, &body);
        self.sent = Instant::now();
        None
    }

    fn live(&mut self, hear: Receiver<Say>) {
        self.start();
        loop {
            let due = self.show();
            let now = Instant::now();
            let next = dom(|d| d.timers.iter().map(|t| t.0).min()).map(|t| t.saturating_duration_since(now));
            let wait = [due, next].into_iter().flatten().min().unwrap_or(Duration::from_secs(3600));
            let said = hear.try_recv().map_err(|_| RecvTimeoutError::Timeout).or_else(|_| {
                self.shared.tell(wire::BUSY, &[0]);
                let said = hear.recv_timeout(wait);
                self.shared.tell(wire::BUSY, &[1]);
                said
            });
            match said {
                Ok(said) => self.hear(said),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let now = Instant::now();
            let mut ready: Vec<(Instant, u32)> = dom(|d| d.timers.extract_if(.., |t| t.0 <= now).collect());
            ready.sort();
            for (_, n) in ready {
                self.call("timer", &[n.into()]);
                self.start_added();
            }
        }
    }
}

fn numbers(list: &[u32]) -> Vec<u8> {
    list.iter().flat_map(|n| n.to_le_bytes()).collect()
}

/// The page that the first message has, until the browser closes its cell.
pub fn serve() {
    let mut from = std::io::stdin().lock();
    let Some((wire::PAGE, _, body)) = wire::receive(&mut from) else { return };
    let mut parts = Parts(&body);
    let (Some(width), Some(url), Some(source)) = (parts.number(), parts.text(), parts.text()) else { return };
    drop(body);
    let shared = Arc::new(Shared { out: Mutex::new(std::io::stdout()), waiting: Mutex::default(), next: AtomicU32::new(1) });
    let (say, hear) = channel();
    let (mine, back) = (shared.clone(), say.clone());
    let work = move || {
        let mut d = Dom {
            html: Html::parse_document(&source), ids: Vec::new(), back: HashMap::new(), changed: false, selectors: HashMap::new(),
            timers: Vec::new(), added: Vec::new(), ran: Vec::new(), url, width: width as f64, start: Instant::now(),
            say: back, shared: mine.clone(), asked: 0,
        };
        drop(source);
        let mut order = Vec::new();
        wire::put(&mut order, &numbers(&d.tree().1));
        mine.tell(wire::ORDER, &order);
        // A fault ends the scripts; the page stays as it was.
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match Page::new(d) {
            Ok(mut page) => page.live(hear),
            Err(e) => eprintln!("js: {e}"),
        }));
        std::process::exit(0);
    };
    // Deep pages and scripts need room; Windows gives it as it is used.
    if std::thread::Builder::new().stack_size(64 * 1024 * 1024).spawn(work).is_err() {
        return;
    }
    while let Some((kind, id, body)) = wire::receive(&mut from) {
        let mut parts = Parts(&body);
        let said = match kind {
            wire::REPLY => {
                if let Some(to) = lock(&shared.waiting).remove(&id) {
                    let _ = to.send(body);
                }
                continue;
            }
            wire::CLICK => (|| Some(Say::Click(parts.number()?, parts.number()? as i32 as i64, parts.number()? as i32 as i64)))(),
            wire::INPUT => (|| { let (n, done) = (parts.number()?, parts.number()?); Some(Say::Input(n, parts.text()?, done != 0)) })(),
            _ => None,
        };
        if let Some(said) = said {
            let _ = say.send(said);
        }
    }
    std::process::exit(0);
}
