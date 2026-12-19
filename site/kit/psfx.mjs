// PSFX for JavaScript: previews of community RGB effects in the app, on the website and in the
// community repository's validator. It mirrors crates/ps-fx (the engine that drives devices);
// psfx-conformance.json holds cases both must agree on. Change both together.
//
// Usage: const prog = compile(source, params); const [r, g, b, a] = prog.run(inputs);
// params: { name: number | boolean | "#rrggbb" | ["#rrggbb", ...] }

export const FORMAT = "psfx/1";
export const LIMITS = { sourceChars: 8000, nodes: 2000, depth: 48, lets: 64, params: 24, paletteColors: 16 };
export const INPUTS = ["x", "y", "lx", "ly", "aspect", "t", "i", "n", "size_w", "size_h", "press", "hit_x", "hit_y", "hit_age", "level"];
const CONSTS = { pi: Math.PI, tau: Math.PI * 2 };
const SYMS = ["&&", "||", "==", "!=", "<=", ">=", "+", "-", "*", "/", "%", "^", "(", ")", ",", ";", "=", "<", ">", "!", "?", ":"];
// name: [arity, kind]
const FUNCS = {
  sin: 1, cos: 1, tan: 1, asin: 1, acos: 1, atan: 1, atan2: 2, abs: 1, sign: 1, floor: 1, ceil: 1, fract: 1, round: 1,
  sqrt: 1, pow: 2, exp: 1, log: 1, min: 2, max: 2, clamp: 3, mix: 3, step: 2, smoothstep: 3, mod: 2, hash: 2, noise: 2,
  wave: 1, tri: 1, dist: 4, hsv: 3, rgb: 3, gray: 1, luma: 1, red: 1, green: 1, blue: 1, sample: 2,
};
export const FUNCTION_NAMES = Object.keys(FUNCS);

export class PsfxError extends Error {
  constructor(line, message) {
    super(line > 0 ? `line ${line}: ${message}` : message);
    this.line = line;
    this.detail = message;
  }
}
const fail = (line, msg) => { throw new PsfxError(line, msg); };

function hexColor(s) {
  if (typeof s !== "string" || !/^#[0-9a-fA-F]{6}$/.test(s)) return null;
  return [1, 3, 5].map((k) => parseInt(s.slice(k, k + 2), 16) / 255);
}

/** Parameter value → { ty, v }. */
export function paramValue(v) {
  if (typeof v === "boolean") return { ty: "num", v: v ? 1 : 0 };
  if (typeof v === "number") return Number.isFinite(v) ? { ty: "num", v } : null;
  if (typeof v === "string") { const c = hexColor(v); return c ? { ty: "col", v: c } : null; }
  if (Array.isArray(v)) { const cs = v.map(hexColor); return cs.length && cs.length <= LIMITS.paletteColors && cs.every(Boolean) ? { ty: "pal", v: cs } : null; }
  return null;
}

function lex(src) {
  const out = [];
  let i = 0, line = 1;
  const digit = (c) => c >= "0" && c <= "9";
  const alpha = (c) => /[A-Za-z_]/.test(c);
  while (i < src.length) {
    const c = src[i];
    if (c === "\n") { line++; i++; }
    else if (/\s/.test(c)) i++;
    else if (c === "/" && src[i + 1] === "/") { while (i < src.length && src[i] !== "\n") i++; }
    else if (digit(c) || (c === "." && digit(src[i + 1] ?? ""))) {
      const s = i;
      while (i < src.length && (digit(src[i]) || src[i] === ".")) i++;
      if (src[i] === "e" || src[i] === "E") { i++; if (src[i] === "-" || src[i] === "+") i++; while (i < src.length && digit(src[i])) i++; }
      const text = src.slice(s, i);
      const v = /^(\d+\.?\d*|\.\d+)([eE][-+]?\d+)?$/.test(text) ? Number(text) : NaN;
      // f32 range, like the engine.
      if (!Number.isFinite(v) || Math.abs(v) > 3.4028234663852886e38) fail(line, `${JSON.stringify(text)} is not a number`);
      out.push({ k: "num", v, line });
    } else if (c === "#") {
      const h = src.slice(i + 1, i + 7);
      if (!/^[0-9a-fA-F]{6}$/.test(h)) fail(line, "colours are written #rrggbb");
      out.push({ k: "hex", v: hexColor("#" + h), line });
      i += 7;
    } else if (alpha(c)) {
      const s = i;
      while (i < src.length && /[A-Za-z0-9_]/.test(src[i])) i++;
      out.push({ k: "id", v: src.slice(s, i), line });
    } else {
      const s = SYMS.find((x) => src.startsWith(x, i));
      if (!s) fail(line, `unexpected character ${JSON.stringify(c)}`);
      out.push({ k: "sym", v: s, line });
      i += s.length;
    }
  }
  return out;
}

const reserved = (n) => n === "let" || n === "color" || n === "alpha" || INPUTS.includes(n) || n in CONSTS || n in FUNCS;
const TYNAME = { num: "number", col: "colour", pal: "palette" };
const PREC = { "||": 1, "&&": 2, "==": 3, "!=": 3, "<": 4, ">": 4, "<=": 4, ">=": 4, "+": 5, "-": 5, "*": 6, "/": 6, "%": 6, "^": 8 };

/** Compiles a program with its current parameter values. Throws PsfxError. */
export function compile(src, params = {}) {
  if (src.length > LIMITS.sourceChars) fail(0, `the effect is longer than ${LIMITS.sourceChars} characters`);
  const names = Object.keys(params);
  if (names.length > LIMITS.params) fail(0, `more than ${LIMITS.params} parameters`);
  const pv = {};
  for (const k of names) {
    if (reserved(k) || !/^[A-Za-z][A-Za-z0-9_]*$/.test(k)) fail(0, `parameter name ${JSON.stringify(k)} is not allowed (letters, digits and _; not an input or function name)`);
    const v = paramValue(params[k]);
    if (!v) fail(0, `parameter ${k} has an invalid value (palettes take 1 to ${LIMITS.paletteColors} colours)`);
    pv[k] = v;
  }
  const toks = lex(src);
  let pos = 0, nodes = 0, depth = 0;
  const scope = [];
  const used = new Set();
  const lineAt = () => (toks[pos] ?? toks[toks.length - 1])?.line ?? 0;
  const peek = () => toks[pos];
  const eat = (s) => { if (toks[pos]?.k === "sym" && toks[pos].v === s) { pos++; return true; } return false; };
  const expect = (s) => { if (!eat(s)) fail(lineAt(), `expected ${JSON.stringify(s)}`); };
  const node = (n) => { if (++nodes > LIMITS.nodes) fail(lineAt(), `the effect is too long (more than ${LIMITS.nodes} operations)`); return n; };

  function expr() {
    if (++depth > LIMITS.depth) fail(lineAt(), "expression nested too deeply");
    const r = ternary();
    depth--;
    return r;
  }
  function ternary() {
    const c = binary(0);
    if (!eat("?")) return c;
    if (c.ty !== "num") fail(lineAt(), "the condition before ? must be a number");
    const a = expr();
    expect(":");
    const b = expr();
    if (a.ty !== b.ty || a.ty === "pal") fail(lineAt(), `both sides of ?: must have the same type (got ${TYNAME[a.ty]} and ${TYNAME[b.ty]})`);
    return { n: node({ op: "if", c: c.n, a: a.n, b: b.n }), ty: a.ty };
  }
  function binary(min) {
    let l = unary();
    for (;;) {
      const t = peek();
      if (!t || t.k !== "sym" || !(t.v in PREC)) break;
      const op = t.v, prec = PREC[op];
      if (prec < min) break;
      pos++;
      const r = op === "^" ? binary(prec) : binary(prec + 1);
      let ty;
      if (l.ty === "pal" || r.ty === "pal") fail(lineAt(), "palettes can only be read with sample(palette, position)");
      else if (["+", "-", "*", "/"].includes(op) && l.ty === "col") ty = "col";
      else if (["+", "-", "*"].includes(op) && l.ty === "num" && r.ty === "col") ty = "col";
      else if (op === "/" && l.ty === "num" && r.ty === "col") fail(lineAt(), "a number cannot be divided by a colour");
      else if (l.ty === "num" && r.ty === "num") ty = "num";
      else fail(lineAt(), "%, ^, comparisons and logic work on numbers only");
      l = { n: node({ op, a: l.n, b: r.n }), ty };
    }
    return l;
  }
  function unary() {
    if (eat("-")) { const a = unary(); if (a.ty === "pal") fail(lineAt(), "a palette cannot be negated"); return { n: node({ op: "neg", a: a.n }), ty: a.ty }; }
    if (eat("!")) { const a = unary(); if (a.ty !== "num") fail(lineAt(), "! works on numbers only"); return { n: node({ op: "not", a: a.n }), ty: "num" }; }
    if (eat("+")) return unary();
    return primary();
  }
  function primary() {
    const line = lineAt();
    const t = peek();
    if (!t) fail(line, "unexpected end of the effect");
    pos++;
    if (t.k === "num") return { n: node({ op: "num", v: t.v }), ty: "num" };
    if (t.k === "hex") return { n: node({ op: "col", v: t.v }), ty: "col" };
    if (t.k === "sym" && t.v === "(") { const r = expr(); expect(")"); return r; }
    if (t.k === "id") {
      const name = t.v;
      if (eat("(")) return call(name, line);
      for (let k = scope.length - 1; k >= 0; k--) if (scope[k].name === name) return { n: node({ op: "local", k }), ty: scope[k].ty };
      const ik = INPUTS.indexOf(name);
      if (ik >= 0) { used.add(name); return { n: node({ op: "input", name }), ty: "num" }; }
      if (name in CONSTS) return { n: node({ op: "num", v: CONSTS[name] }), ty: "num" };
      const p = pv[name];
      if (p) return { n: node(p.ty === "num" ? { op: "num", v: p.v } : p.ty === "col" ? { op: "col", v: p.v } : { op: "pal", v: p.v }), ty: p.ty };
      fail(line, `unknown name ${JSON.stringify(name)} (not an input, parameter or earlier let)`);
    }
    fail(line, `unexpected ${JSON.stringify(t.v)}`);
  }
  function call(name, line) {
    if (!(name in FUNCS)) fail(line, `unknown function ${name}()`);
    const arity = FUNCS[name];
    const args = [];
    if (!eat(")")) {
      for (;;) { args.push(expr()); if (eat(")")) break; expect(","); }
    }
    if (args.length !== arity) fail(line, `${name}() takes ${arity} argument(s), got ${args.length}`);
    const ty = args.map((a) => a.ty);
    const allNum = ty.every((x) => x === "num");
    let out = "num";
    switch (name) {
      case "hsv": case "rgb": if (!allNum) fail(line, `${name}() takes numbers`); out = "col"; break;
      case "gray": if (!allNum) fail(line, "gray() takes a number"); out = "col"; break;
      case "luma": case "red": case "green": case "blue": if (ty[0] !== "col") fail(line, `${name}() takes a colour`); break;
      case "sample": if (ty[0] !== "pal" || ty[1] !== "num") fail(line, "sample() takes a palette parameter and a number"); out = "col"; break;
      case "mix": if (ty[0] !== ty[1] || ty[0] === "pal" || ty[2] !== "num") fail(line, "mix(a, b, amount): a and b both numbers or both colours, amount a number"); out = ty[0]; break;
      case "min": case "max": case "clamp": if (ty.includes("pal") || ty.slice(1).some((x) => x !== "num")) fail(line, `${name}() takes numbers (the first may be a colour)`); out = ty[0]; break;
      default: if (!allNum) fail(line, `${name}() takes numbers`);
    }
    return { n: node({ op: "call", name, args: args.map((a) => a.n) }), ty: out };
  }

  const lets = [];
  let color = null, alphaNode = null;
  while (pos < toks.length) {
    if (eat(";")) continue;
    const line = lineAt();
    const t = peek();
    if (t.k === "id" && t.v === "let") {
      pos++;
      const nt = peek();
      if (!nt || nt.k !== "id") fail(line, "let needs a name");
      pos++;
      if (reserved(nt.v) || nt.v in pv) fail(line, `${JSON.stringify(nt.v)} is already an input, function or parameter`);
      expect("=");
      const e = expr();
      if (e.ty === "pal") fail(line, "a let cannot hold a palette");
      lets.push(e.n);
      scope.push({ name: nt.v, ty: e.ty });
      if (lets.length > LIMITS.lets) fail(line, `more than ${LIMITS.lets} lets`);
    } else if (t.k === "id" && (t.v === "color" || t.v === "alpha")) {
      pos++;
      expect("=");
      const e = expr();
      if (t.v === "color") {
        if (color) fail(line, "color is set twice");
        if (e.ty === "pal") fail(line, "color must be a colour or a number");
        color = e.ty === "num" ? { op: "call", name: "gray", args: [e.n] } : e.n;
      } else {
        if (alphaNode) fail(line, "alpha is set twice");
        if (e.ty !== "num") fail(line, "alpha must be a number from 0 to 1");
        alphaNode = e.n;
      }
    } else fail(line, "each statement is `let name = …;`, `color = …;` or `alpha = …;`");
    if (pos < toks.length) expect(";");
  }
  if (!color) fail(0, "the effect never sets color");
  return new Program(lets, color, alphaNode, {
    usesKeys: ["press", "hit_x", "hit_y", "hit_age"].some((k) => used.has(k)),
    usesAudio: used.has("level"),
    usesTime: used.has("t"),
  });
}

// ---- evaluation (same maths as crates/ps-fx) ----

export function hashU32(a, b) {
  let x = (Math.imul(a, 0x9e3779b9) ^ Math.imul(b, 0x85ebca6b) ^ 0xc2b2ae35) >>> 0;
  x = (x ^ (x >>> 16)) >>> 0;
  x = Math.imul(x, 0x7feb352d) >>> 0;
  x = (x ^ (x >>> 15)) >>> 0;
  x = Math.imul(x, 0x846ca68b) >>> 0;
  x = (x ^ (x >>> 16)) >>> 0;
  return x / 4294967295;
}
const lattice = (v) => (Math.floor(v) | 0) >>> 0;
export function noise(x, y) {
  const x0 = Math.floor(x), y0 = Math.floor(y);
  const fx = x - x0, fy = y - y0;
  const sx = fx * fx * (3 - 2 * fx), sy = fy * fy * (3 - 2 * fy);
  const ix = lattice(x0), iy = lattice(y0), ix1 = (ix + 1) >>> 0, iy1 = (iy + 1) >>> 0;
  const a = hashU32(ix, iy) + (hashU32(ix1, iy) - hashU32(ix, iy)) * sx;
  const b = hashU32(ix, iy1) + (hashU32(ix1, iy1) - hashU32(ix, iy1)) * sx;
  return a + (b - a) * sy;
}
export function hsv(h, s, v) {
  h = (h - Math.floor(h)) * 6;
  s = Math.min(1, Math.max(0, s));
  v = Math.min(1, Math.max(0, v));
  const c = v * s, x = c * (1 - Math.abs((h % 2) - 1)), m = v - c;
  const k = Math.floor(h);
  const [r, g, b] = k === 0 ? [c, x, 0] : k === 1 ? [x, c, 0] : k === 2 ? [0, c, x] : k === 3 ? [0, x, c] : k === 4 ? [x, 0, c] : [c, 0, x];
  return [r + m, g + m, b + m];
}
export function sample(p, pos) {
  const n = p.length;
  if (n === 0) return [0, 0, 0];
  if (n === 1) return p[0];
  const f = (pos - Math.floor(pos)) * n;
  const i = Math.min(Math.floor(f), n - 1);
  const a = p[i], b = p[(i + 1) % n], k = f - Math.floor(f);
  return [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
}
const fmod = (a, b) => (b === 0 ? 0 : a - b * Math.floor(a / b));
const truth = (b) => (b ? 1 : 0);
const isC = Array.isArray;
const num = (v) => (isC(v) ? v[0] : v);
const col = (v) => (isC(v) ? v : [v, v, v]);
const zip = (a, b, f) => (!isC(a) && !isC(b) ? f(a, b) : ((x, y) => [f(x[0], y[0]), f(x[1], y[1]), f(x[2], y[2])])(col(a), col(b)));
const map = (a, f) => (isC(a) ? [f(a[0]), f(a[1]), f(a[2])] : f(a));
const clean = (v) => (Number.isFinite(v) ? Math.min(1, Math.max(0, v)) : 0);

class Program {
  constructor(lets, color, alpha, uses) {
    this.lets = lets;
    this.color = color;
    this.alpha = alpha;
    Object.assign(this, uses);
  }
  ev(n, inp, L) {
    switch (n.op) {
      case "num": return n.v;
      case "col": return n.v;
      case "input": return inp[n.name] ?? 0;
      case "local": return L[n.k];
      case "pal": return 0;
      case "neg": return map(this.ev(n.a, inp, L), (x) => -x);
      case "not": return truth(num(this.ev(n.a, inp, L)) === 0);
      case "if": return num(this.ev(n.c, inp, L)) !== 0 ? this.ev(n.a, inp, L) : this.ev(n.b, inp, L);
      case "call": return this.call(n, inp, L);
    }
    const x = this.ev(n.a, inp, L), y = this.ev(n.b, inp, L);
    switch (n.op) {
      case "+": return zip(x, y, (a, b) => a + b);
      case "-": return zip(x, y, (a, b) => a - b);
      case "*": return zip(x, y, (a, b) => a * b);
      case "/": return zip(x, y, (a, b) => (b === 0 ? 0 : a / b));
      case "%": return zip(x, y, fmod);
      case "^": return zip(x, y, Math.pow);
      case "<": return truth(num(x) < num(y));
      case ">": return truth(num(x) > num(y));
      case "<=": return truth(num(x) <= num(y));
      case ">=": return truth(num(x) >= num(y));
      case "==": return truth(num(x) === num(y));
      case "!=": return truth(num(x) !== num(y));
      case "&&": return truth(num(x) !== 0 && num(y) !== 0);
      case "||": return truth(num(x) !== 0 || num(y) !== 0);
    }
    return 0;
  }
  call(n, inp, L) {
    if (n.name === "sample") return sample(n.args[0].v, num(this.ev(n.args[1], inp, L)));
    const a = (i) => this.ev(n.args[i], inp, L);
    const an = (i) => num(a(i));
    switch (n.name) {
      case "sin": return Math.sin(an(0));
      case "cos": return Math.cos(an(0));
      case "tan": return Math.tan(an(0));
      case "asin": return Math.asin(Math.min(1, Math.max(-1, an(0))));
      case "acos": return Math.acos(Math.min(1, Math.max(-1, an(0))));
      case "atan": return Math.atan(an(0));
      case "atan2": return Math.atan2(an(0), an(1));
      case "abs": return Math.abs(an(0));
      case "sign": { const v = an(0); return v > 0 ? 1 : v < 0 ? -1 : 0; }
      case "floor": return Math.floor(an(0));
      case "ceil": return Math.ceil(an(0));
      case "fract": { const v = an(0); return v - Math.floor(v); }
      case "round": return Math.floor(an(0) + 0.5);
      case "sqrt": return Math.sqrt(Math.max(0, an(0)));
      case "pow": return Math.pow(an(0), an(1));
      case "exp": return Math.exp(Math.min(80, an(0)));
      case "log": { const v = an(0); return v > 0 ? Math.log(v) : 0; }
      case "min": { const b = an(1); return map(a(0), (x) => Math.min(x, b)); }
      case "max": { const b = an(1); return map(a(0), (x) => Math.max(x, b)); }
      case "clamp": { const lo = an(1), hi = an(2); return map(a(0), (x) => Math.min(hi, Math.max(lo, x))); }
      case "mix": { const k = an(2); return zip(a(0), a(1), (x, y) => x + (y - x) * k); }
      case "step": return truth(an(1) >= an(0));
      case "smoothstep": { const e0 = an(0), e1 = an(1), x = an(2); const k = e1 === e0 ? truth(x >= e1) : Math.min(1, Math.max(0, (x - e0) / (e1 - e0))); return k * k * (3 - 2 * k); }
      case "mod": return fmod(an(0), an(1));
      case "hash": return hashU32(lattice(an(0)), lattice(an(1)));
      case "noise": return noise(an(0), an(1));
      case "wave": return 0.5 + 0.5 * Math.sin(an(0) * Math.PI * 2);
      case "tri": { const v = an(0); return 1 - Math.abs(2 * (v - Math.floor(v)) - 1); }
      case "dist": { const dx = (an(0) - an(2)) * Math.max(0.01, inp.aspect ?? 1), dy = an(1) - an(3); return Math.sqrt(dx * dx + dy * dy); }
      case "hsv": return hsv(an(0), an(1), an(2));
      case "rgb": return [an(0), an(1), an(2)];
      case "gray": { const v = an(0); return [v, v, v]; }
      case "luma": { const c = col(a(0)); return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]; }
      case "red": return col(a(0))[0];
      case "green": return col(a(0))[1];
      case "blue": return col(a(0))[2];
    }
    return 0;
  }
  /** [r, g, b, alpha], each 0..1, never NaN. */
  run(inp) {
    const L = [];
    for (const l of this.lets) L.push(this.ev(l, inp, L));
    const c = col(this.ev(this.color, inp, L));
    const al = this.alpha ? num(this.ev(this.alpha, inp, L)) : 1;
    return [clean(c[0]), clean(c[1]), clean(c[2]), clean(al)];
  }
}

/** Default inputs for previews (no key presses, silence). */
export const idleInputs = () => ({ x: 0, y: 0, lx: 0, ly: 0, aspect: 1, t: 0, i: 0, n: 1, size_w: 0.05, size_h: 0.1, press: 1000, hit_x: 0.5, hit_y: 0.5, hit_age: 1000, level: 0 });
