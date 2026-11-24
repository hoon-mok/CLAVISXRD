// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 Woojin Go, Junghoon Mok and Yongwon Seo
// The list of readable globals is GSAS-II 5.10.3 `GSASIIfiles._GPX_SAFE_GLOBALS` (UChicago Argonne,
// LLC, see NOTICE).

//! Reader for Python pickles of protocols 0 to 2 as data. Nothing is called: a global outside
//! [`SAFE_GLOBALS`] is an error, and the few that are listed only rebuild numpy values or stay inert.

use std::collections::HashMap;

use crate::io::bytes;

/// Modules and names that may appear in a pickle.
pub const SAFE_GLOBALS: [(&str, &[&str]); 11] = [
    ("numpy.core.multiarray", &["_reconstruct", "scalar"]),
    ("numpy._core.multiarray", &["_reconstruct", "scalar"]),
    (
        "numpy",
        &[
            "ndarray", "dtype", "float16", "float32", "float64", "float128", "longdouble", "int8", "int16", "int32", "int64",
            "intc", "intp", "longlong", "uint8", "uint16", "uint32", "uint64", "uintc", "uintp", "ulonglong", "bool_",
            "complex64", "complex128", "complex256", "str_", "bytes_", "void", "datetime64", "timedelta64",
        ],
    ),
    ("_codecs", &["encode"]),
    ("numpy.ma", &["MaskedArray"]),
    ("numpy.ma.core", &["_mareconstruct", "MaskedArray", "MaskedConstant"]),
    ("GSASII.GSASIIobj", &["G2VarObj", "ExpressionObj"]),
    ("GSASIIobj", &["G2VarObj", "ExpressionObj"]),
    ("copy_reg", &["_reconstructor"]),
    ("__builtin__", &["object", "bytes", "xrange"]),
    ("wx._core", &["Point"]),
];

/// Most objects one pickle may hold.
const MAX_OBJECTS: usize = 8_000_000;
/// Most arguments of a call, dimensions of an array, and bytes of a text scalar. Objects are shared by
/// reference, so nothing larger is ever copied.
const MAX_SMALL: usize = 64;
const MAX_SCALAR: usize = 4096;

type Id = usize;

#[derive(Debug, Clone)]
enum Obj {
    None,
    Bool(bool),
    Int(i128),
    Float(f64),
    Str(String),
    Bytes(Vec<u8>),
    List(Vec<Id>),
    Tuple(Vec<Id>),
    Dict(Vec<(Id, Id)>),
    Global(&'static str, &'static str),
    /// An object of an allowed class, with its state.
    Instance(&'static str, Option<Id>),
    Dtype(Dtype),
    /// A numpy array; `data` holds its bytes, or a list for an object array.
    Array(Option<Array>),
}

#[derive(Debug, Clone, Copy)]
struct Dtype {
    /// numpy kind: f, i, u, b, ...
    kind: u8,
    size: usize,
    big_endian: bool,
}

#[derive(Debug, Clone)]
struct Array {
    shape: Vec<usize>,
    dtype: Dtype,
    fortran: bool,
    data: Id,
}

impl Dtype {
    fn parse(code: &str) -> Result<Self, String> {
        let bad = || format!("numpy dtype {code:?} not understood");
        let (big_endian, rest) = match code.as_bytes().first() {
            Some(b'>') => (true, &code[1..]),
            Some(b'<' | b'|' | b'=') => (false, &code[1..]),
            _ => (false, code),
        };
        let kind = *rest.as_bytes().first().ok_or_else(bad)?;
        if !kind.is_ascii() {
            return Err(bad());
        }
        let size = match &rest[1..] {
            "" => 0,
            n => n.parse().map_err(|_| bad())?,
        };
        Ok(Dtype { kind, size, big_endian })
    }

    /// One element, when it is a number this crate reads.
    fn number(&self, raw: &[u8]) -> Option<Obj> {
        let mut b = [0u8; 8];
        if raw.len() != self.size || self.size > 8 || self.size == 0 {
            return None;
        }
        for (k, v) in raw.iter().enumerate() {
            b[if self.big_endian { self.size - 1 - k } else { k }] = *v;
        }
        let u = u64::from_le_bytes(b);
        let shift = 64 - 8 * self.size;
        Some(match (self.kind, self.size) {
            (b'f', 8) => Obj::Float(f64::from_le_bytes(b)),
            (b'f', 4) => Obj::Float(f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64),
            (b'i', 1 | 2 | 4 | 8) => Obj::Int((((u << shift) as i64) >> shift) as i128),
            (b'u', 1 | 2 | 4 | 8) => Obj::Int(u as i128),
            (b'b', 1) => Obj::Bool(u != 0),
            _ => return None,
        })
    }
}

fn latin1(raw: &[u8]) -> String {
    raw.iter().map(|&b| b as char).collect()
}

/// A decoded pickle.
#[derive(Debug)]
pub struct Pickle {
    objs: Vec<Obj>,
    root: Id,
}

struct Machine<'a> {
    data: &'a [u8],
    at: usize,
    objs: Vec<Obj>,
    stack: Vec<Id>,
    marks: Vec<usize>,
    memo: HashMap<u64, Id>,
    /// Encoded form of a text object, made once.
    encoded: HashMap<Id, Id>,
}

impl<'a> Machine<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let s = bytes(self.data, self.at, n, "pickle")?;
        self.at += n;
        Ok(s)
    }

    fn le(&mut self, n: usize) -> Result<u64, String> {
        Ok(self.take(n)?.iter().rev().fold(0, |v, &b| v << 8 | b as u64))
    }

    fn line(&mut self) -> Result<&'a [u8], String> {
        let rest = &self.data[self.at..];
        let n = rest.iter().position(|&b| b == b'\n').ok_or("pickle truncated: line without end")?;
        self.at += n + 1;
        Ok(&rest[..n])
    }

    fn text(&mut self) -> Result<&'a str, String> {
        std::str::from_utf8(self.line()?).map_err(|_| "pickle: line is not text".to_string())
    }

    fn alloc(&mut self, o: Obj) -> Result<Id, String> {
        if self.objs.len() >= MAX_OBJECTS {
            return Err(format!("pickle holds more than {MAX_OBJECTS} objects"));
        }
        self.objs.push(o);
        Ok(self.objs.len() - 1)
    }

    fn push(&mut self, o: Obj) -> Result<(), String> {
        let id = self.alloc(o)?;
        self.stack.push(id);
        Ok(())
    }

    /// Objects below the last mark belong to an outer container.
    fn pop(&mut self) -> Result<Id, String> {
        if self.stack.len() <= self.marks.last().copied().unwrap_or(0) {
            return Err("pickle: stack underflow".into());
        }
        Ok(self.stack.pop().expect("length checked"))
    }

    fn top(&self) -> Result<Id, String> {
        if self.stack.len() <= self.marks.last().copied().unwrap_or(0) {
            return Err("pickle: stack underflow".into());
        }
        Ok(*self.stack.last().expect("length checked"))
    }

    fn pop_mark(&mut self) -> Result<Vec<Id>, String> {
        let m = self.marks.pop().ok_or("pickle: no mark")?;
        Ok(self.stack.split_off(m))
    }

    fn global(&mut self, module: &str, name: &str) -> Result<Obj, String> {
        SAFE_GLOBALS
            .iter()
            .find(|(m, _)| *m == module)
            .and_then(|(m, names)| names.iter().find(|n| **n == name).map(|n| Obj::Global(m, n)))
            .ok_or_else(|| format!("pickle global not allowed: {module}.{name}"))
    }

    fn pairs(items: Vec<Id>) -> Result<Vec<(Id, Id)>, String> {
        if !items.len().is_multiple_of(2) {
            return Err("pickle: dictionary key without a value".into());
        }
        Ok(items.chunks(2).map(|c| (c[0], c[1])).collect())
    }

    fn append(&mut self, list: Id, items: Vec<Id>) -> Result<(), String> {
        match &mut self.objs[list] {
            Obj::List(v) => v.extend(items),
            _ => return Err("pickle: append to something other than a list".into()),
        }
        Ok(())
    }

    fn set_items(&mut self, dict: Id, items: Vec<Id>) -> Result<(), String> {
        let new = Self::pairs(items)?;
        match &mut self.objs[dict] {
            Obj::Dict(v) => v.extend(new),
            _ => return Err("pickle: item set on something other than a dictionary".into()),
        }
        Ok(())
    }

    fn tuple(&self, id: Id) -> Result<&[Id], String> {
        match &self.objs[id] {
            Obj::Tuple(v) => Ok(v),
            _ => Err("pickle: arguments are not a tuple".into()),
        }
    }

    fn str(&self, id: Id) -> Result<&str, String> {
        match &self.objs[id] {
            Obj::Str(s) => Ok(s),
            _ => Err("pickle: text expected".into()),
        }
    }

    /// The bytes object of a latin-1 text (or of bytes).
    fn encode(&mut self, id: Id) -> Result<Id, String> {
        if let Some(&b) = self.encoded.get(&id) {
            return Ok(b);
        }
        let raw = match &self.objs[id] {
            Obj::Bytes(_) => return Ok(id),
            Obj::Str(s) => s
                .chars()
                .map(|c| u8::try_from(c as u32))
                .collect::<Result<Vec<u8>, _>>()
                .map_err(|_| "pickle: bytes outside latin-1")?,
            _ => return Err("pickle: bytes expected".into()),
        };
        let b = self.alloc(Obj::Bytes(raw))?;
        self.encoded.insert(id, b);
        Ok(b)
    }

    /// What an allowed global makes of its arguments.
    fn reduce(&mut self, callable: Id, args: Id) -> Result<Id, String> {
        let Obj::Global(module, name) = self.objs[callable] else {
            return Err("pickle: call of something other than an allowed global".into());
        };
        let args = self.tuple(args)?;
        if args.len() > MAX_SMALL {
            return Err(format!("pickle: {module}.{name} with {} arguments", args.len()));
        }
        let args = args.to_vec();
        let arg = |k: usize| args.get(k).copied().ok_or_else(|| format!("pickle: {module}.{name} without argument {}", k + 1));
        let made = match (module, name) {
            ("_codecs", "encode") => {
                let codec = self.str(arg(1)?)?;
                if codec != "latin1" && codec != "latin-1" {
                    return Err(format!("pickle: encoding {codec:?} not supported"));
                }
                return self.encode(arg(0)?);
            }
            ("numpy.core.multiarray" | "numpy._core.multiarray", "_reconstruct") | ("numpy.ma.core", "_mareconstruct") => {
                Obj::Array(None)
            }
            ("numpy", "dtype") => Obj::Dtype(Dtype::parse(self.str(arg(0)?)?)?),
            ("numpy.core.multiarray" | "numpy._core.multiarray", "scalar") => {
                let Obj::Dtype(dt) = self.objs[arg(0)?] else {
                    return Err("pickle: numpy scalar without a dtype".into());
                };
                if dt.kind == b'O' {
                    return arg(1);
                }
                let raw = self.encode(arg(1)?)?;
                let Obj::Bytes(raw) = &self.objs[raw] else { unreachable!("encode gives bytes") };
                if raw.len() > MAX_SCALAR {
                    return Err(format!("pickle: numpy scalar of {} bytes", raw.len()));
                }
                match dt.kind {
                    b'S' => Obj::Str(latin1(raw)),
                    b'U' => Obj::Str(
                        raw.chunks_exact(4)
                            .map(|c| {
                                let c = [c[0], c[1], c[2], c[3]];
                                let u = if dt.big_endian { u32::from_be_bytes(c) } else { u32::from_le_bytes(c) };
                                char::from_u32(u).unwrap_or(char::REPLACEMENT_CHARACTER)
                            })
                            .collect(),
                    ),
                    _ => dt.number(raw).unwrap_or(Obj::Instance("numpy.scalar", None)),
                }
            }
            ("__builtin__", "bytes") if args.is_empty() => Obj::Bytes(Vec::new()),
            ("copy_reg", "_reconstructor") => match self.objs[arg(0)?] {
                Obj::Global(_, class) => Obj::Instance(class, None),
                _ => return Err("pickle: copy_reg._reconstructor of something other than an allowed class".into()),
            },
            _ => Obj::Instance(name, None),
        };
        self.alloc(made)
    }

    fn build(&mut self, target: Id, state: Id) -> Result<(), String> {
        let made = match self.objs[target] {
            Obj::Instance(class, _) => Obj::Instance(class, Some(state)),
            Obj::Dtype(dt) => {
                let order = *self.tuple(state)?.get(1).ok_or("pickle: numpy dtype without a byte order")?;
                Obj::Dtype(Dtype { big_endian: self.str(order)? == ">", ..dt })
            }
            Obj::Array(_) => Obj::Array(Some(self.array(state)?)),
            _ => return Err("pickle: state set on an object that takes none".into()),
        };
        self.objs[target] = made;
        Ok(())
    }

    /// `(version, shape, dtype, fortran, data, ...)` of `ndarray.__setstate__` and of masked arrays, whose
    /// mask is left out.
    fn array(&mut self, state: Id) -> Result<Array, String> {
        let bad = || "pickle: numpy array state not understood".to_string();
        let &[_, shape, dtype, fortran, data, ..] = self.tuple(state)? else { return Err(bad()) };
        let shape = self.tuple(shape)?;
        if shape.len() > MAX_SMALL {
            return Err(bad());
        }
        let shape = shape
            .iter()
            .map(|&i| match self.objs[i] {
                Obj::Int(n) => usize::try_from(n).map_err(|_| bad()),
                _ => Err(bad()),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let Obj::Dtype(dtype) = self.objs[dtype] else { return Err(bad()) };
        let fortran = matches!(self.objs[fortran], Obj::Bool(true) | Obj::Int(1));
        let data = if matches!(self.objs[data], Obj::List(_)) { data } else { self.encode(data)? };
        Ok(Array { shape, dtype, fortran, data })
    }

    fn int_text(s: &str) -> Result<Obj, String> {
        let s = s.trim();
        s.strip_suffix('L').unwrap_or(s).parse().map(Obj::Int).map_err(|_| format!("pickle: integer {s:?} not understood"))
    }

    fn long(raw: &[u8]) -> Result<Obj, String> {
        if raw.len() > 16 {
            return Err(format!("pickle: integer of {} bytes is too large", raw.len()));
        }
        let fill = if raw.last().is_some_and(|b| b & 0x80 != 0) { 0xff } else { 0 };
        let mut b = [fill; 16];
        b[..raw.len()].copy_from_slice(raw);
        Ok(Obj::Int(i128::from_le_bytes(b)))
    }

    fn step(&mut self, op: u8) -> Result<Option<Id>, String> {
        match op {
            0x80 => {
                let v = self.le(1)?;
                if v > 2 {
                    return Err(format!("pickle protocol {v} not supported (0 to 2)"));
                }
            }
            b'.' => {
                let root = self.pop()?;
                return Ok(Some(root));
            }
            b'(' => self.marks.push(self.stack.len()),
            b'0' => {
                // POP also removes a mark.
                if self.marks.last() == Some(&self.stack.len()) {
                    self.marks.pop();
                } else {
                    self.pop()?;
                }
            }
            b'1' => {
                self.pop_mark()?;
            }
            b'2' => {
                let t = self.top()?;
                self.stack.push(t);
            }
            b'N' => self.push(Obj::None)?,
            0x88 => self.push(Obj::Bool(true))?,
            0x89 => self.push(Obj::Bool(false))?,
            b'I' => {
                let o = match self.text()? {
                    "00" => Obj::Bool(false),
                    "01" => Obj::Bool(true),
                    s => Self::int_text(s)?,
                };
                self.push(o)?
            }
            b'L' => {
                let s = self.text()?;
                self.push(Self::int_text(s)?)?
            }
            b'J' => {
                let v = self.le(4)? as u32 as i32;
                self.push(Obj::Int(v as i128))?
            }
            b'K' => {
                let v = self.le(1)?;
                self.push(Obj::Int(v as i128))?
            }
            b'M' => {
                let v = self.le(2)?;
                self.push(Obj::Int(v as i128))?
            }
            0x8a | 0x8b => {
                let n = if op == 0x8a { self.le(1)? } else { self.le(4)? } as usize;
                let o = Self::long(self.take(n)?)?;
                self.push(o)?
            }
            b'F' => {
                let s = self.text()?.trim();
                let v = s.parse().map_err(|_| format!("pickle: float {s:?} not understood"))?;
                self.push(Obj::Float(v))?
            }
            b'G' => {
                let raw = self.take(8)?.try_into().expect("8 bytes");
                self.push(Obj::Float(f64::from_be_bytes(raw)))?
            }
            b'S' => {
                let s = unquote(self.line()?)?;
                self.push(Obj::Str(s))?
            }
            b'T' | b'U' => {
                let n = if op == b'T' { self.le(4)? } else { self.le(1)? } as usize;
                let s = latin1(self.take(n)?);
                self.push(Obj::Str(s))?
            }
            b'V' => {
                let s = raw_unicode(self.line()?)?;
                self.push(Obj::Str(s))?
            }
            b'X' => {
                let n = self.le(4)? as usize;
                let s = std::str::from_utf8(self.take(n)?).map_err(|_| "pickle: text is not UTF-8")?;
                self.push(Obj::Str(s.to_string()))?
            }
            b']' => self.push(Obj::List(Vec::new()))?,
            b')' => self.push(Obj::Tuple(Vec::new()))?,
            b'}' => self.push(Obj::Dict(Vec::new()))?,
            b'l' => {
                let v = self.pop_mark()?;
                self.push(Obj::List(v))?
            }
            b't' => {
                let v = self.pop_mark()?;
                self.push(Obj::Tuple(v))?
            }
            b'd' => {
                let v = Self::pairs(self.pop_mark()?)?;
                self.push(Obj::Dict(v))?
            }
            0x85..=0x87 => {
                let mut v = Vec::new();
                for _ in 0x84..op {
                    v.push(self.pop()?);
                }
                v.reverse();
                self.push(Obj::Tuple(v))?
            }
            b'a' => {
                let item = self.pop()?;
                let list = self.top()?;
                self.append(list, vec![item])?
            }
            b'e' => {
                let items = self.pop_mark()?;
                let list = self.top()?;
                self.append(list, items)?
            }
            b's' => {
                let v = self.pop()?;
                let k = self.pop()?;
                let dict = self.top()?;
                self.set_items(dict, vec![k, v])?
            }
            b'u' => {
                let items = self.pop_mark()?;
                let dict = self.top()?;
                self.set_items(dict, items)?
            }
            b'p' | b'q' | b'r' => {
                let key = match op {
                    b'p' => self.memo_key()?,
                    b'q' => self.le(1)?,
                    _ => self.le(4)?,
                };
                let t = self.top()?;
                self.memo.insert(key, t);
                if self.memo.len() > MAX_OBJECTS {
                    return Err("pickle: memo too large".into());
                }
            }
            b'g' | b'h' | b'j' => {
                let key = match op {
                    b'g' => self.memo_key()?,
                    b'h' => self.le(1)?,
                    _ => self.le(4)?,
                };
                let id = *self.memo.get(&key).ok_or_else(|| format!("pickle: memo {key} not set"))?;
                self.stack.push(id);
            }
            b'c' => {
                let (module, name) = (self.text()?, self.text()?);
                let g = self.global(module, name)?;
                self.push(g)?
            }
            b'i' => {
                let (module, name) = (self.text()?, self.text()?);
                self.global(module, name)?;
                return Err(format!("pickle: old-style instance of {module}.{name} not supported"));
            }
            b'R' => {
                let args = self.pop()?;
                let callable = self.pop()?;
                let id = self.reduce(callable, args)?;
                self.stack.push(id)
            }
            0x81 => {
                self.pop()?;
                let class = self.pop()?;
                let Obj::Global(_, name) = self.objs[class] else {
                    return Err("pickle: new object of something other than an allowed class".into());
                };
                self.push(Obj::Instance(name, None))?
            }
            b'b' => {
                let state = self.pop()?;
                let target = self.top()?;
                self.build(target, state)?
            }
            other => return Err(format!("pickle opcode 0x{other:02x} not allowed")),
        }
        if self.stack.len() + self.marks.len() > MAX_OBJECTS {
            return Err("pickle: stack too deep".into());
        }
        Ok(None)
    }

    fn memo_key(&mut self) -> Result<u64, String> {
        let s = self.text()?;
        s.trim().parse().map_err(|_| format!("pickle: memo key {s:?} not understood"))
    }
}

/// Python 2 `repr` of a byte string, as latin-1 text.
fn unquote(raw: &[u8]) -> Result<String, String> {
    let bad = || "pickle: string literal not understood".to_string();
    let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
    let q = *raw.first().ok_or_else(bad)?;
    if raw.len() < 2 || (q != b'\'' && q != b'"') || raw.last() != Some(&q) {
        return Err(bad());
    }
    let mut out = String::new();
    let mut it = raw[1..raw.len() - 1].iter();
    while let Some(&b) = it.next() {
        if b != b'\\' {
            out.push(b as char);
            continue;
        }
        out.push(match it.next().ok_or_else(bad)? {
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b'x' => {
                let mut v = 0;
                for _ in 0..2 {
                    v = v * 16 + it.next().and_then(|&d| (d as char).to_digit(16)).ok_or_else(bad)?;
                }
                char::from_u32(v).ok_or_else(bad)?
            }
            &c @ (b'\\' | b'\'' | b'"') => c as char,
            _ => return Err(bad()),
        });
    }
    Ok(out)
}

/// Python `raw-unicode-escape`.
fn raw_unicode(raw: &[u8]) -> Result<String, String> {
    let mut out = String::new();
    let mut k = 0;
    while k < raw.len() {
        let n = match (raw[k], raw.get(k + 1)) {
            (b'\\', Some(b'u')) => 4,
            (b'\\', Some(b'U')) => 8,
            _ => 0,
        };
        if n == 0 {
            out.push(raw[k] as char);
            k += 1;
            continue;
        }
        let c = raw
            .get(k + 2..k + 2 + n)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u32::from_str_radix(h, 16).ok())
            .and_then(char::from_u32)
            .ok_or("pickle: unicode escape not understood")?;
        out.push(c);
        k += 2 + n;
    }
    Ok(out)
}

/// Decode the pickle that starts at `at`, which moves to its end.
pub fn load(data: &[u8], at: &mut usize) -> Result<Pickle, String> {
    let mut m = Machine {
        data,
        at: *at,
        objs: Vec::new(),
        stack: Vec::new(),
        marks: Vec::new(),
        memo: HashMap::new(),
        encoded: HashMap::new(),
    };
    loop {
        let here = m.at;
        let op = m.take(1)?[0];
        let end = m.step(op).map_err(|e| if e.starts_with("pickle global") { e } else { format!("{e} (byte {here})") })?;
        if let Some(root) = end {
            *at = m.at;
            return Ok(Pickle { objs: m.objs, root });
        }
    }
}

impl Pickle {
    pub fn root(&self) -> Node<'_> {
        Node { p: self, id: self.root }
    }
}

/// A value inside a pickle.
#[derive(Debug, Clone, Copy)]
pub struct Node<'a> {
    p: &'a Pickle,
    id: Id,
}

impl<'a> Node<'a> {
    fn obj(&self) -> &'a Obj {
        &self.p.objs[self.id]
    }

    fn node(&self, id: Id) -> Node<'a> {
        Node { p: self.p, id }
    }

    /// Value of a text key in a dictionary, or in the state of an object.
    pub fn get(&self, key: &str) -> Option<Node<'a>> {
        match self.obj() {
            Obj::Instance(_, Some(s)) if matches!(self.p.objs[*s], Obj::Dict(_)) => self.node(*s).get(key),
            _ => self.entries().into_iter().rev().find(|(k, _)| k.str() == Some(key)).map(|(_, v)| v),
        }
    }

    /// Value of an integer key in a dictionary.
    pub fn get_int(&self, key: i128) -> Option<Node<'a>> {
        self.entries().into_iter().rev().find(|(k, _)| k.int() == Some(key)).map(|(_, v)| v)
    }

    /// Keys and values of a dictionary.
    pub fn entries(&self) -> Vec<(Node<'a>, Node<'a>)> {
        match self.obj() {
            Obj::Dict(v) => v.iter().map(|&(k, v)| (self.node(k), self.node(v))).collect(),
            _ => Vec::new(),
        }
    }

    /// Items of a list or tuple.
    pub fn items(&self) -> Vec<Node<'a>> {
        match self.obj() {
            Obj::List(v) | Obj::Tuple(v) => v.iter().map(|&i| self.node(i)).collect(),
            _ => Vec::new(),
        }
    }

    pub fn at(&self, k: usize) -> Option<Node<'a>> {
        match self.obj() {
            Obj::List(v) | Obj::Tuple(v) => v.get(k).map(|&i| self.node(i)),
            _ => None,
        }
    }

    pub fn len(&self) -> usize {
        match self.obj() {
            Obj::List(v) | Obj::Tuple(v) => v.len(),
            Obj::Dict(v) => v.len(),
            _ => 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn is_none(&self) -> bool {
        matches!(self.obj(), Obj::None)
    }

    pub fn str(&self) -> Option<&'a str> {
        match self.obj() {
            Obj::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn int(&self) -> Option<i128> {
        match *self.obj() {
            Obj::Int(v) => Some(v),
            Obj::Bool(v) => Some(v as i128),
            _ => None,
        }
    }

    pub fn f64(&self) -> Option<f64> {
        match *self.obj() {
            Obj::Float(v) => Some(v),
            _ => self.int().map(|v| v as f64),
        }
    }

    /// Python truth of a flag.
    pub fn truthy(&self) -> bool {
        match self.obj() {
            Obj::None => false,
            Obj::Str(s) => !s.is_empty(),
            Obj::Float(v) => *v != 0.0,
            Obj::List(_) | Obj::Tuple(_) | Obj::Dict(_) => !self.is_empty(),
            _ => self.int().is_none_or(|v| v != 0),
        }
    }

    /// Class name of an object.
    pub fn class(&self) -> Option<&'static str> {
        match *self.obj() {
            Obj::Instance(c, _) => Some(c),
            _ => None,
        }
    }

    /// The numbers of a list, tuple or numpy array, row by row.
    pub fn floats(&self) -> Option<Vec<f64>> {
        let Obj::Array(a) = self.obj() else {
            return if matches!(self.obj(), Obj::List(_) | Obj::Tuple(_)) { self.items().iter().map(|n| n.f64()).collect() } else { None };
        };
        let a = a.as_ref()?;
        let n = a.shape.iter().try_fold(1usize, |p, &s| p.checked_mul(s))?;
        let flat: Vec<f64> = match &self.p.objs[a.data] {
            Obj::Bytes(raw) => {
                if a.dtype.size == 0 || raw.len() != n.checked_mul(a.dtype.size)? {
                    return None;
                }
                let value = |c: &[u8]| match a.dtype.number(c)? {
                    Obj::Float(v) => Some(v),
                    Obj::Int(v) => Some(v as f64),
                    Obj::Bool(v) => Some(v as u8 as f64),
                    _ => None,
                };
                raw.chunks_exact(a.dtype.size).map(value).collect::<Option<_>>()?
            }
            Obj::List(v) => v.iter().map(|&i| self.node(i).f64()).collect::<Option<_>>()?,
            _ => return None,
        };
        if flat.len() != n {
            return None;
        }
        match a.shape[..] {
            [rows, cols] if a.fortran => Some((0..n).map(|k| flat[k / cols + k % cols * rows]).collect()),
            [] | [_] | [_, _] => Some(flat),
            _ => None,
        }
    }

    /// Rows of a table of numbers: a two-dimensional array, or a list of rows.
    pub fn rows(&self) -> Option<Vec<Vec<f64>>> {
        match self.obj() {
            Obj::Array(Some(a)) if a.shape.len() == 2 => {
                let flat = self.floats()?;
                Some(if a.shape[1] == 0 { Vec::new() } else { flat.chunks(a.shape[1]).map(<[f64]>::to_vec).collect() })
            }
            Obj::List(_) | Obj::Tuple(_) => self.items().iter().map(|n| n.floats()).collect(),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(data: &[u8]) -> Result<Pickle, String> {
        load(data, &mut 0)
    }

    #[test]
    fn containers_and_numbers_of_every_protocol() {
        // pickle.dumps({'a': [1, 2.5, None, True, -3, 'x\u00e9'], 'b': (2**40,)}, 0), then protocol 2.
        let p0: &[u8] = b"(dp0\nVa\np1\n(lp2\nI1\naF2.5\naNaI01\naI-3\naVx\xe9\np3\nasVb\np4\n(L1099511627776L\ntp5\ns.";
        let p2: &[u8] = b"\x80\x02}q\x00(X\x01\x00\x00\x00aq\x01]q\x02(K\x01G@\x04\x00\x00\x00\x00\x00\x00N\x88J\xfd\xff\xff\xffX\x03\x00\x00\x00x\xc3\xa9q\x03eX\x01\x00\x00\x00bq\x04\x8a\x06\x00\x00\x00\x00\x00\x01\x85q\x05u.";
        for data in [p0, p2] {
            let p = read(data).unwrap();
            let a = p.root().get("a").unwrap();
            assert_eq!(a.at(0).unwrap().int(), Some(1));
            assert_eq!(a.at(1).unwrap().f64(), Some(2.5));
            assert!(a.at(2).unwrap().is_none() && a.at(3).unwrap().truthy());
            assert_eq!(a.at(4).unwrap().int(), Some(-3));
            assert_eq!(a.at(5).unwrap().str(), Some("xé"));
            assert_eq!(p.root().get("b").unwrap().at(0).unwrap().int(), Some(1 << 40));
        }
        assert_eq!(read(b"S'a\\x41\\'\\n'\n.").unwrap().root().str(), Some("aA'\n"));
    }

    #[test]
    fn numpy_scalars_and_arrays() {
        // numpy.float64(1.5) and an int16 2x2 Fortran-ordered array, big-endian.
        let scalar: &[u8] = b"cnumpy.core.multiarray\nscalar\n(cnumpy\ndtype\n(Vf8\nI00\nI01\ntR(I3\nV<\nNNNI-1\nI-1\nI0\ntbc_codecs\nencode\n(V\\u0000\\u0000\\u0000\\u0000\\u0000\\u0000\xf8?\nVlatin1\ntRtR.";
        assert_eq!(read(scalar).unwrap().root().f64(), Some(1.5));
        let array: &[u8] = b"cnumpy._core.multiarray\n_reconstruct\n(cnumpy\nndarray\n(I0\ntc_codecs\nencode\n(Vb\nVlatin1\ntRtR(I1\n(I2\nI2\ntcnumpy\ndtype\n(Vi2\nI00\nI01\ntR(I3\nV>\nNNNI-1\nI-1\nI0\ntbI01\nc_codecs\nencode\n(V\\u0000\x01\\u0000\x02\xff\xff\\u0000\x04\nVlatin1\ntRtb.";
        let p = read(array).unwrap();
        assert_eq!(p.root().rows().unwrap(), vec![vec![1.0, -1.0], vec![2.0, 4.0]]);
    }

    #[test]
    fn globals_outside_the_list_are_refused() {
        for (text, named) in [
            (&b"cos\nsystem\n(S'true'\ntR."[..], "os.system"),
            (b"cposix\nsystem\n(S'true'\ntR.", "posix.system"),
            (b"cbuiltins\neval\n(S'1'\ntR.", "builtins.eval"),
            (b"c__builtin__\neval\n(S'1'\ntR.", "__builtin__.eval"),
            (b"(S'true'\nios\nsystem\n.", "os.system"),
            (b"cnumpy\nload\n.", "numpy.load"),
            (b"\x80\x02c_codecs\ndecode\n.", "_codecs.decode"),
        ] {
            assert_eq!(read(text).unwrap_err(), format!("pickle global not allowed: {named}"));
        }
        // Persistent ids, extensions, class calls on the stack and later protocols.
        for text in [&b"Pid\n."[..], b"Q.", b"\x82\x01.", b"(cnumpy\nndarray\no.", b"\x80\x04\x8c\x02os\x8c\x06system\x93."] {
            assert!(read(text).is_err());
        }
        // Calling or building on plain data.
        for text in [&b"I1\n(tR."[..], b"(lI1\nb.", b"cnumpy\ndtype\nN\x81b."] {
            assert!(read(text).is_err());
        }
    }

    #[test]
    fn broken_streams_are_errors() {
        for text in [&b""[..], b".", b"a.", b"(", b"t.", b"g7\n.", b"X\xff\xff\xff\xff", b"\x8b\xff\xff\xff\xff", b"}(Kau.", b"\x8a\x20aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa."] {
            assert!(read(text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn the_memo_is_bounded() {
        let mut text = b"N".to_vec();
        for k in 0..=MAX_OBJECTS as u32 {
            text.push(b'r');
            text.extend(k.to_le_bytes());
        }
        assert!(read(&text).unwrap_err().contains("memo too large"));
    }
}
