//! PSFX: the sandboxed language of community RGB effects.
//!
//! A community effect is a short script that computes one LED's colour from its position, the
//! time and a few permitted inputs. It cannot loop, call out, read files, reach the network or
//! talk to hardware: the language has no such constructs. Peripheral Studio's engine runs it for
//! every LED of every device, so one effect adapts to any layout, to the shared desk and (through
//! the engine's monochrome path) to white-only keyboards.
//!
//! ```text
//! // Rainbow that drifts right, brighter where a key was just pressed.
//! let glow = 1 - clamp(press / 0.6, 0, 1);
//! color = hsv(x * scale - t * speed, 1, 0.6 + 0.4 * glow);
//! ```
//!
//! Statements: `let name = expr;`, `color = expr;` (required) and `alpha = expr;` (coverage,
//! default 1). Types: numbers, colours (`#rrggbb`, `rgb()`, `hsv()`) and palettes (parameters
//! only, read with `sample(p, pos)`). Limits keep the cost per LED bounded (see [`LIMITS`]).
//!
//! The same language is implemented in JavaScript for previews (`community-kit/psfx.mjs`);
//! `community-kit/psfx-conformance.json` holds cases both implementations must agree on.

use std::collections::BTreeMap;
use std::fmt;

/// Version of the language. Effect files declare `"format": "psfx/1"`.
pub const FORMAT: &str = "psfx/1";

/// Hard limits on a program.
pub struct Limits {
    pub source_chars: usize,
    pub nodes: usize,
    pub depth: usize,
    pub lets: usize,
    pub params: usize,
    pub palette_colors: usize,
}

pub const LIMITS: Limits = Limits { source_chars: 8000, nodes: 2000, depth: 48, lets: 64, params: 24, palette_colors: 16 };

/// Values the engine provides for one LED.
#[derive(Debug, Clone, Copy, Default)]
pub struct Inputs {
    /// Position on the scene, 0..1 (the shared desk when the device is placed on one).
    pub x: f32,
    pub y: f32,
    /// Position on the device itself, 0..1.
    pub lx: f32,
    pub ly: f32,
    /// Width / height of the scene.
    pub aspect: f32,
    /// Seconds since the effect started.
    pub t: f32,
    /// LED index on the device and LED count.
    pub i: f32,
    pub n: f32,
    /// Size of this LED's key or zone, fractions of the scene.
    pub size_w: f32,
    pub size_h: f32,
    /// Seconds since this LED's key was pressed (1000 if not recently).
    pub press: f32,
    /// Position and age (seconds) of the most recent key press anywhere (age 1000 if none).
    pub hit_x: f32,
    pub hit_y: f32,
    pub hit_age: f32,
    /// Loudness of what the computer plays, 0..1.
    pub level: f32,
}

/// Input names, in [`Inputs`] order. `press`/`hit_*` need key presses (never which key);
/// `level` needs the audio level.
pub const INPUTS: &[&str] = &["x", "y", "lx", "ly", "aspect", "t", "i", "n", "size_w", "size_h", "press", "hit_x", "hit_y", "hit_age", "level"];

impl Inputs {
    fn get(&self, k: usize) -> f32 {
        match k {
            0 => self.x,
            1 => self.y,
            2 => self.lx,
            3 => self.ly,
            4 => self.aspect,
            5 => self.t,
            6 => self.i,
            7 => self.n,
            8 => self.size_w,
            9 => self.size_h,
            10 => self.press,
            11 => self.hit_x,
            12 => self.hit_y,
            13 => self.hit_age,
            _ => self.level,
        }
    }
}

/// A parameter value from the effect's settings.
#[derive(Debug, Clone, PartialEq)]
pub enum Param {
    Num(f32),
    Color([f32; 3]),
    Palette(Vec<[f32; 3]>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line > 0 { write!(f, "line {}: {}", self.line, self.message) } else { write!(f, "{}", self.message) }
    }
}

impl std::error::Error for Error {}

fn err<T>(line: usize, message: impl Into<String>) -> Result<T, Error> {
    Err(Error { line, message: message.into() })
}

// ---- lexer --------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f32),
    Hex([f32; 3]),
    Ident(String),
    Sym(&'static str),
}

const SYMS: &[&str] = &["&&", "||", "==", "!=", "<=", ">=", "+", "-", "*", "/", "%", "^", "(", ")", ",", ";", "=", "<", ">", "!", "?", ":"];

fn lex(src: &str) -> Result<Vec<(Tok, usize)>, Error> {
    let b = src.as_bytes();
    let (mut i, mut line, mut out) = (0, 1, Vec::new());
    while i < b.len() {
        let c = b[i];
        if c == b'\n' {
            line += 1;
            i += 1;
        } else if c.is_ascii_whitespace() {
            i += 1;
        } else if c == b'/' && b.get(i + 1) == Some(&b'/') {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if c.is_ascii_digit() || (c == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit)) {
            let s = i;
            while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
                i += 1;
            }
            if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
                i += 1;
                if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
                    i += 1;
                }
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
            }
            match src[s..i].parse::<f32>() {
                Ok(v) if v.is_finite() => out.push((Tok::Num(v), line)),
                _ => return err(line, format!("{:?} is not a number", &src[s..i])),
            }
        } else if c == b'#' {
            let h = src.get(i + 1..i + 7).unwrap_or("");
            if h.len() != 6 || !h.bytes().all(|x| x.is_ascii_hexdigit()) {
                return err(line, "colours are written #rrggbb");
            }
            let v = |k: usize| u8::from_str_radix(&h[k..k + 2], 16).unwrap_or(0) as f32 / 255.0;
            out.push((Tok::Hex([v(0), v(2), v(4)]), line));
            i += 7;
        } else if c.is_ascii_alphabetic() || c == b'_' {
            let s = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            out.push((Tok::Ident(src[s..i].to_string()), line));
        } else if let Some(s) = SYMS.iter().find(|s| src[i..].starts_with(**s)) {
            out.push((Tok::Sym(s), line));
            i += s.len();
        } else {
            return err(line, format!("unexpected character {:?}", src[i..].chars().next().unwrap_or(' ')));
        }
    }
    Ok(out)
}

// ---- AST ----------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ty {
    Num,
    Col,
    Pal,
}

impl Ty {
    fn name(self) -> &'static str {
        match self {
            Ty::Num => "number",
            Ty::Col => "colour",
            Ty::Pal => "palette",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bin {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Lt,
    Gt,
    Le,
    Ge,
    Eq,
    Ne,
    And,
    Or,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Func {
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Atan2,
    Abs,
    Sign,
    Floor,
    Ceil,
    Fract,
    Round,
    Sqrt,
    Pow,
    Exp,
    Log,
    Min,
    Max,
    Clamp,
    Mix,
    Step,
    Smoothstep,
    Mod,
    Hash,
    Noise,
    Wave,
    Tri,
    Dist,
    Hsv,
    Rgb,
    Gray,
    Luma,
    Red,
    Green,
    Blue,
    Sample,
}

/// Name, function, argument count.
const FUNCS: &[(&str, Func, usize)] = &[
    ("sin", Func::Sin, 1),
    ("cos", Func::Cos, 1),
    ("tan", Func::Tan, 1),
    ("asin", Func::Asin, 1),
    ("acos", Func::Acos, 1),
    ("atan", Func::Atan, 1),
    ("atan2", Func::Atan2, 2),
    ("abs", Func::Abs, 1),
    ("sign", Func::Sign, 1),
    ("floor", Func::Floor, 1),
    ("ceil", Func::Ceil, 1),
    ("fract", Func::Fract, 1),
    ("round", Func::Round, 1),
    ("sqrt", Func::Sqrt, 1),
    ("pow", Func::Pow, 2),
    ("exp", Func::Exp, 1),
    ("log", Func::Log, 1),
    ("min", Func::Min, 2),
    ("max", Func::Max, 2),
    ("clamp", Func::Clamp, 3),
    ("mix", Func::Mix, 3),
    ("step", Func::Step, 2),
    ("smoothstep", Func::Smoothstep, 3),
    ("mod", Func::Mod, 2),
    ("hash", Func::Hash, 2),
    ("noise", Func::Noise, 2),
    ("wave", Func::Wave, 1),
    ("tri", Func::Tri, 1),
    ("dist", Func::Dist, 4),
    ("hsv", Func::Hsv, 3),
    ("rgb", Func::Rgb, 3),
    ("gray", Func::Gray, 1),
    ("luma", Func::Luma, 1),
    ("red", Func::Red, 1),
    ("green", Func::Green, 1),
    ("blue", Func::Blue, 1),
    ("sample", Func::Sample, 2),
];

/// Every built-in function name (for documentation and the prompt library).
pub fn function_names() -> impl Iterator<Item = &'static str> {
    FUNCS.iter().map(|f| f.0)
}

#[derive(Debug, Clone)]
enum Node {
    Num(f32),
    Col([f32; 3]),
    Input(usize),
    Local(usize),
    Pal(usize),
    Neg(Box<Node>),
    Not(Box<Node>),
    Bin(Bin, Box<Node>, Box<Node>),
    If(Box<Node>, Box<Node>, Box<Node>),
    Call(Func, Vec<Node>),
}

/// A compiled effect.
#[derive(Debug, Clone)]
pub struct Program {
    lets: Vec<Node>,
    color: Node,
    alpha: Option<Node>,
    palettes: Vec<Vec<[f32; 3]>>,
    /// Which permitted inputs the program reads.
    pub uses_keys: bool,
    pub uses_audio: bool,
    pub uses_time: bool,
}

struct Parser<'a> {
    toks: &'a [(Tok, usize)],
    pos: usize,
    nodes: usize,
    depth: usize,
    scope: Vec<(String, Ty)>,
    params: &'a BTreeMap<String, Param>,
    palettes: Vec<Vec<[f32; 3]>>,
    pal_names: Vec<String>,
    used: [bool; 15],
}

const CONSTS: &[(&str, f32)] = &[("pi", std::f32::consts::PI), ("tau", std::f32::consts::TAU)];

fn is_reserved(n: &str) -> bool {
    n == "let" || n == "color" || n == "alpha" || INPUTS.contains(&n) || CONSTS.iter().any(|c| c.0 == n) || FUNCS.iter().any(|f| f.0 == n)
}

impl Parser<'_> {
    fn line(&self) -> usize {
        self.toks.get(self.pos).or(self.toks.last()).map(|t| t.1).unwrap_or(0)
    }
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos).map(|t| &t.0)
    }
    fn eat(&mut self, s: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Sym(x)) if *x == s) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, s: &str) -> Result<(), Error> {
        if self.eat(s) { Ok(()) } else { err(self.line(), format!("expected {s:?}")) }
    }
    fn node(&mut self, n: Node) -> Result<Node, Error> {
        self.nodes += 1;
        if self.nodes > LIMITS.nodes {
            return err(self.line(), format!("the effect is too long (more than {} operations)", LIMITS.nodes));
        }
        Ok(n)
    }

    fn expr(&mut self) -> Result<(Node, Ty), Error> {
        self.depth += 1;
        if self.depth > LIMITS.depth {
            return err(self.line(), "expression nested too deeply");
        }
        let r = self.ternary();
        self.depth -= 1;
        r
    }

    fn ternary(&mut self) -> Result<(Node, Ty), Error> {
        let (c, ct) = self.binary(0)?;
        if !self.eat("?") {
            return Ok((c, ct));
        }
        if ct != Ty::Num {
            return err(self.line(), "the condition before ? must be a number");
        }
        let (a, at) = self.expr()?;
        self.expect(":")?;
        let (b, bt) = self.expr()?;
        if at != bt || at == Ty::Pal {
            return err(self.line(), format!("both sides of ?: must have the same type (got {} and {})", at.name(), bt.name()));
        }
        Ok((self.node(Node::If(Box::new(c), Box::new(a), Box::new(b)))?, at))
    }

    fn binary(&mut self, min: u8) -> Result<(Node, Ty), Error> {
        let (mut l, mut lt) = self.unary()?;
        loop {
            let Some(Tok::Sym(s)) = self.peek() else { break };
            let (op, prec) = match *s {
                "||" => (Bin::Or, 1),
                "&&" => (Bin::And, 2),
                "==" => (Bin::Eq, 3),
                "!=" => (Bin::Ne, 3),
                "<" => (Bin::Lt, 4),
                ">" => (Bin::Gt, 4),
                "<=" => (Bin::Le, 4),
                ">=" => (Bin::Ge, 4),
                "+" => (Bin::Add, 5),
                "-" => (Bin::Sub, 5),
                "*" => (Bin::Mul, 6),
                "/" => (Bin::Div, 6),
                "%" => (Bin::Mod, 6),
                "^" => (Bin::Pow, 8),
                _ => break,
            };
            if prec < min {
                break;
            }
            self.pos += 1;
            // ^ is right-associative; the rest left.
            let (r, rt) = if op == Bin::Pow { self.binary(prec)? } else { self.binary(prec + 1)? };
            let t = match (op, lt, rt) {
                (_, Ty::Pal, _) | (_, _, Ty::Pal) => return err(self.line(), "palettes can only be read with sample(palette, position)"),
                (Bin::Add | Bin::Sub | Bin::Mul | Bin::Div, Ty::Col, _) | (Bin::Add | Bin::Sub | Bin::Mul, Ty::Num, Ty::Col) => Ty::Col,
                (Bin::Div, Ty::Num, Ty::Col) => return err(self.line(), "a number cannot be divided by a colour"),
                (_, Ty::Num, Ty::Num) => Ty::Num,
                _ => return err(self.line(), "%, ^, comparisons and logic work on numbers only"),
            };
            l = self.node(Node::Bin(op, Box::new(l), Box::new(r)))?;
            lt = t;
        }
        Ok((l, lt))
    }

    fn unary(&mut self) -> Result<(Node, Ty), Error> {
        if self.eat("-") {
            let (n, t) = self.unary()?;
            if t == Ty::Pal {
                return err(self.line(), "a palette cannot be negated");
            }
            return Ok((self.node(Node::Neg(Box::new(n)))?, t));
        }
        if self.eat("!") {
            let (n, t) = self.unary()?;
            if t != Ty::Num {
                return err(self.line(), "! works on numbers only");
            }
            return Ok((self.node(Node::Not(Box::new(n)))?, Ty::Num));
        }
        if self.eat("+") {
            return self.unary();
        }
        self.primary()
    }

    fn primary(&mut self) -> Result<(Node, Ty), Error> {
        let line = self.line();
        let Some(tok) = self.peek().cloned() else { return err(line, "unexpected end of the effect") };
        self.pos += 1;
        match tok {
            Tok::Num(v) => Ok((self.node(Node::Num(v))?, Ty::Num)),
            Tok::Hex(c) => Ok((self.node(Node::Col(c))?, Ty::Col)),
            Tok::Sym("(") => {
                let r = self.expr()?;
                self.expect(")")?;
                Ok(r)
            }
            Tok::Ident(name) => {
                if self.eat("(") {
                    return self.call(&name, line);
                }
                if let Some(k) = self.scope.iter().rposition(|(n, _)| *n == name) {
                    let t = self.scope[k].1;
                    return Ok((self.node(Node::Local(k))?, t));
                }
                if let Some(k) = INPUTS.iter().position(|n| *n == name) {
                    self.used[k] = true;
                    return Ok((self.node(Node::Input(k))?, Ty::Num));
                }
                if let Some(c) = CONSTS.iter().find(|c| c.0 == name) {
                    return Ok((self.node(Node::Num(c.1))?, Ty::Num));
                }
                match self.params.get(&name) {
                    Some(Param::Num(v)) => Ok((self.node(Node::Num(*v))?, Ty::Num)),
                    Some(Param::Color(c)) => Ok((self.node(Node::Col(*c))?, Ty::Col)),
                    Some(Param::Palette(p)) => {
                        let k = match self.pal_names.iter().position(|n| *n == name) {
                            Some(k) => k,
                            None => {
                                self.pal_names.push(name.clone());
                                self.palettes.push(p.clone());
                                self.palettes.len() - 1
                            }
                        };
                        Ok((self.node(Node::Pal(k))?, Ty::Pal))
                    }
                    None => err(line, format!("unknown name {name:?} (not an input, parameter or earlier let)")),
                }
            }
            Tok::Sym(s) => err(line, format!("unexpected {s:?}")),
        }
    }

    fn call(&mut self, name: &str, line: usize) -> Result<(Node, Ty), Error> {
        let Some(&(_, f, arity)) = FUNCS.iter().find(|x| x.0 == name) else { return err(line, format!("unknown function {name}()")) };
        let mut args = Vec::new();
        let mut tys = Vec::new();
        if !self.eat(")") {
            loop {
                let (n, t) = self.expr()?;
                args.push(n);
                tys.push(t);
                if self.eat(")") {
                    break;
                }
                self.expect(",")?;
            }
        }
        if args.len() != arity {
            return err(line, format!("{name}() takes {arity} argument(s), got {}", args.len()));
        }
        let num = |i: usize| tys[i] == Ty::Num;
        let ty = match f {
            Func::Hsv | Func::Rgb => {
                if !(0..3).all(num) {
                    return err(line, format!("{name}() takes numbers"));
                }
                Ty::Col
            }
            Func::Gray => {
                if !num(0) {
                    return err(line, "gray() takes a number");
                }
                Ty::Col
            }
            Func::Luma | Func::Red | Func::Green | Func::Blue => {
                if tys[0] != Ty::Col {
                    return err(line, format!("{name}() takes a colour"));
                }
                Ty::Num
            }
            Func::Sample => {
                if tys[0] != Ty::Pal || !num(1) {
                    return err(line, "sample() takes a palette parameter and a number");
                }
                Ty::Col
            }
            Func::Mix => {
                if tys[0] != tys[1] || tys[0] == Ty::Pal || !num(2) {
                    return err(line, "mix(a, b, amount): a and b both numbers or both colours, amount a number");
                }
                tys[0]
            }
            Func::Min | Func::Max | Func::Clamp => {
                if tys.contains(&Ty::Pal) || tys[1..].iter().any(|t| *t != Ty::Num) {
                    return err(line, format!("{name}() takes numbers (the first may be a colour)"));
                }
                tys[0]
            }
            _ => {
                if !(0..arity).all(num) {
                    return err(line, format!("{name}() takes numbers"));
                }
                Ty::Num
            }
        };
        Ok((self.node(Node::Call(f, args))?, ty))
    }
}

/// Compiles an effect with its current parameter values. Parameter names must not shadow inputs,
/// constants or functions.
pub fn compile(src: &str, params: &BTreeMap<String, Param>) -> Result<Program, Error> {
    if src.len() > LIMITS.source_chars {
        return err(0, format!("the effect is longer than {} characters", LIMITS.source_chars));
    }
    if params.len() > LIMITS.params {
        return err(0, format!("more than {} parameters", LIMITS.params));
    }
    for (k, v) in params {
        if is_reserved(k) || !k.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) || !k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return err(0, format!("parameter name {k:?} is not allowed (letters, digits and _; not an input or function name)"));
        }
        let bad = match v {
            Param::Num(n) => !n.is_finite(),
            Param::Color(c) => c.iter().any(|x| !x.is_finite()),
            Param::Palette(p) => p.is_empty() || p.len() > LIMITS.palette_colors,
        };
        if bad {
            return err(0, format!("parameter {k} has an invalid value (palettes take 1 to {} colours)", LIMITS.palette_colors));
        }
    }
    let toks = lex(src)?;
    let mut p = Parser { toks: &toks, pos: 0, nodes: 0, depth: 0, scope: Vec::new(), params, palettes: Vec::new(), pal_names: Vec::new(), used: [false; 15] };
    let (mut lets, mut color, mut alpha) = (Vec::new(), None, None);
    while p.pos < toks.len() {
        if p.eat(";") {
            continue;
        }
        let line = p.line();
        match p.peek().cloned() {
            Some(Tok::Ident(k)) if k == "let" => {
                p.pos += 1;
                let Some(Tok::Ident(name)) = p.peek().cloned() else { return err(line, "let needs a name") };
                p.pos += 1;
                if is_reserved(&name) || params.contains_key(&name) {
                    return err(line, format!("{name:?} is already an input, function or parameter"));
                }
                p.expect("=")?;
                let (n, t) = p.expr()?;
                if t == Ty::Pal {
                    return err(line, "a let cannot hold a palette");
                }
                lets.push(n);
                p.scope.push((name, t));
                if lets.len() > LIMITS.lets {
                    return err(line, format!("more than {} lets", LIMITS.lets));
                }
            }
            Some(Tok::Ident(k)) if k == "color" || k == "alpha" => {
                p.pos += 1;
                p.expect("=")?;
                let (n, t) = p.expr()?;
                if k == "color" {
                    if color.is_some() {
                        return err(line, "color is set twice");
                    }
                    if t == Ty::Pal {
                        return err(line, "color must be a colour or a number");
                    }
                    // A number is a grey level.
                    color = Some(if t == Ty::Num { Node::Call(Func::Gray, vec![n]) } else { n });
                } else {
                    if alpha.is_some() {
                        return err(line, "alpha is set twice");
                    }
                    if t != Ty::Num {
                        return err(line, "alpha must be a number from 0 to 1");
                    }
                    alpha = Some(n);
                }
            }
            _ => return err(line, "each statement is `let name = …;`, `color = …;` or `alpha = …;`"),
        }
        if p.pos < toks.len() {
            p.expect(";")?;
        }
    }
    let Some(color) = color else { return err(0, "the effect never sets color") };
    let u = p.used;
    Ok(Program { lets, color, alpha, palettes: p.palettes, uses_keys: u[10] || u[11] || u[12] || u[13], uses_audio: u[14], uses_time: u[5] })
}

// ---- evaluation ---------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
enum V {
    N(f32),
    C([f32; 3]),
}

impl V {
    fn n(self) -> f32 {
        match self {
            V::N(v) => v,
            V::C(c) => c[0],
        }
    }
    fn c(self) -> [f32; 3] {
        match self {
            V::N(v) => [v, v, v],
            V::C(c) => c,
        }
    }
}

/// Stable pseudo-random 0..1 for two integers (the same as the engine's built-in effects).
pub fn hash_u32(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B) ^ 0xC2B2_AE35;
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    (x as f32) / (u32::MAX as f32)
}

fn lattice(v: f32) -> u32 {
    (v.floor() as i64 as i32) as u32
}

/// Smooth value noise, 0..1.
pub fn noise(x: f32, y: f32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (ix, iy) = (lattice(x0), lattice(y0));
    let h = |a: u32, b: u32| hash_u32(a, b);
    let a = h(ix, iy) + (h(ix.wrapping_add(1), iy) - h(ix, iy)) * sx;
    let b = h(ix, iy.wrapping_add(1)) + (h(ix.wrapping_add(1), iy.wrapping_add(1)) - h(ix, iy.wrapping_add(1))) * sx;
    a + (b - a) * sy
}

/// Hue 0..1 (wraps), saturation and value 0..1 → RGB 0..1.
pub fn hsv(h: f32, s: f32, v: f32) -> [f32; 3] {
    let h = (h - h.floor()) * 6.0;
    let (s, v) = (s.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
    let c = v * s;
    let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [r + m, g + m, b + m]
}

fn fmod(a: f32, b: f32) -> f32 {
    if b == 0.0 { 0.0 } else { a - b * (a / b).floor() }
}

fn zip(a: V, b: V, f: impl Fn(f32, f32) -> f32) -> V {
    match (a, b) {
        (V::N(x), V::N(y)) => V::N(f(x, y)),
        _ => {
            let (x, y) = (a.c(), b.c());
            V::C([f(x[0], y[0]), f(x[1], y[1]), f(x[2], y[2])])
        }
    }
}

fn map(a: V, f: impl Fn(f32) -> f32) -> V {
    match a {
        V::N(x) => V::N(f(x)),
        V::C(c) => V::C([f(c[0]), f(c[1]), f(c[2])]),
    }
}

fn truth(b: bool) -> f32 {
    if b { 1.0 } else { 0.0 }
}

impl Program {
    fn eval(&self, n: &Node, inp: &Inputs, locals: &[V]) -> V {
        match n {
            Node::Num(v) => V::N(*v),
            Node::Col(c) => V::C(*c),
            Node::Input(k) => V::N(inp.get(*k)),
            Node::Local(k) => locals[*k],
            Node::Pal(_) => V::N(0.0),
            Node::Neg(a) => map(self.eval(a, inp, locals), |x| -x),
            Node::Not(a) => V::N(truth(self.eval(a, inp, locals).n() == 0.0)),
            Node::If(c, a, b) => {
                if self.eval(c, inp, locals).n() != 0.0 { self.eval(a, inp, locals) } else { self.eval(b, inp, locals) }
            }
            Node::Bin(op, a, b) => {
                let (x, y) = (self.eval(a, inp, locals), self.eval(b, inp, locals));
                match op {
                    Bin::Add => zip(x, y, |a, b| a + b),
                    Bin::Sub => zip(x, y, |a, b| a - b),
                    Bin::Mul => zip(x, y, |a, b| a * b),
                    Bin::Div => zip(x, y, |a, b| if b == 0.0 { 0.0 } else { a / b }),
                    Bin::Mod => zip(x, y, fmod),
                    Bin::Pow => zip(x, y, f32::powf),
                    Bin::Lt => V::N(truth(x.n() < y.n())),
                    Bin::Gt => V::N(truth(x.n() > y.n())),
                    Bin::Le => V::N(truth(x.n() <= y.n())),
                    Bin::Ge => V::N(truth(x.n() >= y.n())),
                    Bin::Eq => V::N(truth(x.n() == y.n())),
                    Bin::Ne => V::N(truth(x.n() != y.n())),
                    Bin::And => V::N(truth(x.n() != 0.0 && y.n() != 0.0)),
                    Bin::Or => V::N(truth(x.n() != 0.0 || y.n() != 0.0)),
                }
            }
            Node::Call(f, args) => {
                if *f == Func::Sample {
                    let Node::Pal(k) = &args[0] else { return V::C([0.0; 3]) };
                    return V::C(sample(&self.palettes[*k], self.eval(&args[1], inp, locals).n()));
                }
                let a = |i: usize| self.eval(&args[i], inp, locals);
                match f {
                    Func::Sin => V::N(a(0).n().sin()),
                    Func::Cos => V::N(a(0).n().cos()),
                    Func::Tan => V::N(a(0).n().tan()),
                    Func::Asin => V::N(a(0).n().clamp(-1.0, 1.0).asin()),
                    Func::Acos => V::N(a(0).n().clamp(-1.0, 1.0).acos()),
                    Func::Atan => V::N(a(0).n().atan()),
                    Func::Atan2 => V::N(a(0).n().atan2(a(1).n())),
                    Func::Abs => V::N(a(0).n().abs()),
                    Func::Sign => V::N({
                        let v = a(0).n();
                        if v > 0.0 { 1.0 } else if v < 0.0 { -1.0 } else { 0.0 }
                    }),
                    Func::Floor => V::N(a(0).n().floor()),
                    Func::Ceil => V::N(a(0).n().ceil()),
                    Func::Fract => V::N({
                        let v = a(0).n();
                        v - v.floor()
                    }),
                    Func::Round => V::N((a(0).n() + 0.5).floor()),
                    Func::Sqrt => V::N(a(0).n().max(0.0).sqrt()),
                    Func::Pow => V::N(a(0).n().powf(a(1).n())),
                    Func::Exp => V::N(a(0).n().min(80.0).exp()),
                    Func::Log => V::N({
                        let v = a(0).n();
                        if v > 0.0 { v.ln() } else { 0.0 }
                    }),
                    Func::Min => map(a(0), |x| x.min(a(1).n())),
                    Func::Max => map(a(0), |x| x.max(a(1).n())),
                    Func::Clamp => {
                        let (lo, hi) = (a(1).n(), a(2).n());
                        map(a(0), |x| x.max(lo).min(hi))
                    }
                    Func::Mix => {
                        let k = a(2).n();
                        zip(a(0), a(1), |x, y| x + (y - x) * k)
                    }
                    Func::Step => V::N(truth(a(1).n() >= a(0).n())),
                    Func::Smoothstep => V::N({
                        let (e0, e1, x) = (a(0).n(), a(1).n(), a(2).n());
                        let k = if e1 == e0 { truth(x >= e1) } else { ((x - e0) / (e1 - e0)).clamp(0.0, 1.0) };
                        k * k * (3.0 - 2.0 * k)
                    }),
                    Func::Mod => V::N(fmod(a(0).n(), a(1).n())),
                    Func::Hash => V::N(hash_u32(lattice(a(0).n()), lattice(a(1).n()))),
                    Func::Noise => V::N(noise(a(0).n(), a(1).n())),
                    Func::Wave => V::N(0.5 + 0.5 * (a(0).n() * std::f32::consts::TAU).sin()),
                    Func::Tri => V::N({
                        let v = a(0).n();
                        1.0 - (2.0 * (v - v.floor()) - 1.0).abs()
                    }),
                    Func::Dist => V::N({
                        let (dx, dy) = ((a(0).n() - a(2).n()) * inp.aspect.max(0.01), a(1).n() - a(3).n());
                        (dx * dx + dy * dy).sqrt()
                    }),
                    Func::Hsv => V::C(hsv(a(0).n(), a(1).n(), a(2).n())),
                    Func::Rgb => V::C([a(0).n(), a(1).n(), a(2).n()]),
                    Func::Gray => {
                        let v = a(0).n();
                        V::C([v, v, v])
                    }
                    Func::Luma => V::N({
                        let c = a(0).c();
                        0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
                    }),
                    Func::Red => V::N(a(0).c()[0]),
                    Func::Green => V::N(a(0).c()[1]),
                    Func::Blue => V::N(a(0).c()[2]),
                    Func::Sample => unreachable!(),
                }
            }
        }
    }

    /// Colour (0..1 per channel) and coverage of one LED. Never NaN, never outside 0..1.
    pub fn run(&self, inp: &Inputs) -> ([f32; 3], f32) {
        let mut locals = Vec::with_capacity(self.lets.len());
        for l in &self.lets {
            let v = self.eval(l, inp, &locals);
            locals.push(v);
        }
        let clean = |v: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
        let c = self.eval(&self.color, inp, &locals).c();
        let a = self.alpha.as_ref().map(|n| self.eval(n, inp, &locals).n()).unwrap_or(1.0);
        ([clean(c[0]), clean(c[1]), clean(c[2])], clean(a))
    }
}

/// Colour at `pos` along a palette (wraps around, blending between neighbours).
pub fn sample(p: &[[f32; 3]], pos: f32) -> [f32; 3] {
    match p.len() {
        0 => [0.0; 3],
        1 => p[0],
        n => {
            let f = (pos - pos.floor()) * n as f32;
            let i = (f.floor() as usize).min(n - 1);
            let (a, b, k) = (p[i], p[(i + 1) % n], f - f.floor());
            [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
        }
    }
}

#[cfg(test)]
mod tests;
