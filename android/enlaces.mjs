// Takes the address helpers of the desktop for the telephone: node enlaces.mjs <blood-engine>
import { readFileSync, writeFileSync } from 'node:fs';
const R = process.argv[2], rd = (f) => readFileSync(`${R}/apps/motor/${f}`, 'utf8').replaceAll('\r\n', '\n');
const load = rd('load.blood'), net = rd('net.blood');
const cut = (t, from, to) => { const a = t.indexOf(from), b = t.indexOf(to, a); if (a < 0 || b < 0) throw Error('falta ' + from); return t.slice(a, b) };
const whole = (t, name) => { const i = t.indexOf(name); if (i < 0) throw Error('falta ' + name); const a = t.lastIndexOf('\n\n', i) + 2, b = t.indexOf('\n}\n', i) + 3; return t.slice(a, b) + '\n' };
const own = cut(load, "    // Only the browser's own pages lead", '    for i in 0..href.len()');
const parts = [whole(net, 'struct Url'), whole(net, 'fn parse_url'), cut(load, '/// Resolves `href`', '/// Everything a page needs').replace(own, '').replace('let origin = "$scheme://${u.host}:${u.port}"', () => 'let usual = (u.secure && u.port == 443) || (!u.secure && u.port == 80)\n    let origin = if usual { "$scheme://${u.host}" } else { "$scheme://${u.host}:${u.port}" }'),
  cut(load, '/// `@import "a.css"`', '/// The style sheets at `urls`'), cut(load, '/// The address of the picture of an', 'priv fn drawing_side'), cut(load, 'priv fn attr_size', '/// Starts downloading')];
writeFileSync(`${R}/apps/movil/links.blood`, 'namespace movil\n\n// Taken from apps/motor (net.blood and load.blood), where they are kept, by android/enlaces.mjs.\n\n' + parts.join('').trimEnd() + '\n');
console.log('enlaces', parts.join('').split('\n').length, 'lineas');
