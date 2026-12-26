// What a page finds when its scripts run: `document`, `window` and the rest, on
// top of the few functions of `live.rs`, which arrive as `N`. Nodes are numbers there.
(function (N, W) {
  'use strict';
  const made = new Map();
  const hidden = (o, k, value) => Object.defineProperty(o, k, { value, writable: true, configurable: true, enumerable: false });
  const wrap = (id) => {
    if (id === null || id === undefined) return null;
    let o = made.get(id);
    if (o) return o;
    const kind = N.kind(id);
    let C = kind === 1 ? (custom.get(N.name(id)) ?? KINDS[N.name(id)] ?? HTMLElement) : { 3: Text, 8: Comment, 9: Document, 11: DocumentFragment }[kind] ?? Node;
    if (kind === 1 && custom.has(N.name(id))) { waiting = id; try { return new C(); } finally { waiting = null; } }
    o = Object.create(C.prototype);
    hidden(o, '_', id);
    made.set(id, o);
    return o;
  };
  const list = (ids) => { const a = ids.map(wrap); hidden(a, 'item', (i) => a[i] ?? null); return a; };
  const custom = new Map(), defined = new Map();
  let waiting = null;

  // ---- Events ----
  class Event {
    constructor(type, o = {}) {
      this.type = String(type); this.bubbles = !!o.bubbles; this.cancelable = !!o.cancelable; this.composed = !!o.composed;
      this.defaultPrevented = false; this.target = null; this.currentTarget = null; this.eventPhase = 0;
      this.timeStamp = N.now(); this.isTrusted = false; hidden(this, 'stop', 0); hidden(this, 'path', []);
    }
    preventDefault() { if (this.cancelable && !this.passive) this.defaultPrevented = true; }
    stopPropagation() { this.stop = Math.max(this.stop, 1); }
    stopImmediatePropagation() { this.stop = 2; }
    composedPath() { return this.path.slice(); }
    initEvent(t, b, c) { this.type = t; this.bubbles = !!b; this.cancelable = !!c; }
    get returnValue() { return !this.defaultPrevented; }
    set returnValue(v) { if (!v) this.preventDefault(); }
    get srcElement() { return this.target; }
  }
  class CustomEvent extends Event {
    constructor(t, o = {}) { super(t, o); this.detail = o.detail ?? null; }
    initCustomEvent(t, b, c, d) { this.initEvent(t, b, c); this.detail = d; }
  }
  const kindOf = (...keys) => class extends Event { constructor(t, o = {}) { super(t, o); for (const k of keys) this[k] = o[k] ?? 0; } };
  const MouseEvent = kindOf('clientX', 'clientY', 'pageX', 'pageY', 'screenX', 'screenY', 'button', 'buttons', 'detail', 'ctrlKey', 'shiftKey', 'altKey', 'metaKey', 'relatedTarget');
  const KeyboardEvent = kindOf('key', 'code', 'keyCode', 'which', 'ctrlKey', 'shiftKey', 'altKey', 'metaKey', 'repeat');
  const InputEvent = kindOf('data', 'inputType');
  const fail = (e) => { N.log('error', e && e.stack ? `${e}\n${e.stack}` : String(e)); };
  const guard = (f, self, ...a) => { try { return f.apply(self, a); } catch (e) { report(e); } };
  const report = (error) => {
    fail(error);
    const e = new Event('error', { cancelable: true });
    e.error = error; e.message = String(error?.message ?? error);
    try { if (typeof W.onerror === 'function') W.onerror(e.message, '', 0, 0, error); } catch (x) { fail(x); }
    hear(W, e, 2);
  };
  // `when`: 1 capture, 2 bubble, 3 both.
  const hear = (o, e, when) => {
    const all = o.heard?.get(e.type);
    e.currentTarget = o === self_ ? W : o;
    if (all) for (const l of all.slice()) {
      if (l.gone || !(when & (l.capture ? 1 : 2))) continue;
      if (l.once) o.removeEventListener(e.type, l.f, l.capture);
      e.passive = l.passive;
      try { typeof l.f === 'function' ? l.f.call(e.currentTarget, e) : l.f.handleEvent(e); } catch (x) { if (e.type === 'error') fail(x); else report(x); }
      e.passive = false;
      if (e.stop === 2) return;
    }
    if (!(when & 2)) return;
    const own = handler(o, e.type);
    if (own && !(o === W && e.type === 'error')) { if (guard(own, e.currentTarget, e) === false) e.preventDefault(); }
  };
  const handler = (o, type) => {
    const name = 'on' + type;
    if (typeof o[name] === 'function') return o[name];
    if (!(o instanceof Element)) return null;
    const code = o.getAttribute(name);
    if (!code) return null;
    const kept = o.inline ?? (hidden(o, 'inline', {}), o.inline);
    if (kept[name]?.code !== code) { try { kept[name] = { code, f: new Function('event', code) }; } catch (x) { report(x); kept[name] = { code, f: null }; } }
    return kept[name].f;
  };
  class EventTarget {
    addEventListener(type, f, o) {
      if (!f) return;
      const me = this ?? W;
      if (!me.heard) hidden(me, 'heard', new Map());
      const l = { f, capture: !!(typeof o === 'object' && o ? o.capture : o), once: !!o?.once, passive: !!o?.passive, gone: false };
      const all = me.heard.get(type) ?? [];
      if (all.some((x) => x.f === f && x.capture === l.capture)) return;
      me.heard.set(type, [...all, l]);
      o?.signal?.addEventListener?.('abort', () => me.removeEventListener(type, f, l.capture));
      N.listen(type);
    }
    removeEventListener(type, f, o) {
      const me = this ?? W, capture = !!(typeof o === 'object' && o ? o.capture : o), all = me.heard?.get(type);
      if (all) me.heard.set(type, all.filter((x) => { const same = x.f === f && x.capture === capture; if (same) x.gone = true; return !same; }));
    }
    dispatchEvent(e) {
      const me = this ?? W, path = [me];
      if (me instanceof Node) {
        for (let n = me.parentNode; n; n = n.parentNode) path.push(n);
        if (path[path.length - 1] === document && e.type !== 'load') path.push(W);
      }
      e.target = me; e.path = path; e.stop = 0;
      e.eventPhase = 1;
      for (let i = path.length - 1; i > 0 && !e.stop; i--) hear(path[i], e, 1);
      if (!e.stop) { e.eventPhase = 2; hear(me, e, 1); if (e.stop < 2) hear(me, e, 2); }
      e.eventPhase = 3;
      if (e.bubbles) for (let i = 1; i < path.length && !e.stop; i++) hear(path[i], e, 2);
      e.eventPhase = 0; e.currentTarget = null;
      return !e.defaultPrevented;
    }
  }
  const self_ = W;

  // Only `document.write` can pass it.
  const RUN = {};
  // Libraries look for these names to know what the browser can do.
  const ONS = "abort animationend animationiteration animationstart auxclick beforeinput blur cancel canplay change click close contextmenu copy cut dblclick drag dragend dragenter dragleave dragover dragstart drop durationchange ended error focus focusin focusout input invalid keydown keypress keyup load loadeddata loadedmetadata loadstart mousedown mouseenter mouseleave mousemove mouseout mouseover mouseup paste pause play playing pointercancel pointerdown pointerenter pointerleave pointermove pointerout pointerover pointerup progress reset resize scroll scrollend seeked seeking select selectionchange submit timeupdate toggle transitionend volumechange waiting wheel".split(" ").map((k) => "on" + k);
  const ons = (C) => { for (const k of ONS) Object.defineProperty(C.prototype, k, { get() { return this.set_?.[k] ?? null; }, set(f) { if (!this.set_) hidden(this, "set_", {}); this.set_[k] = typeof f === "function" ? f : null; }, configurable: true, enumerable: true }); };

  // ---- Changes seen by observers ----
  const watchers = new Set();
  let noted = false;
  const note = (type, target, more) => {
    if (!watchers.size) return;
    for (const w of watchers) for (const [node, o] of w.nodes) {
      if (!(type === 'childList' ? o.childList : type === 'attributes' ? (o.attributes ?? !!(o.attributeOldValue || o.attributeFilter)) : o.characterData)) continue;
      if (o.attributeFilter && type === 'attributes' && !o.attributeFilter.includes(more.attributeName)) continue;
      if (node !== target && !(o.subtree && node.contains(target))) continue;
      w.records.push({ type, target, addedNodes: list([]), removedNodes: list([]), previousSibling: null, nextSibling: null, attributeName: null, oldValue: null, ...more });
      break;
    }
    if (noted) return;
    noted = true;
    queueMicrotask(() => { noted = false; for (const w of [...watchers]) { const r = w.takeRecords(); if (r.length) guard(w.f, w, r, w); } });
  };
  class MutationObserver {
    constructor(f) { hidden(this, 'f', f); hidden(this, 'nodes', new Map()); hidden(this, 'records', []); }
    observe(node, o = {}) { this.nodes.set(node, o); watchers.add(this); }
    disconnect() { this.nodes.clear(); this.records = []; watchers.delete(this); }
    takeRecords() { const r = this.records; this.records = []; return r; }
  }

  // ---- Nodes ----
  const nodeOf = (x) => x instanceof Node ? x : document.createTextNode(String(x));
  const bundle = (all) => { if (all.length === 1) return nodeOf(all[0]); const f = document.createDocumentFragment(); for (const x of all) f.appendChild(nodeOf(x)); return f; };
  // New elements inside a page: scripts run and custom elements start.
  const arrived = (n) => {
    if (n._ === undefined || N.kind(n._) !== 1 || !n.isConnected) return;
    for (const id of [n._, ...N.find(n._, custom.size ? '*' : 'script', true)]) {
      const name = N.name(id);
      if (name === 'script') N.script(id);
      else if (custom.has(name)) { const e = upgrade(id); if (e.connectedCallback) guard(e.connectedCallback, e); }
    }
  };
  const left = (n) => { if (custom.size && n instanceof Element) for (const id of [n._, ...N.find(n._, '*', true)]) { const e = made.get(id); if (e?.disconnectedCallback && custom.has(N.name(id))) guard(e.disconnectedCallback, e); } };
  const upgrade = (id) => {
    const C = custom.get(N.name(id)), old = made.get(id);
    if (old instanceof C) return old;
    waiting = id;
    let e;
    try { e = new C(); } catch (x) { report(x); e = old ?? wrap(id); } finally { waiting = null; }
    for (const a of C.observedAttributes ?? []) { const v = N.attr(id, a); if (v !== null && e.attributeChangedCallback) guard(e.attributeChangedCallback, e, a, null, v); }
    return e;
  };
  class DOMException extends Error { constructor(m, n = 'Error') { super(m); this.name = n; } }
  class Node extends EventTarget {
    get nodeType() { return N.kind(this._); }
    get nodeName() { return { 1: this.tagName, 3: '#text', 8: '#comment', 9: '#document', 11: '#document-fragment' }[this.nodeType] ?? ''; }
    get parentNode() { return wrap(N.parent(this._)); }
    get parentElement() { const p = this.parentNode; return p instanceof Element ? p : null; }
    get childNodes() { return list(N.kids(this._)); }
    get firstChild() { return wrap(N.step(this._, 0)); }
    get lastChild() { return wrap(N.step(this._, 1)); }
    get nextSibling() { return wrap(N.step(this._, 2)); }
    get previousSibling() { return wrap(N.step(this._, 3)); }
    get ownerDocument() { return this === document ? null : document; }
    get isConnected() { return N.contains(document._, this._); }
    getRootNode() { let n = this; while (n.parentNode) n = n.parentNode; return n; }
    hasChildNodes() { return N.step(this._, 0) !== null; }
    contains(o) { return !!o && o._ !== undefined && N.contains(this._, o._); }
    get textContent() { return this === document ? null : N.text(this._); }
    set textContent(v) { v = v === null ? '' : String(v); if (this.nodeType === 3 || this.nodeType === 8) { this.data = v; return; } const removedNodes = this.childNodes; N.clear(this._); if (v) N.insert(this._, N.create(3, v), null); note('childList', this, { removedNodes }); }
    get nodeValue() { return this.nodeType === 3 || this.nodeType === 8 ? N.text(this._) : null; }
    set nodeValue(v) { if (this.nodeType === 3 || this.nodeType === 8) this.data = v; }
    insertBefore(n, before) {
      if (!(n instanceof Node)) throw new TypeError('No es un nodo');
      const news = n.nodeType === 11 ? n.childNodes : [n], old = n.parentNode;
      if (!N.insert(this._, n._, before ? before._ : null)) throw new DOMException('No se puede poner ahí', before ? 'NotFoundError' : 'HierarchyRequestError');
      if (old && old !== n) note('childList', old, { removedNodes: list(news.map((x) => x._)) });
      note('childList', this, { addedNodes: list(news.map((x) => x._)) });
      for (const x of news) arrived(x);
      return n;
    }
    appendChild(n) { return this.insertBefore(n, null); }
    removeChild(n) { if (!n || N.parent(n._) !== this._) throw new DOMException('No es hijo de este nodo', 'NotFoundError'); const inside = this.isConnected; N.detach(n._); if (inside) left(n); note('childList', this, { removedNodes: list([n._]) }); return n; }
    replaceChild(n, old) { const next = old.nextSibling; this.removeChild(old); this.insertBefore(n, next === n ? n.nextSibling : next); return old; }
    cloneNode(deep) { return wrap(N.clone(this._, !!deep)); }
    normalize() {}
    isSameNode(o) { return this === o; }
    isEqualNode(o) { return !!o && this.nodeType === o.nodeType && (this.outerHTML ?? this.textContent) === (o.outerHTML ?? o.textContent); }
    compareDocumentPosition(o) {
      if (o === this) return 0;
      if (this.contains(o)) return 20;
      if (o.contains(this)) return 10;
      const up = (n) => { const p = []; for (; n; n = n.parentNode) p.unshift(n); return p; };
      const a = up(this), b = up(o);
      if (a[0] !== b[0]) return 1;
      let i = 0; while (a[i] === b[i]) i++;
      const kids = a[i - 1].childNodes;
      return kids.indexOf(a[i]) < kids.indexOf(b[i]) ? 4 : 2;
    }
    remove() { this.parentNode?.removeChild(this); }
    before(...a) { this.parentNode?.insertBefore(bundle(a), this); }
    after(...a) { this.parentNode?.insertBefore(bundle(a), this.nextSibling); }
    replaceWith(...a) { const p = this.parentNode; if (p) { const next = this.nextSibling; p.removeChild(this); p.insertBefore(bundle(a), next); } }
  }
  Object.entries({ ELEMENT_NODE: 1, TEXT_NODE: 3, COMMENT_NODE: 8, DOCUMENT_NODE: 9, DOCUMENT_FRAGMENT_NODE: 11, DOCUMENT_POSITION_PRECEDING: 2, DOCUMENT_POSITION_FOLLOWING: 4, DOCUMENT_POSITION_CONTAINED_BY: 16 }).forEach(([k, v]) => { Node[k] = v; Node.prototype[k] = v; });
  class CharacterData extends Node {
    get data() { return N.text(this._); }
    set data(v) { const oldValue = this.data; N.setText(this._, String(v ?? '')); note('characterData', this, { oldValue }); }
    get length() { return this.data.length; }
    appendData(s) { this.data += s; }
    splitText(i) { const rest = document.createTextNode(this.data.slice(i)); this.data = this.data.slice(0, i); this.after(rest); return rest; }
  }
  class Text extends CharacterData { constructor(s = '') { super(); hidden(this, '_', N.create(3, String(s))); made.set(this._, this); } get wholeText() { return this.data; } }
  class Comment extends CharacterData {}
  // What documents, fragments and elements share.
  const parents = {
    querySelector(s) { const f = N.find(this._, String(s), false); if (f === null) throw new DOMException(`Selector no válido: ${s}`, 'SyntaxError'); return wrap(f[0]); },
    querySelectorAll(s) { const f = N.find(this._, String(s), true); if (f === null) throw new DOMException(`Selector no válido: ${s}`, 'SyntaxError'); return list(f); },
    getElementsByTagName(t) { return list(N.find(this._, String(t), true) ?? []); },
    getElementsByClassName(c) { return list(N.find(this._, String(c).trim().split(/\s+/).map((x) => '.' + CSS.escape(x)).join(''), true) ?? []); },
    append(...a) { this.insertBefore(bundle(a), null); },
    prepend(...a) { this.insertBefore(bundle(a), this.firstChild); },
    replaceChildren(...a) { this.textContent = ''; if (a.length) this.append(...a); },
  };
  const shared = { children: (n) => list(N.kids(n._).filter((i) => N.kind(i) === 1)), firstElementChild: (n) => n.children[0] ?? null, lastElementChild: (n) => n.children[n.children.length - 1] ?? null, childElementCount: (n) => n.children.length };
  const parentish = (C) => {
    for (const [k, f] of Object.entries(parents)) hidden(C.prototype, k, f);
    for (const [k, f] of Object.entries(shared)) Object.defineProperty(C.prototype, k, { get() { return f(this); }, configurable: true });
  };
  class DocumentFragment extends Node { constructor() { super(); hidden(this, '_', N.create(11, '')); made.set(this._, this); } getElementById(id) { return this.querySelector('#' + CSS.escape(id)); } }
  parentish(DocumentFragment);

  const dashed = (k) => k.replace(/[A-Z]/g, (c) => '-' + c.toLowerCase());
  const styleOf = (e) => {
    const read = () => { const m = new Map(); for (const d of (e.getAttribute('style') ?? '').split(/;(?![^(]*\))/)) { const i = d.indexOf(':'); if (i > 0) m.set(d.slice(0, i).trim(), d.slice(i + 1).trim()); } return m; };
    const write = (m) => e.setAttribute('style', [...m].map(([k, v]) => `${k}: ${v}`).join('; '));
    const set = (k, v) => { const m = read(), had = m.get(k); if (v === '' || v === null || v === undefined) { if (!m.delete(k)) return; } else { if (had === String(v)) return; m.set(k, String(v)); } write(m); };
    const own = {
      setProperty: (k, v, p) => set(k, v && p ? `${v} !${p}` : v), getPropertyValue: (k) => (read().get(k) ?? '').replace(/\s*!important$/, ''),
      removeProperty: (k) => { const v = read().get(k) ?? ''; set(k, ''); return v; }, getPropertyPriority: (k) => /!important$/.test(read().get(k) ?? '') ? 'important' : '',
      item: (i) => [...read().keys()][i] ?? '',
    };
    return new Proxy(own, {
      get: (o, k) => typeof k !== 'string' ? undefined : k in o ? o[k] : k === 'cssText' ? e.getAttribute('style') ?? '' : k === 'length' ? read().size : o.getPropertyValue(k === 'cssFloat' ? 'float' : dashed(k)),
      set: (o, k, v) => { if (k === 'cssText') e.setAttribute('style', v); else set(k === 'cssFloat' ? 'float' : dashed(k), v); return true; },
      has: () => true,
    });
  };
  class DOMTokenList {
    constructor(e, a = 'class') { hidden(this, 'e', e); hidden(this, 'a', a); }
    get all() { return (this.e.getAttribute(this.a) ?? '').split(/\s+/).filter(Boolean); }
    put(l) { this.e.setAttribute(this.a, [...new Set(l)].join(' ')); }
    contains(c) { return this.all.includes(c); }
    add(...c) { const l = this.all; if (c.some((x) => !l.includes(x))) this.put([...l, ...c.map(String)]); }
    remove(...c) { const l = this.all; if (c.some((x) => l.includes(x))) this.put(l.filter((x) => !c.includes(x))); }
    toggle(c, on = !this.contains(c)) { on ? this.add(c) : this.remove(c); return !!on; }
    replace(a, b) { const had = this.contains(a); if (had) this.put(this.all.map((x) => x === a ? b : x)); return had; }
    item(i) { return this.all[i] ?? null; }
    forEach(f) { this.all.forEach(f); }
    get length() { return this.all.length; }
    get value() { return this.e.getAttribute(this.a) ?? ''; }
    set value(v) { this.e.setAttribute(this.a, v); }
    toString() { return this.value; }
    [Symbol.iterator]() { return this.all[Symbol.iterator](); }
  }
  const box = () => ({ x: 0, y: 0, top: 0, left: 0, right: 0, bottom: 0, width: 0, height: 0, toJSON() { return this; } });
  class Element extends Node {
    get tagName() { const n = N.name(this._); return N.html(this._) ? n.toUpperCase() : n; }
    get localName() { return N.name(this._); }
    get namespaceURI() { return N.html(this._) ? 'http://www.w3.org/1999/xhtml' : 'http://www.w3.org/2000/svg'; }
    getAttribute(k) { return N.attr(this._, String(k).toLowerCase()) ?? N.attr(this._, String(k)); }
    hasAttribute(k) { return this.getAttribute(k) !== null; }
    setAttribute(k, v) {
      k = String(k); if (N.html(this._)) k = k.toLowerCase();
      const oldValue = N.attr(this._, k); v = String(v);
      N.setAttr(this._, k, v);
      note('attributes', this, { attributeName: k, oldValue });
      const C = custom.get(N.name(this._));
      if (C?.observedAttributes?.includes(k) && this.attributeChangedCallback) guard(this.attributeChangedCallback, this, k, oldValue, v);
    }
    removeAttribute(k) {
      const oldValue = this.getAttribute(k); if (oldValue === null) return;
      N.delAttr(this._, String(k)); note('attributes', this, { attributeName: k, oldValue });
      const C = custom.get(N.name(this._));
      if (C?.observedAttributes?.includes(k) && this.attributeChangedCallback) guard(this.attributeChangedCallback, this, k, oldValue, null);
    }
    toggleAttribute(k, on = !this.hasAttribute(k)) { on ? this.setAttribute(k, this.getAttribute(k) ?? '') : this.removeAttribute(k); return on; }
    getAttributeNS(_, k) { return this.getAttribute(k); }
    setAttributeNS(_, k, v) { this.setAttribute(k, v); }
    removeAttributeNS(_, k) { this.removeAttribute(k); }
    hasAttributes() { return N.attrs(this._).length > 0; }
    getAttributeNames() { return N.attrs(this._); }
    getAttributeNode(k) { const value = this.getAttribute(k); return value === null ? null : { name: k, value }; }
    get attributes() { return N.attrs(this._).map((name) => ({ name, localName: name, nodeName: name, value: this.getAttribute(name), specified: true })); }
    get id() { return this.getAttribute('id') ?? ''; }
    set id(v) { this.setAttribute('id', v); }
    get className() { return this.getAttribute('class') ?? ''; }
    set className(v) { this.setAttribute('class', v); }
    get classList() { return this.tokens ?? (hidden(this, 'tokens', new DOMTokenList(this)), this.tokens); }
    set classList(v) { this.className = v; }
    get innerHTML() { return N.inner(this._); }
    set innerHTML(v) { const removedNodes = watchers.size ? this.childNodes : []; if (custom.size) for (const c of this.childNodes) left(c); N.setInner(this._, String(v ?? '')); note('childList', this, { removedNodes, addedNodes: watchers.size ? this.childNodes : [] }); if (custom.size && this.isConnected) for (const id of N.find(this._, '*', true)) if (custom.has(N.name(id))) { const e = upgrade(id); if (e.connectedCallback) guard(e.connectedCallback, e); } }
    get outerHTML() { return N.outer(this._); }
    set outerHTML(v) { const t = document.createElement('template'); t.innerHTML = v; this.replaceWith(t.content); }
    insertAdjacentHTML(where, html, run) { const t = document.createElement('template'); N.setInner(t._, String(html), run === RUN); this.insertAdjacentElement(where, t.content); }
    insertAdjacentText(where, s) { this.insertAdjacentElement(where, document.createTextNode(s)); }
    insertAdjacentElement(where, n) { const w = where.toLowerCase(); if (w === 'beforebegin') this.before(n); else if (w === 'afterbegin') this.insertBefore(n, this.firstChild); else if (w === 'beforeend') this.appendChild(n); else this.after(n); return n; }
    matches(s) { const r = N.matches(this._, String(s)); if (r === null) throw new DOMException(`Selector no válido: ${s}`, 'SyntaxError'); return r; }
    closest(s) { for (let e = this; e instanceof Element; e = e.parentNode) if (e.matches(s)) return e; return null; }
    get nextElementSibling() { let n = this.nextSibling; while (n && n.nodeType !== 1) n = n.nextSibling; return n; }
    get previousElementSibling() { let n = this.previousSibling; while (n && n.nodeType !== 1) n = n.previousSibling; return n; }
    getBoundingClientRect() { return box(); }
    getClientRects() { return []; }
    scrollIntoView() {} scrollTo() {} scrollBy() {} scroll() {}
    setPointerCapture() {} releasePointerCapture() {}
    animate() { return { finished: Promise.resolve(), cancel() {}, play() {}, pause() {}, finish() {}, addEventListener() {} }; }
    getAnimations() { return []; }
  }
  parentish(Element);
  class HTMLElement extends Element {
    constructor() {
      super();
      const name = defined.get(new.target);
      if (!name) throw new TypeError('Constructor no permitido');
      hidden(this, '_', waiting ?? N.create(1, name));
      waiting = null;
      made.set(this._, this);
    }
    get style() { return this.styles ?? (hidden(this, 'styles', styleOf(this)), this.styles); }
    set style(v) { this.setAttribute('style', v); }
    get dataset() {
      const e = this;
      return new Proxy({}, {
        get: (_, k) => typeof k === 'string' ? e.getAttribute('data-' + dashed(k)) ?? undefined : undefined,
        set: (_, k, v) => { e.setAttribute('data-' + dashed(k), v); return true; },
        has: (_, k) => e.hasAttribute('data-' + dashed(k)),
        deleteProperty: (_, k) => { e.removeAttribute('data-' + dashed(k)); return true; },
        ownKeys: () => N.attrs(e._).filter((a) => a.startsWith('data-')).map((a) => a.slice(5).replace(/-([a-z])/g, (_, c) => c.toUpperCase())),
        getOwnPropertyDescriptor: (_, k) => ({ value: e.getAttribute('data-' + dashed(k)), enumerable: true, configurable: true }),
      });
    }
    get innerText() { return N.text(this._); }
    set innerText(v) { this.textContent = v; }
    get offsetParent() { return this.isConnected ? document.body : null; }
    click() { const e = new MouseEvent('click', { bubbles: true, cancelable: true }); if (this.dispatchEvent(e)) act(this); }
    focus() { if (document.active !== this) { document.active = this; this.dispatchEvent(new Event('focus')); this.dispatchEvent(new Event('focusin', { bubbles: true })); } }
    blur() { if (document.active === this) { document.active = null; this.dispatchEvent(new Event('blur')); this.dispatchEvent(new Event('focusout', { bubbles: true })); } }
    attachShadow() { throw new DOMException('Isora no tiene shadow DOM', 'NotSupportedError'); }
  }
  for (const k of ['offsetWidth', 'offsetHeight', 'offsetTop', 'offsetLeft', 'clientWidth', 'clientHeight', 'clientTop', 'clientLeft', 'scrollWidth', 'scrollHeight'])
    Object.defineProperty(Element.prototype, k, { get() { return this === document.documentElement ? (k === 'clientWidth' ? W.innerWidth : k === 'clientHeight' ? W.innerHeight : 0) : 0; }, configurable: true });
  for (const k of ['scrollTop', 'scrollLeft']) Object.defineProperty(Element.prototype, k, { get: () => 0, set() {}, configurable: true });
  const mirror = (C, names) => { for (const n of names) { const [k, a = k.toLowerCase()] = n.split(':'); Object.defineProperty(C.prototype, k, { get() { return this.getAttribute(a) ?? ''; }, set(v) { this.setAttribute(a, v); }, configurable: true }); } };
  const flags = (C, names) => { for (const k of names) Object.defineProperty(C.prototype, k, { get() { return this.hasAttribute(k.toLowerCase()); }, set(v) { this.toggleAttribute(k.toLowerCase(), !!v); }, configurable: true }); };
  const address = (C, a) => Object.defineProperty(C.prototype, a, { get() { const v = this.getAttribute(a); return v === null ? '' : N.url(v, document.baseURI)?.[0] ?? v; }, set(v) { this.setAttribute(a, v); }, configurable: true });
  mirror(HTMLElement, ['title', 'lang', 'dir', 'slot', 'role']);
  flags(HTMLElement, ['hidden']);
  Object.defineProperty(HTMLElement.prototype, 'tabIndex', { get() { return +(this.getAttribute('tabindex') ?? -1); }, set(v) { this.setAttribute('tabindex', v); } });

  class HTMLAnchorElement extends HTMLElement { toString() { return this.href; } }
  address(HTMLAnchorElement, 'href'); mirror(HTMLAnchorElement, ['target', 'rel', 'download', 'type']);
  ['', 'origin', 'protocol', 'host', 'hostname', 'port', 'pathname', 'search', 'hash'].forEach((k, i) => { if (k) Object.defineProperty(HTMLAnchorElement.prototype, k, { get() { return N.url(this.href, document.baseURI)?.[i] ?? ''; }, configurable: true }); });
  class HTMLImageElement extends HTMLElement { get complete() { return true; } get naturalWidth() { return +this.getAttribute('width') || 1; } get naturalHeight() { return +this.getAttribute('height') || 1; } get currentSrc() { return this.src; } decode() { return Promise.resolve(); } }
  address(HTMLImageElement, 'src'); mirror(HTMLImageElement, ['alt', 'srcset', 'sizes', 'width', 'height', 'loading']);
  class HTMLScriptElement extends HTMLElement { get text() { return this.textContent; } set text(v) { this.textContent = v; } }
  address(HTMLScriptElement, 'src'); mirror(HTMLScriptElement, ['type', 'charset', 'crossOrigin']); flags(HTMLScriptElement, ['async', 'defer', 'noModule']);
  class HTMLLinkElement extends HTMLElement {}
  address(HTMLLinkElement, 'href'); mirror(HTMLLinkElement, ['rel', 'type', 'media', 'as']);
  class HTMLStyleElement extends HTMLElement { get sheet() { const e = this; return { cssRules: [], insertRule(r) { e.appendChild(document.createTextNode(r)); return 0; }, deleteRule() {} }; } }
  class HTMLTemplateElement extends HTMLElement {
    get content() { if (!this.inside) { const f = document.createDocumentFragment(); hidden(this, 'inside', f); } for (const id of N.kids(this._)) N.insert(this.inside._, id, null); return this.inside; }
    set innerHTML(v) { if (this.inside) N.clear(this.inside._); N.setInner(this._, String(v)); }
    get innerHTML() { return this.inside && !this.firstChild ? this.inside.childNodes.map((n) => n.outerHTML ?? n.textContent).join('') : N.inner(this._); }
    cloneNode(deep) { const t = document.createElement('template'); for (const k of N.attrs(this._)) t.setAttribute(k, this.getAttribute(k)); if (deep) t.content.appendChild(this.content.cloneNode(true)); return t; }
  }
  class HTMLFormElement extends HTMLElement {
    get elements() { const l = this.querySelectorAll('input,select,textarea,button'); for (const e of [...l]) { const k = e.getAttribute('name') ?? e.id; if (k && !(k in l)) hidden(l, k, e); } return l; }
    get length() { return this.elements.length; }
    submit() { const u = new URL(this.action || location.href); if (this.method.toLowerCase() === 'post') { N.log('warn', 'formulario POST'); return; } u.search = new URLSearchParams([...new FormData(this)]).toString(); go(u.href); }
    requestSubmit() { if (this.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }))) this.submit(); }
    reset() { this.dispatchEvent(new Event('reset', { bubbles: true, cancelable: true })); }
    checkValidity() { return true; } reportValidity() { return true; }
  }
  address(HTMLFormElement, 'action'); mirror(HTMLFormElement, ['method', 'target', 'name', 'enctype']);
  class Field extends HTMLElement {
    get form() { return this.closest('form'); }
    get labels() { return this.id ? document.querySelectorAll(`label[for="${CSS.escape(this.id)}"]`) : list([]); }
    select() {} setSelectionRange() {} checkValidity() { return true; } reportValidity() { return true; } setCustomValidity() {}
    get validity() { return { valid: true }; }
    get selectionStart() { return this.value.length; } get selectionEnd() { return this.value.length; }
  }
  mirror(Field, ['name', 'type', 'placeholder', 'autocomplete', 'min', 'max', 'step']); flags(Field, ['disabled', 'required', 'readOnly', 'autofocus', 'multiple']);
  class HTMLInputElement extends Field {
    get type() { return (this.getAttribute('type') ?? 'text').toLowerCase(); } set type(v) { this.setAttribute('type', v); }
    get value() { return this.getAttribute('value') ?? (this.type === 'checkbox' || this.type === 'radio' ? 'on' : ''); }
    set value(v) { v = String(v ?? ''); if (this.getAttribute('value') !== v) this.setAttribute('value', v); }
    get valueAsNumber() { return parseFloat(this.value); }
    get files() { return []; }
  }
  Object.defineProperty(HTMLInputElement.prototype, 'defaultValue', { get() { return this.value; }, set() {} });
  flags(HTMLInputElement, ['checked']);
  class HTMLTextAreaElement extends Field { get value() { return this.textContent; } set value(v) { this.textContent = v; } }
  class HTMLButtonElement extends Field { get type() { return (this.getAttribute('type') ?? 'submit').toLowerCase(); } set type(v) { this.setAttribute('type', v); } get value() { return this.getAttribute('value') ?? ''; } set value(v) { this.setAttribute('value', v); } }
  class HTMLOptionElement extends HTMLElement { get value() { return this.getAttribute('value') ?? this.textContent; } set value(v) { this.setAttribute('value', v); } get text() { return this.textContent; } set text(v) { this.textContent = v; } get index() { return this.closest('select')?.options.indexOf(this) ?? 0; } }
  flags(HTMLOptionElement, ['selected', 'disabled']);
  class HTMLSelectElement extends Field {
    get options() { return this.querySelectorAll('option'); }
    get selectedIndex() { const o = this.options, i = o.findIndex((x) => x.selected); return i < 0 && o.length ? 0 : i; }
    set selectedIndex(i) { this.options.forEach((o, k) => { o.selected = k === i; }); }
    get selectedOptions() { const o = this.options[this.selectedIndex]; return o ? [o] : []; }
    get value() { return this.options[this.selectedIndex]?.value ?? ''; }
    set value(v) { this.selectedIndex = this.options.findIndex((o) => o.value === String(v)); }
    add(o) { this.appendChild(o); }
  }
  class HTMLMediaElement extends HTMLElement { play() { return Promise.reject(new DOMException('No disponible', 'NotSupportedError')); } pause() {} load() {} canPlayType() { return ''; } get paused() { return true; } get currentTime() { return 0; } set currentTime(v) {} }
  address(HTMLMediaElement, 'src');
  class HTMLCanvasElement extends HTMLElement { getContext() { return null; } toDataURL() { return 'data:,'; } }
  class HTMLIFrameElement extends HTMLElement { get contentWindow() { return null; } get contentDocument() { return null; } }
  address(HTMLIFrameElement, 'src');
  class HTMLDetailsElement extends HTMLElement {} flags(HTMLDetailsElement, ['open']);
  class HTMLDialogElement extends HTMLElement { show() { this.open = true; } showModal() { this.open = true; } close(v) { this.open = false; this.returnValue = v; this.dispatchEvent(new Event('close')); } }
  flags(HTMLDialogElement, ['open']);
  class HTMLMetaElement extends HTMLElement {} mirror(HTMLMetaElement, ['content', 'name']);
  class HTMLLabelElement extends HTMLElement {} mirror(HTMLLabelElement, ['htmlFor:for']);
  class HTMLDivElement extends HTMLElement {} class HTMLSpanElement extends HTMLElement {}
  class SVGElement extends HTMLElement {}
  const KINDS = { __proto__: null, a: HTMLAnchorElement, img: HTMLImageElement, script: HTMLScriptElement, link: HTMLLinkElement, style: HTMLStyleElement, template: HTMLTemplateElement, form: HTMLFormElement, input: HTMLInputElement, textarea: HTMLTextAreaElement, button: HTMLButtonElement, option: HTMLOptionElement, select: HTMLSelectElement, video: HTMLMediaElement, audio: HTMLMediaElement, canvas: HTMLCanvasElement, iframe: HTMLIFrameElement, details: HTMLDetailsElement, dialog: HTMLDialogElement, meta: HTMLMetaElement, label: HTMLLabelElement, div: HTMLDivElement, span: HTMLSpanElement, svg: SVGElement };

  let writing = null;
  class Document extends Node {
    get documentElement() { return this.children[0] ?? null; }
    get head() { return this.querySelector('head'); }
    get body() { return this.querySelector('body'); }
    get title() { return (this.querySelector('title')?.textContent ?? '').trim(); }
    set title(v) { let t = this.querySelector('title'); if (!t) { t = this.createElement('title'); this.head?.appendChild(t); } t.textContent = v; }
    createElement(t) { t = String(t).toLowerCase(); const C = custom.get(t); if (C) return new C(); if (!/^[a-z][^\s\/>\0]*$/.test(t)) throw new DOMException(`Nombre no válido: ${t}`, 'InvalidCharacterError'); return wrap(N.create(1, t)); }
    createElementNS(ns, t) { return ns && /svg|MathML/.test(ns) ? wrap(N.create(2, String(t))) : this.createElement(t); }
    createTextNode(s) { return wrap(N.create(3, String(s))); }
    createComment(s) { return wrap(N.create(8, String(s))); }
    createDocumentFragment() { return wrap(N.create(11, '')); }
    createEvent(k) { return /custom/i.test(k) ? new CustomEvent('') : /mouse/i.test(k) ? new MouseEvent('') : new Event(''); }
    createRange() { return { selectNode() {}, selectNodeContents() {}, setStart() {}, setEnd() {}, collapse() {}, getBoundingClientRect: box, getClientRects: () => [], createContextualFragment: (h) => { const t = document.createElement('template'); N.setInner(t._, String(h), true); return t.content; } }; }
    createTreeWalker(root, what = 0xFFFFFFFF, f) {
      const ok = (n) => (what >>> (n.nodeType - 1)) & 1 && (!f || (typeof f === 'function' ? f(n) : f.acceptNode(n)) === 1);
      return { root, currentNode: root, nextNode() { let n = this.currentNode; for (;;) { let next = n.firstChild; while (!next && n !== root) { next = n.nextSibling; if (!next) { n = n.parentNode; if (!n) return null; } } if (!next) return null; n = next; if (ok(n)) return this.currentNode = n; } } };
    }
    getElementById(id) { return wrap(N.byId(String(id))); }
    getElementsByName(n) { return this.querySelectorAll(`[name="${CSS.escape(n)}"]`); }
    importNode(n, deep) { return n.cloneNode(deep); }
    adoptNode(n) { n.remove(); return n; }
    write(...a) { const html = a.join(''); if (writing?.parentNode) writing.insertAdjacentHTML('beforebegin', html, RUN); else this.body?.insertAdjacentHTML('beforeend', html, RUN); }
    writeln(...a) { this.write(...a, '\n'); }
    open() { return this; } close() {}
    get activeElement() { return this.active ?? this.body; }
    hasFocus() { return true; }
    get forms() { return this.querySelectorAll('form'); } get images() { return this.querySelectorAll('img'); }
    get links() { return this.querySelectorAll('a[href]'); } get scripts() { return this.querySelectorAll('script'); }
    get styleSheets() { return []; }
    get defaultView() { return W; }
    get URL() { return location.href; } get documentURI() { return location.href; }
    get baseURI() { const b = N.find(this._, 'base[href]', false)[0]; return b === undefined ? location.href : N.url(N.attr(b, 'href'), location.href)?.[0] ?? location.href; }
    get domain() { return location.hostname; }
    get cookie() { return [...jar].map(([k, v]) => `${k}=${v}`).join('; '); }
    set cookie(s) { const [pair, ...rest] = String(s).split(';'), i = pair.indexOf('='); if (i < 1) return; const k = pair.slice(0, i).trim(); if (rest.some((r) => /^\s*max-age=(0|-)/i.test(r) || (/^\s*expires=/i.test(r) && Date.parse(r.split('=')[1]) < Date.now()))) jar.delete(k); else jar.set(k, pair.slice(i + 1).trim()); }
    elementFromPoint() { return null; }
    execCommand() { return false; }
    getSelection() { return W.getSelection(); }
  }
  parentish(Document); ons(Document); ons(Element);
  const jar = new Map();
  const document = wrap(N.root());
  // A document of its own, outside the page: libraries try things in it.
  const apart = (title) => {
    const h = document.createElement("html"), head = h.appendChild(document.createElement("head")), body = h.appendChild(document.createElement("body"));
    if (title !== undefined) head.appendChild(document.createElement("title")).textContent = title;
    const d = { nodeType: 9, nodeName: "#document", documentElement: h, head, body, title: title ?? "", defaultView: null, location: null, implementation: document.implementation, childNodes: [h], getElementById: (id) => h.querySelector(`#${CSS.escape(id)}`), addEventListener() {}, removeEventListener() {}, open() { return d; }, close() {}, write(s) { body.innerHTML = s; } };
    for (const k of ["querySelector", "querySelectorAll", "getElementsByTagName", "getElementsByClassName", "contains", "appendChild"]) d[k] = (...a) => h[k](...a);
    for (const k of ["createElement", "createElementNS", "createTextNode", "createComment", "createDocumentFragment", "createEvent", "createRange", "createTreeWalker", "importNode", "adoptNode"]) d[k] = (...a) => document[k](...a);
    return d;
  };
  Object.assign(document, { readyState: 'loading', compatMode: 'CSS1Compat', characterSet: 'UTF-8', charset: 'UTF-8', contentType: 'text/html', referrer: '', hidden: false, visibilityState: 'visible', fullscreenElement: null, implementation: { hasFeature: () => true, createHTMLDocument: apart }, fonts: { ready: Promise.resolve(), load: () => Promise.resolve([]), addEventListener() {}, check: () => true } });
  hidden(document, 'active', null);
  Object.defineProperty(document, 'currentScript', { get: () => writing });

  // ---- Addresses ----
  class URLSearchParams {
    constructor(q = '') { hidden(this, 'l', []); if (typeof q === 'string') { for (const p of q.replace(/^\?/, '').split('&')) if (p) { const [k, ...v] = p.split('='); this.l.push([plain(k), plain(v.join('='))]); } } else for (const [k, v] of q?.[Symbol.iterator] ? q : Object.entries(q ?? {})) this.l.push([String(k), String(v)]); }
    get(k) { return this.l.find((p) => p[0] === k)?.[1] ?? null; } getAll(k) { return this.l.filter((p) => p[0] === k).map((p) => p[1]); } has(k) { return this.l.some((p) => p[0] === k); }
    append(k, v) { this.l.push([String(k), String(v)]); this.changed?.(); } delete(k) { this.l = this.l.filter((p) => p[0] !== k); this.changed?.(); }
    set(k, v) { const i = this.l.findIndex((p) => p[0] === k); if (i < 0) return this.append(k, v); this.l = this.l.filter((p, j) => p[0] !== k || j === i); this.l[i][1] = String(v); this.changed?.(); }
    sort() { this.l.sort((a, b) => a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0); this.changed?.(); } forEach(f) { this.l.forEach(([k, v]) => f(v, k, this)); }
    keys() { return this.l.map((p) => p[0])[Symbol.iterator](); } values() { return this.l.map((p) => p[1])[Symbol.iterator](); } entries() { return this.l.map((p) => [...p])[Symbol.iterator](); } [Symbol.iterator]() { return this.entries(); } get size() { return this.l.length; }
    toString() { const e = (s) => encodeURIComponent(s).replace(/%20/g, '+').replace(/[!'()~]/g, (c) => '%' + c.charCodeAt(0).toString(16).toUpperCase()); return this.l.map(([k, v]) => `${e(k)}=${e(v)}`).join('&'); }
  }
  const plain = (s) => { s = s.replace(/\+/g, ' '); try { return decodeURIComponent(s); } catch { return s; } };
  const PARTS = ['href', 'origin', 'protocol', 'host', 'hostname', 'port', 'pathname', 'search', 'hash'];
  class URL {
    constructor(u, base) { const p = N.url(String(u), base === undefined ? null : String(base)); if (!p) throw new TypeError(`Dirección no válida: ${u}`); hidden(this, 'p', p); }
    static canParse(u, b) { return !!N.url(String(u), b === undefined ? null : String(b)); }
    static createObjectURL() { return 'blob:isora'; } static revokeObjectURL() {}
    get searchParams() { if (!this.q) { hidden(this, 'q', new URLSearchParams(this.search)); hidden(this.q, 'changed', () => { this.search = this.q.toString(); }); } return this.q; }
    toString() { return this.href; } toJSON() { return this.href; }
  }
  PARTS.forEach((k, i) => Object.defineProperty(URL.prototype, k, { get() { return this.p[i]; }, set(v) { const q = this.p.slice(); q[i] = String(v); if (k === 'href') q.splice(0, 9, ...(N.url(q[0], null) ?? this.p)); if (k === 'search' && q[7] && q[7][0] !== '?') q[7] = '?' + q[7]; if (k === 'hash' && q[8] && q[8][0] !== '#') q[8] = '#' + q[8]; if (k === 'pathname' && q[6][0] !== '/') q[6] = '/' + q[6]; if (k === 'protocol' && !q[2].endsWith(':')) q[2] += ':'; const host = k === 'hostname' || k === 'port' ? q[4] + (q[5] ? ':' + q[5] : '') : q[3]; const n = k === 'href' ? q : N.url(`${q[2]}//${host}${q[6]}${q[7]}${q[8]}`, null); if (n) this.p = n; }, enumerable: true, configurable: true }));
  let here = N.url(N.address(), null) ?? N.url('about:blank', null);
  const go = (u) => { const n = N.url(String(u), location.href); if (!n || !/^https?:$/.test(n[2])) return; if (n[8] && n[0].split('#')[0] === here[0].split('#')[0]) { here = n; W.dispatchEvent(new Event('hashchange')); return; } N.go('go', n[0]); };
  const location = { assign: go, replace: go, reload: () => N.go('go', here[0]), toString: () => here[0] };
  PARTS.forEach((k, i) => Object.defineProperty(location, k, { get: () => here[i], set: (v) => { if (k === 'href') go(v); else { const u = new URL(here[0]); u[k] = v; go(u.href); } }, enumerable: true }));
  const states = [null];
  const move = (state, u) => { if (u !== undefined && u !== null) { const n = N.url(String(u), here[0]); if (!n || n[1] !== here[1]) throw new DOMException('Otro sitio', 'SecurityError'); here = n; } };
  const history = { scrollRestoration: 'auto', get length() { return states.length; }, get state() { return states[states.length - 1]; }, pushState(s, _, u) { move(s, u); states.push(s); }, replaceState(s, _, u) { move(s, u); states[states.length - 1] = s; }, back() {}, forward() {}, go() {} };

  // ---- Timers ----
  const timers = new Map();
  let count = 0;
  const later = (f, ms, a, again) => { const id = ++count; timers.set(id, { f: typeof f === 'function' ? f : new Function(String(f)), a, ms: again ? Math.max(+ms || 0, 10) : null }); N.timer(id, Math.max(+ms || 0, again ? 10 : 0)); return id; };
  const stop = (id) => { timers.delete(+id); };

  // ---- Network ----
  const asked = new Map();
  class Headers {
    constructor(h) { hidden(this, 'm', new Map()); if (h) for (const [k, v] of h instanceof Headers ? h.m : h[Symbol.iterator] ? h : Object.entries(h)) this.append(k, v); }
    get(k) { return this.m.get(k.toLowerCase()) ?? null; } has(k) { return this.m.has(k.toLowerCase()); } set(k, v) { this.m.set(k.toLowerCase(), String(v)); } delete(k) { this.m.delete(k.toLowerCase()); }
    append(k, v) { const o = this.get(k); this.set(k, o === null ? v : `${o}, ${v}`); } forEach(f) { this.m.forEach((v, k) => f(v, k, this)); } entries() { return this.m.entries(); } keys() { return this.m.keys(); } values() { return this.m.values(); } [Symbol.iterator]() { return this.m.entries(); }
  }
  class Body {
    async text() { if (this.bodyUsed) throw new TypeError('Ya se leyó'); this.bodyUsed = true; return typeof this.raw === 'string' ? this.raw : new TextDecoder().decode(this.raw); }
    async json() { return JSON.parse(await this.text()); }
    async arrayBuffer() { return new TextEncoder().encode(await this.text()).buffer; }
    async blob() { return new Blob([await this.text()]); }
  }
  class Response extends Body {
    constructor(raw = '', o = {}) { super(); hidden(this, 'raw', raw ?? ''); this.bodyUsed = false; this.status = o.status ?? 200; this.statusText = o.statusText ?? ''; this.headers = new Headers(o.headers); this.ok = this.status >= 200 && this.status < 300; this.url = o.url ?? ''; this.redirected = false; this.type = 'basic'; }
    clone() { return new Response(this.raw, this); }
    static json(v, o) { return new Response(JSON.stringify(v), o); }
  }
  class Request extends Body { constructor(u, o = {}) { super(); const r = u instanceof Request ? u : {}; this.url = N.url(String(r.url ?? u), document.baseURI)?.[0] ?? String(u); this.method = (o.method ?? r.method ?? 'GET').toUpperCase(); this.headers = new Headers(o.headers ?? r.headers); hidden(this, 'raw', o.body ?? r.raw ?? ''); this.signal = o.signal ?? r.signal ?? null; } }
  class Blob { constructor(p = [], o = {}) { hidden(this, 'raw', p.map(String).join('')); this.size = this.raw.length; this.type = o.type ?? ''; } async text() { return this.raw; } }
  class FormData {
    constructor(form) { hidden(this, 'l', []); if (form) for (const e of form.elements) { const k = e.getAttribute('name'); if (!k || e.disabled || e.tagName === 'BUTTON' || (/^(checkbox|radio)$/.test(e.type) && !e.checked)) continue; this.l.push([k, e.value]); } }
  }
  for (const k of ['get', 'getAll', 'has', 'append', 'delete', 'set', 'forEach', 'keys', 'values', 'entries', Symbol.iterator]) hidden(FormData.prototype, k, URLSearchParams.prototype[k]);
  const send = (method, url, headers, body, done) => {
    if (body instanceof URLSearchParams || body instanceof FormData) { if (!headers.has('content-type')) headers.set('content-type', 'application/x-www-form-urlencoded;charset=UTF-8'); body = URLSearchParams.prototype.toString.call(body); }
    const id = ++count;
    asked.set(id, done);
    N.send(id, method, url, [...headers].map(([k, v]) => `${k}: ${v}`.replace(/[\r\n]/g, ' ')).join('\r\n'), body === null || body === undefined ? '' : String(body?.raw ?? body));
    return id;
  };
  const fetch = (u, o) => new Promise((ok, no) => {
    const r = new Request(u, o), dead = () => no(new DOMException('Cancelado', 'AbortError'));
    if (r.signal?.aborted) return dead();
    r.signal?.addEventListener('abort', dead);
    send(r.method, r.url, r.headers, r.raw, (status, headers, text, url) => status ? ok(new Response(text, { status, headers, url })) : no(new TypeError('No se pudo descargar')));
  });
  const lines = (h) => h.split('\r\n').slice(1).filter((l) => l.includes(':')).map((l) => [l.slice(0, l.indexOf(':')), l.slice(l.indexOf(':') + 1).trim()]);
  class XMLHttpRequest extends EventTarget {
    constructor() { super(); Object.assign(this, { readyState: 0, status: 0, statusText: '', responseText: '', response: '', responseType: '', responseURL: '', timeout: 0, withCredentials: false, upload: new EventTarget() }); hidden(this, 'h', new Headers()); hidden(this, 'got', new Headers()); }
    open(m, u) { hidden(this, 'm', String(m).toUpperCase()); hidden(this, 'u', N.url(String(u), document.baseURI)?.[0] ?? u); this.state(1); }
    state(n) { this.readyState = n; this.dispatchEvent(new Event('readystatechange')); }
    setRequestHeader(k, v) { this.h.append(k, v); } overrideMimeType() {}
    getResponseHeader(k) { return this.got.get(k); } getAllResponseHeaders() { return [...this.got].map(([k, v]) => `${k}: ${v}\r\n`).join(''); }
    abort() { hidden(this, 'dead', true); this.dispatchEvent(new Event('abort')); }
    send(body) { send(this.m, this.u, this.h, body, (status, headers, text, url) => { if (this.dead) return; this.status = status; this.got = new Headers(headers); this.responseURL = url; this.responseText = text; this.response = text; if (this.responseType === 'json') try { this.response = JSON.parse(text); } catch { this.response = null; } this.state(4); this.dispatchEvent(new Event(status ? 'load' : 'error')); this.dispatchEvent(new Event('loadend')); }); }
  }
  Object.entries({ UNSENT: 0, OPENED: 1, HEADERS_RECEIVED: 2, LOADING: 3, DONE: 4 }).forEach(([k, v]) => { XMLHttpRequest[k] = v; XMLHttpRequest.prototype[k] = v; });
  class AbortSignal extends EventTarget { constructor() { super(); this.aborted = false; this.reason = undefined; } throwIfAborted() { if (this.aborted) throw this.reason; } static timeout(ms) { const c = new AbortController(); later(() => c.abort(), ms, []); return c.signal; } }
  class AbortController { constructor() { this.signal = new AbortSignal(); } abort(r = new DOMException('Cancelado', 'AbortError')) { if (this.signal.aborted) return; this.signal.aborted = true; this.signal.reason = r; this.signal.dispatchEvent(new Event('abort')); } }

  // ---- The rest of `window` ----
  class TextEncoder { get encoding() { return 'utf-8'; } encode(s = '') { return Uint8Array.from(unescape(encodeURIComponent(String(s).toWellFormed())), (c) => c.charCodeAt(0)); } }
  class TextDecoder { get encoding() { return 'utf-8'; } decode(b) { if (!b) return ''; const u = b instanceof ArrayBuffer ? new Uint8Array(b) : new Uint8Array(b.buffer, b.byteOffset, b.byteLength); let s = ''; for (const x of u) s += String.fromCharCode(x); try { return decodeURIComponent(escape(s)); } catch { return s; } } }
  const B64 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
  const btoa = (s) => { s = String(s); let out = ''; for (let i = 0; i < s.length; i += 3) { const [a, b, c] = [0, 1, 2].map((k) => s.charCodeAt(i + k)); if (a > 255 || b > 255 || c > 255) throw new DOMException('Letra no válida', 'InvalidCharacterError'); const n = a << 16 | (b || 0) << 8 | (c || 0); out += B64[n >> 18] + B64[n >> 12 & 63] + (i + 1 < s.length ? B64[n >> 6 & 63] : '=') + (i + 2 < s.length ? B64[n & 63] : '='); } return out; };
  const atob = (s) => { let out = '', n = 0, bits = 0; for (const c of String(s).replace(/[\s=]/g, '')) { const v = B64.indexOf(c); if (v < 0) throw new DOMException('Letra no válida', 'InvalidCharacterError'); n = n << 6 | v; bits += 6; if (bits >= 8) { bits -= 8; out += String.fromCharCode(n >> bits & 255); n &= (1 << bits) - 1; } } return out; };
  const store = () => { const m = new Map(), o = { getItem: (k) => m.get(String(k)) ?? null, setItem: (k, v) => { m.set(String(k), String(v)); }, removeItem: (k) => { m.delete(String(k)); }, clear: () => m.clear(), key: (i) => [...m.keys()][i] ?? null }; return new Proxy(o, { get: (t, k) => k in t ? t[k] : k === 'length' ? m.size : m.get(k), set: (_, k, v) => { m.set(String(k), String(v)); return true; }, deleteProperty: (_, k) => { m.delete(k); return true; }, ownKeys: () => [...m.keys()], getOwnPropertyDescriptor: (_, k) => m.has(k) ? { value: m.get(k), enumerable: true, configurable: true } : undefined }); };
  const CSS = { escape: (s) => String(s).replace(/^\d/, (c) => `\\3${c} `).replace(/[^\w\-\u0080-\uffff\\ ]|(?<!\\3\d) /g, (c) => '\\' + c), supports: () => false };
  const print = (level) => (...a) => N.log(level, a.map((x) => { try { return typeof x === 'string' ? x : x instanceof Error ? `${x}\n${x.stack ?? ''}` : typeof x === 'object' ? JSON.stringify(x) : String(x); } catch { return Object.prototype.toString.call(x); } }).join(' '));
  class IntersectionObserver { constructor(f) { hidden(this, 'f', f); } observe(target) { later(() => this.gone || guard(this.f, this, [{ target, isIntersecting: true, intersectionRatio: 1, boundingClientRect: box(), intersectionRect: box(), rootBounds: null, time: N.now() }], this), 0, []); } unobserve() {} disconnect() { hidden(this, 'gone', true); } takeRecords() { return []; } }
  class Nothing { constructor() {} observe() {} unobserve() {} disconnect() {} takeRecords() { return []; } }
  const width = N.width();
  const media = (q) => { const m = String(q), n = (r) => { const x = m.match(r); return x ? parseFloat(x[1]) * (/em$/.test(x[0]) ? 16 : 1) : null; }; const lo = n(/min-width:\s*([\d.]+)(px|r?em)/), hi = n(/max-width:\s*([\d.]+)(px|r?em)/); const other = /print|prefers-color-scheme:\s*light|reduced-motion:\s*reduce|hover:\s*none|pointer:\s*coarse/.test(m); return Object.assign(new EventTarget(), { media: m, matches: !other && (lo === null || width >= lo) && (hi === null || width <= hi), onchange: null, addListener() {}, removeListener() {} }); };
  const customElements = {
    define(name, C) { if (custom.has(name)) throw new DOMException('Ya existe', 'NotSupportedError'); custom.set(name, C); defined.set(C, name); for (const id of N.find(document._, name, true) ?? []) { const e = upgrade(id); if (e.connectedCallback) guard(e.connectedCallback, e); } ready.get(name)?.ok(C); },
    get: (n) => custom.get(n), upgrade() {}, whenDefined: (n) => { if (custom.has(n)) return Promise.resolve(custom.get(n)); let r = ready.get(n); if (!r) { r = {}; r.p = new Promise((ok) => { r.ok = ok; }); ready.set(n, r); } return r.p; },
  };
  const ready = new Map();
  // Enough of `Intl` for pages that write dates and numbers: Spanish and English forms.
  const MONTHS = { es: "enero febrero marzo abril mayo junio julio agosto septiembre octubre noviembre diciembre".split(" "), en: "January February March April May June July August September October November December".split(" ") };
  const DAYS = { es: "domingo lunes martes miércoles jueves viernes sábado".split(" "), en: "Sunday Monday Tuesday Wednesday Thursday Friday Saturday".split(" ") };
  const pad = (n) => String(n).padStart(2, "0");
  class Format {
    constructor(l, o = {}) { hidden(this, "l", String((Array.isArray(l) ? l[0] : l) ?? "es")); hidden(this, "o", o ?? {}); }
    static supportedLocalesOf(l) { return [].concat(l ?? []); }
    resolvedOptions() { return { locale: this.l, timeZone: "UTC", numberingSystem: "latn", calendar: "gregory", ...this.o }; }
  }
  class NumberFormat extends Format {
    get format() { return (v) => {
      const o = this.o, es = this.l.startsWith("es"); let n = Number(v), end = "";
      if (o.notation === "compact") for (const [k, t] of [[1e9, es ? " mil M" : "B"], [1e6, "M"], [1e3, es ? " mil" : "K"]]) if (Math.abs(n) >= k) { n = Math.round(n / k * 10) / 10; end = t; break; }
      if (o.style === "percent") { n *= 100; end = "%"; }
      const most = o.maximumFractionDigits ?? Math.max(o.minimumFractionDigits ?? 0, o.style === "currency" ? 2 : o.style === "percent" ? 0 : 3), least = o.minimumFractionDigits ?? (o.style === "currency" ? Math.min(2, most) : 0);
      let [a, b = ""] = Math.abs(n).toFixed(Math.min(most, 20)).split("."); while (b.length > least && b.endsWith("0")) b = b.slice(0, -1);
      if (o.minimumIntegerDigits) a = a.padStart(o.minimumIntegerDigits, "0");
      if (o.useGrouping !== false) a = a.replace(/\B(?=(\d{3})+$)/g, es ? "." : ",");
      return (n < 0 ? "-" : "") + (o.style === "currency" ? `${o.currency} ` : "") + a + (b ? (es ? "," : ".") + b : "") + end;
    }; }
    formatToParts(v) { return [{ type: "literal", value: this.format(v) }]; }
  }
  class DateTimeFormat extends Format {
    get format() { return (v) => this.formatToParts(v).map((p) => p.value).join(""); }
    formatToParts(v) {
      const d = v === undefined ? new Date() : new Date(v); if (isNaN(d)) throw new RangeError("Fecha no válida");
      const o = { ...this.o }, k = this.l.startsWith("es") ? "es" : "en", utc = o.timeZone === "UTC", g = (n) => d[(utc ? "getUTC" : "get") + n](), out = [], put = (type, value, before) => { if (out.length) out.push({ type: "literal", value: before }); out.push({ type, value: String(value) }); };
      if (o.dateStyle) { o.day = "numeric"; o.month = o.dateStyle === "short" ? "numeric" : "long"; o.year = "numeric"; if (o.dateStyle === "full") o.weekday = "long"; } if (o.timeStyle) { o.hour = "numeric"; o.minute = "2-digit"; }
      if (!["weekday", "day", "month", "year", "hour", "minute", "second"].some((x) => o[x])) o.day = o.month = o.year = "numeric";
      const cut = (s, how) => how === "long" ? s : s.slice(0, how === "narrow" ? 1 : 3), words = o.month && !/numeric|2-digit/.test(o.month);
      const month = () => words ? cut(MONTHS[k][g("Month")], o.month) : o.month === "2-digit" ? pad(g("Month") + 1) : g("Month") + 1, day = () => o.day === "2-digit" ? pad(g("Date")) : g("Date");
      if (o.weekday) put("weekday", cut(DAYS[k][g("Day")], o.weekday), "");
      const order = k === "es" ? [["day", day], ["month", month]] : [["month", month], ["day", day]];
      order.forEach(([t, f], i) => { if (o[t]) put(t, f(), i === 0 || !o[order[0][0]] ? ", " : words ? (k === "es" ? " de " : " ") : "/"); });
      if (o.year) put("year", o.year === "2-digit" ? pad(g("FullYear") % 100) : g("FullYear"), words ? (k === "es" ? " de " : ", ") : "/");
      if (o.hour) put("hour", pad(g("Hours")), ", "); if (o.minute) put("minute", pad(g("Minutes")), ":"); if (o.second) put("second", pad(g("Seconds")), ":");
      return out;
    }
  }
  class PluralRules extends Format { select(n) { return n === 1 ? "one" : "other"; } }
  class Collator extends Format { get compare() { return (a, b) => { const x = String(a).toLowerCase(), y = String(b).toLowerCase(); return x < y ? -1 : x > y ? 1 : 0; }; } }
  class RelativeTimeFormat extends Format { format(n, unit) { const u = String(unit).replace(/s$/, ""), m = Math.abs(n); return this.l.startsWith("es") ? `${n < 0 ? "hace" : "dentro de"} ${m} ${({ second: "segundo", minute: "minuto", hour: "hora", day: "día", week: "semana", month: "mes", year: "año" })[u] ?? u}${m === 1 ? "" : u === "month" ? "es" : "s"}` : n < 0 ? `${m} ${u}${m === 1 ? "" : "s"} ago` : `in ${m} ${u}${m === 1 ? "" : "s"}`; } }
  class ListFormat extends Format { format(l) { const a = [...l]; return a.length < 2 ? a.join("") : `${a.slice(0, -1).join(", ")} ${this.l.startsWith("es") ? "y" : "and"} ${a[a.length - 1]}`; } }
  const Intl = { NumberFormat, DateTimeFormat, PluralRules, Collator, RelativeTimeFormat, ListFormat, getCanonicalLocales: (l) => [].concat(l ?? []) };
  hidden(Number.prototype, "toLocaleString", function (l, o) { return new NumberFormat(l, o).format(this); });
  hidden(Date.prototype, "toLocaleDateString", function (l, o) { return new DateTimeFormat(l, o).format(this); });
  hidden(Date.prototype, "toLocaleTimeString", function (l, o) { return new DateTimeFormat(l, { hour: "numeric", minute: "2-digit", second: "2-digit", ...o }).format(this); });
  hidden(Date.prototype, "toLocaleString", function (l, o) { return new DateTimeFormat(l, o ?? { day: "numeric", month: "numeric", year: "numeric", hour: "numeric", minute: "2-digit", second: "2-digit" }).format(this); });
  class DocumentType extends Node {} class ShadowRoot extends DocumentFragment {} class SVGSVGElement extends SVGElement {} class HTMLUnknownElement extends HTMLElement {} class NodeList {} class HTMLCollection {} class CSSStyleDeclaration {} class Selection {} class Range {} class Storage {} class CSSStyleSheet { replaceSync() {} replace() { return Promise.resolve(this); } insertRule() { return 0; } }
  class DOMParser { parseFromString(s, type) { const d = apart(); if (/html/.test(type)) { d.body.innerHTML = s; const t = d.querySelector("title"); if (t) d.title = t.textContent; } else { d.documentElement.innerHTML = String(s).replace(/^\s*<\?xml[^>]*>/, ""); d.documentElement = d.documentElement.firstElementChild ?? d.documentElement; } return d; } }
  class XMLSerializer { serializeToString(n) { return n.outerHTML ?? n.textContent ?? ""; } }
  const all = {
    DOMParser, XMLSerializer, SVGAnimatedString: class SVGAnimatedString {}, Intl, DocumentType, ShadowRoot, SVGSVGElement, HTMLUnknownElement, NodeList, HTMLCollection, CSSStyleDeclaration, Selection, Range, Storage, CSSStyleSheet, Window: EventTarget, SubmitEvent: Event, WheelEvent: MouseEvent, TouchEvent: Event, TransitionEvent: Event, AnimationEvent: Event, MessageEvent: Event, PopStateEvent: Event, HashChangeEvent: Event, StorageEvent: Event, ClipboardEvent: Event, CompositionEvent: Event, DragEvent: MouseEvent, PageTransitionEvent: Event, PromiseRejectionEvent: Event, ProgressEvent: Event,
    Event, CustomEvent, MouseEvent, PointerEvent: MouseEvent, KeyboardEvent, InputEvent, UIEvent: Event, FocusEvent: Event, ErrorEvent: Event, EventTarget, Node, Element, HTMLElement, Text, Comment, CharacterData, Document, HTMLDocument: Document, DocumentFragment, DOMException, DOMTokenList, MutationObserver, IntersectionObserver, ResizeObserver: Nothing, PerformanceObserver: Nothing,
    HTMLAnchorElement, HTMLImageElement, HTMLScriptElement, HTMLLinkElement, HTMLStyleElement, HTMLTemplateElement, HTMLFormElement, HTMLInputElement, HTMLTextAreaElement, HTMLButtonElement, HTMLOptionElement, HTMLSelectElement, HTMLMediaElement, HTMLVideoElement: HTMLMediaElement, HTMLAudioElement: HTMLMediaElement, HTMLCanvasElement, HTMLIFrameElement, HTMLDetailsElement, HTMLDialogElement, HTMLMetaElement, HTMLLabelElement, HTMLDivElement, HTMLSpanElement, SVGElement,
    NodeFilter: { SHOW_ALL: 0xFFFFFFFF, SHOW_ELEMENT: 1, SHOW_TEXT: 4, SHOW_COMMENT: 128, FILTER_ACCEPT: 1, FILTER_REJECT: 2, FILTER_SKIP: 3 },
    URL, URLSearchParams, Headers, Request, Response, FormData, Blob, XMLHttpRequest, AbortController, AbortSignal, TextEncoder, TextDecoder, CSS, customElements, document, history, fetch, atob, btoa,
    localStorage: store(), sessionStorage: store(), matchMedia: media, getComputedStyle: (e) => e.style ?? styleOf(e), getSelection: () => ({ rangeCount: 0, isCollapsed: true, removeAllRanges() {}, addRange() {}, toString: () => '' }),
    setTimeout: (f, ms, ...a) => later(f, ms, a), setInterval: (f, ms, ...a) => later(f, ms, a, true), clearTimeout: stop, clearInterval: stop, requestAnimationFrame: (f) => later(() => f(N.now()), 16, []), cancelAnimationFrame: stop, requestIdleCallback: (f) => later(() => f({ didTimeout: false, timeRemaining: () => 10 }), 1, []), cancelIdleCallback: stop,
    queueMicrotask: (f) => { Promise.resolve().then(() => guard(f)); }, structuredClone: (v) => v === undefined ? v : JSON.parse(JSON.stringify(v)), reportError: report,
    console: { log: print('log'), info: print('info'), warn: print('warn'), error: print('error'), debug: print('debug'), trace() {}, table() {}, group() {}, groupCollapsed() {}, groupEnd() {}, time() {}, timeEnd() {}, assert() {}, count() {}, dir() {} },
    navigator: { userAgent: N.agent(), language: 'es', languages: ['es', 'en'], onLine: true, cookieEnabled: true, platform: 'Win32', vendor: '', product: 'Gecko', maxTouchPoints: 0, hardwareConcurrency: 2, plugins: [], mimeTypes: [], doNotTrack: '1', webdriver: false, sendBeacon: () => true, javaEnabled: () => false },
    performance: { now: N.now, timeOrigin: Date.now(), mark() {}, measure() {}, getEntriesByType: () => [], getEntriesByName: () => [], clearMarks() {}, clearMeasures() {}, timing: { navigationStart: Date.now() } },
    crypto: { getRandomValues: (a) => { const b = new Uint8Array(a.buffer, a.byteOffset, a.byteLength); N.random(b.length).forEach((x, i) => { b[i] = x; }); return a; }, randomUUID: () => { const b = N.random(16); b[6] = b[6] & 15 | 64; b[8] = b[8] & 63 | 128; const h = b.map((x) => x.toString(16).padStart(2, '0')).join(''); return `${h.slice(0, 8)}-${h.slice(8, 12)}-${h.slice(12, 16)}-${h.slice(16, 20)}-${h.slice(20)}`; } },
    screen: { width, height: 900, availWidth: width, availHeight: 900, colorDepth: 24, pixelDepth: 24, orientation: { type: 'landscape-primary', angle: 0, addEventListener() {} } },
    innerWidth: width, innerHeight: 800, outerWidth: width, outerHeight: 900, devicePixelRatio: 1, scrollX: 0, scrollY: 0, pageXOffset: 0, pageYOffset: 0, screenX: 0, screenY: 0, isSecureContext: here[2] === 'https:', origin: here[1], name: '', closed: false, length: 0, opener: null, frameElement: null,
    scrollTo() {}, scrollBy() {}, scroll() {}, focus() {}, blur() {}, close() {}, stop() {}, print() {}, postMessage(data) { later(() => { const e = new Event('message'); e.data = data; e.origin = here[1]; e.source = W; W.dispatchEvent(e); }, 0, []); }, alert: (m) => N.log('alert', String(m)), confirm: () => false, prompt: () => null, open: (u) => { if (u) go(u); return null; },
    Image: function (w, h) { const i = document.createElement('img'); if (w) i.width = w; if (h) i.height = h; return i; }, Option: function (t, v) { const o = document.createElement('option'); if (t !== undefined) o.text = t; if (v !== undefined) o.value = v; return o; },
  };
  for (const [k, v] of Object.entries(all)) hidden(W, k, v);
  for (const k of ['addEventListener', 'removeEventListener', 'dispatchEvent']) hidden(W, k, EventTarget.prototype[k].bind(W));
  for (const k of ['window', 'self', 'top', 'parent', 'frames']) hidden(W, k, W);
  for (const o of [W, document]) Object.defineProperty(o, 'location', { get: () => location, set: go, configurable: false });
  hidden(W, 'heard', new Map());
  for (const k of ['onbeforeunload', 'onhashchange', 'onmessage', 'onpopstate', 'onunhandledrejection', ...ONS]) if (!(k in W)) W[k] = null;

  // What a click does when no script stops it. The window does what needs it: links and forms.
  const act = (e) => {
    for (let n = e; n instanceof Element; n = n.parentNode) {
      const t = N.name(n._);
      if (t === 'a' && n.hasAttribute('href')) { if (!/^\s*javascript:/i.test(n.getAttribute('href'))) go(n.getAttribute('href')); return; }
      if (t === 'label') { const f = n.htmlFor ? document.getElementById(n.htmlFor) : n.querySelector('input,select,textarea,button'); if (f && f !== e && !f.contains(e)) f.click(); return; }
      if (t === 'summary') { const d = n.parentNode; if (d instanceof HTMLDetailsElement) { d.open = !d.open; d.dispatchEvent(new Event('toggle')); } return; }
      if (t === 'input' && (n.type === 'checkbox' || n.type === 'radio')) { if (n.type === 'radio' && n.name) document.querySelectorAll('input[type=radio]').forEach((r) => { if (r !== n && r.name === n.name && r.form === n.form) r.checked = false; }); n.checked = n.type === 'radio' || !n.checked; n.dispatchEvent(new Event('input', { bubbles: true })); n.dispatchEvent(new Event('change', { bubbles: true })); return; }
      if ((t === 'button' && n.type === 'submit') || (t === 'input' && (n.type === 'submit' || n.type === 'image'))) { if (!n.disabled) n.form?.requestSubmit(); return; }
      if (t === 'button' || t === 'input') return;
    }
  };

  // What `live.rs` calls.
  return {
    ready(state) { document.readyState = state; document.dispatchEvent(new Event('readystatechange')); if (state === 'interactive') document.dispatchEvent(new Event('DOMContentLoaded', { bubbles: true })); else W.dispatchEvent(new Event('load')); },
    script(id) {
      writing = id === null ? null : wrap(id);
      // An element with an id is also a variable, unless something has that name.
      if (id !== null) for (const n of N.find(document._, '[id]', true)) {
        const k = N.attr(n, 'id');
        if (k && !(k in W)) Object.defineProperty(W, k, { get: () => document.getElementById(k) ?? undefined, set: (value) => Object.defineProperty(W, k, { value, writable: true, configurable: true, enumerable: true }), configurable: true, enumerable: false });
      }
    },
    loaded(id, ok) { wrap(id).dispatchEvent(new Event(ok ? 'load' : 'error')); },
    timer(id) { const t = timers.get(id); if (!t) return; if (t.ms === null) timers.delete(id); guard(t.f, W, ...(t.a ?? [])); if (t.ms !== null && timers.has(id)) N.timer(id, t.ms); },
    answer(id, status, head, text, url) { const f = asked.get(id); asked.delete(id); if (f) guard(f, null, status, lines(head), text, url); },
    click(id, x, y) { const e = wrap(id); for (const t of ['pointerdown', 'mousedown', 'pointerup', 'mouseup']) e.dispatchEvent(new MouseEvent(t, { bubbles: true, cancelable: true, clientX: x, clientY: y })); if (e instanceof HTMLElement && e.tabIndex >= 0) e.focus(); const c = new MouseEvent('click', { bubbles: true, cancelable: true, clientX: x, clientY: y, detail: 1 }); if (e.dispatchEvent(c)) act(e); },
    input(id, text, done) { const e = wrap(id); if (e.value !== text) { e.focus?.(); e.value = text; e.dispatchEvent(new InputEvent('input', { bubbles: true, inputType: 'insertText' })); } if (done) { for (const t of ['keydown', 'keypress', 'keyup']) if (!e.dispatchEvent(new KeyboardEvent(t, { bubbles: true, cancelable: true, key: 'Enter', code: 'Enter', keyCode: 13, which: 13 })) && t !== 'keyup') return; e.dispatchEvent(new Event('change', { bubbles: true })); e.form?.requestSubmit(); } },
    error: report,
  };
})
