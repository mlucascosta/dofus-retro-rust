//! Executor for the code of the data files.
//!
//! Lang and map files carry a single kind of code: it pushes values, builds lists and objects and sets variables and
//! fields. There are no jumps and no functions of its own. This executor does only that; any instruction outside that
//! set yields [`DataError::UnsupportedInstruction`] (so it never returns wrong data silently).
//!
//! Instruction format: 1 code byte; if the code is 0x80 or greater, a u16 LE with the data size follows, then the
//! data. Code 0x00 ends the block.

use crate::error::DataError;
use crate::value::AvmValue;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
enum V {
    Simple(AvmValue),
    Ref(usize),
}

#[derive(Debug)]
enum HeapItem {
    Object(BTreeMap<String, V>),
    List(Vec<V>),
}

/// Executor state. Several code blocks of the same file share the variables.
#[derive(Debug, Default)]
pub struct Vm {
    variables: BTreeMap<String, V>,
    heap: Vec<HeapItem>,
    stack: Vec<V>,
    constants: Vec<String>,
    /// Box of the `this` object (the file itself), created on first use.
    root: Option<usize>,
}

fn u16_at(d: &[u8], i: usize) -> Result<u16, DataError> {
    d.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or(DataError::Truncated("2-byte number"))
}

fn u32_at(d: &[u8], i: usize) -> Result<[u8; 4], DataError> {
    d.get(i..i + 4).map(|b| [b[0], b[1], b[2], b[3]]).ok_or(DataError::Truncated("4-byte number"))
}

impl Vm {
    pub fn new() -> Self {
        Self::default()
    }

    fn root(&mut self) -> usize {
        if let Some(r) = self.root {
            return r;
        }
        self.heap.push(HeapItem::Object(BTreeMap::new()));
        self.root = Some(self.heap.len() - 1);
        self.heap.len() - 1
    }

    fn take(&mut self) -> Result<V, DataError> {
        self.stack.pop().ok_or(DataError::EmptyStack)
    }

    fn take_number(&mut self) -> Result<usize, DataError> {
        let v = self.take()?;
        Ok(self.simple(&v).as_int().unwrap_or(0).max(0) as usize)
    }

    fn simple(&self, v: &V) -> AvmValue {
        match v {
            V::Simple(s) => s.clone(),
            V::Ref(_) => AvmValue::Text("[object Object]".into()),
        }
    }

    fn key(&self, v: &V) -> String {
        self.simple(v).as_key()
    }

    /// Runs one code block.
    pub fn run(&mut self, code: &[u8]) -> Result<(), DataError> {
        let mut i = 0;
        while i < code.len() {
            let op = code[i];
            i += 1;
            let mut data: &[u8] = &[];
            if op >= 0x80 {
                let n = usize::from(u16_at(code, i)?);
                i += 2;
                data = code.get(i..i + n).ok_or(DataError::Truncated("instruction data"))?;
                i += n;
            }
            match op {
                0x00 => break,
                0x88 => self.read_constants(data)?,
                0x96 => self.push_value(data)?,
                0x17 => {
                    self.take()?;
                }
                0x1C => {
                    let name = self.take()?;
                    let name = self.key(&name);
                    let v = if name == "this" || name == "_root" {
                        // `this.field = value` in documents: the file itself is the object; the fields become variables
                        V::Ref(self.root())
                    } else {
                        self.variables.get(&name).cloned().unwrap_or(V::Simple(AvmValue::Undefined))
                    };
                    self.stack.push(v);
                }
                0x1D | 0x3C => {
                    let v = self.take()?;
                    let name = self.take()?;
                    let name = self.key(&name);
                    self.variables.insert(name, v);
                }
                0x4E => {
                    let k = self.take()?;
                    let o = self.take()?;
                    let k = self.key(&k);
                    let v = match o {
                        V::Ref(r) => match &self.heap[r] {
                            HeapItem::Object(m) => m.get(&k).cloned(),
                            HeapItem::List(l) => match k.as_str() {
                                "length" => Some(V::Simple(AvmValue::Int(l.len() as i32))),
                                _ => k.parse::<usize>().ok().and_then(|n| l.get(n).cloned()),
                            },
                        },
                        V::Simple(_) => None,
                    };
                    self.stack.push(v.unwrap_or(V::Simple(AvmValue::Undefined)));
                }
                0x4F => {
                    let v = self.take()?;
                    let k = self.take()?;
                    let o = self.take()?;
                    let k = self.key(&k);
                    if let V::Ref(r) = o {
                        match &mut self.heap[r] {
                            HeapItem::Object(m) => {
                                m.insert(k, v);
                            }
                            HeapItem::List(l) => {
                                if let Ok(n) = k.parse::<usize>() {
                                    if n < 1 << 20 {
                                        if l.len() <= n {
                                            l.resize(n + 1, V::Simple(AvmValue::Undefined));
                                        }
                                        l[n] = v;
                                    }
                                }
                            }
                        }
                    }
                }
                0x42 => {
                    let n = self.take_number()?;
                    let mut l = Vec::with_capacity(n);
                    for _ in 0..n {
                        l.push(self.take()?);
                    }
                    self.heap.push(HeapItem::List(l));
                    self.stack.push(V::Ref(self.heap.len() - 1));
                }
                0x43 => {
                    let n = self.take_number()?;
                    let mut m = BTreeMap::new();
                    for _ in 0..n {
                        let v = self.take()?;
                        let k = self.take()?;
                        m.insert(self.key(&k), v);
                    }
                    self.heap.push(HeapItem::Object(m));
                    self.stack.push(V::Ref(self.heap.len() - 1));
                }
                0x40 => {
                    let name = self.take()?;
                    let name = self.key(&name);
                    let n = self.take_number()?;
                    let mut args = Vec::new();
                    for _ in 0..n {
                        args.push(self.take()?);
                    }
                    let item = if name == "Array" { HeapItem::List(args) } else { HeapItem::Object(BTreeMap::new()) };
                    self.heap.push(item);
                    self.stack.push(V::Ref(self.heap.len() - 1));
                }
                0x47 => {
                    let b = self.take()?;
                    let a = self.take()?;
                    let (a, b) = (self.simple(&a), self.simple(&b));
                    let r = match (&a, &b) {
                        (AvmValue::Text(_), _) | (_, AvmValue::Text(_)) => AvmValue::Text(format!("{a}{b}")),
                        (AvmValue::Int(x), AvmValue::Int(y)) => {
                            x.checked_add(*y).map_or(AvmValue::Number(f64::from(*x) + f64::from(*y)), AvmValue::Int)
                        }
                        _ => AvmValue::Number(number(&a) + number(&b)),
                    };
                    self.stack.push(V::Simple(r));
                }
                0x4A => {
                    let v = self.take()?;
                    let n = number(&self.simple(&v));
                    self.stack.push(V::Simple(AvmValue::Number(n)));
                }
                0x4B => {
                    let v = self.take()?;
                    let t = self.simple(&v).to_string();
                    self.stack.push(V::Simple(AvmValue::Text(t)));
                }
                0x3D => {
                    // global function call: pops name and arguments, pushes undefined
                    self.take()?;
                    let n = self.take_number()?;
                    for _ in 0..n {
                        self.take()?;
                    }
                    self.stack.push(V::Simple(AvmValue::Undefined));
                }
                0x52 => {
                    // method call (e.g. domain permission): pops name, object and arguments
                    self.take()?;
                    self.take()?;
                    let n = self.take_number()?;
                    for _ in 0..n {
                        self.take()?;
                    }
                    self.stack.push(V::Simple(AvmValue::Undefined));
                }
                other => return Err(DataError::UnsupportedInstruction(other)),
            }
        }
        Ok(())
    }

    fn read_constants(&mut self, d: &[u8]) -> Result<(), DataError> {
        let n = usize::from(u16_at(d, 0)?);
        self.constants = d[2..].split(|b| *b == 0).take(n).map(|s| String::from_utf8_lossy(s).into_owned()).collect();
        Ok(())
    }

    fn constant(&self, i: u16) -> Result<V, DataError> {
        self.constants
            .get(usize::from(i))
            .map(|s| V::Simple(AvmValue::Text(s.clone())))
            .ok_or(DataError::MissingConstant(i))
    }

    fn push_value(&mut self, d: &[u8]) -> Result<(), DataError> {
        let mut j = 0;
        while j < d.len() {
            let t = d[j];
            j += 1;
            let v = match t {
                0 => {
                    let end = d[j..].iter().position(|b| *b == 0).ok_or(DataError::Truncated("pushed text"))?;
                    let s = String::from_utf8_lossy(&d[j..j + end]).into_owned();
                    j += end + 1;
                    V::Simple(AvmValue::Text(s))
                }
                1 => {
                    let b = u32_at(d, j)?;
                    j += 4;
                    V::Simple(AvmValue::Number(f64::from(f32::from_le_bytes(b))))
                }
                2 => V::Simple(AvmValue::Null),
                3 => V::Simple(AvmValue::Undefined),
                4 => {
                    j += 1;
                    V::Simple(AvmValue::Undefined)
                }
                5 => {
                    let b = *d.get(j).ok_or(DataError::Truncated("bool"))?;
                    j += 1;
                    V::Simple(AvmValue::Bool(b != 0))
                }
                6 => {
                    let high = u32_at(d, j)?;
                    let low = u32_at(d, j + 4)?;
                    j += 8;
                    let mut b = [0u8; 8];
                    b[..4].copy_from_slice(&low);
                    b[4..].copy_from_slice(&high);
                    V::Simple(AvmValue::Number(f64::from_le_bytes(b)))
                }
                7 => {
                    let b = u32_at(d, j)?;
                    j += 4;
                    V::Simple(AvmValue::Int(i32::from_le_bytes(b)))
                }
                8 => {
                    let i = *d.get(j).ok_or(DataError::Truncated("constant"))?;
                    j += 1;
                    self.constant(u16::from(i))?
                }
                9 => {
                    let i = u16_at(d, j)?;
                    j += 2;
                    self.constant(i)?
                }
                _ => return Err(DataError::Truncated("unknown pushed value kind")),
            };
            self.stack.push(v);
        }
        Ok(())
    }

    fn materialize(&self, v: &V, depth: usize) -> AvmValue {
        match v {
            V::Simple(s) => s.clone(),
            V::Ref(_) if depth > 64 => AvmValue::Undefined,
            V::Ref(r) => match &self.heap[*r] {
                HeapItem::Object(m) => {
                    AvmValue::Object(m.iter().map(|(k, v)| (k.clone(), self.materialize(v, depth + 1))).collect())
                }
                HeapItem::List(l) => AvmValue::List(l.iter().map(|v| self.materialize(v, depth + 1)).collect()),
            },
        }
    }

    /// The variables defined so far, with objects and lists already built.
    pub fn variables(&self) -> BTreeMap<String, AvmValue> {
        let mut out: BTreeMap<String, AvmValue> =
            self.variables.iter().map(|(k, v)| (k.clone(), self.materialize(v, 0))).collect();
        if let Some(HeapItem::Object(m)) = self.root.map(|r| &self.heap[r]) {
            for (k, v) in m {
                out.entry(k.clone()).or_insert_with(|| self.materialize(v, 0));
            }
        }
        out
    }
}

fn number(v: &AvmValue) -> f64 {
    match v {
        AvmValue::Int(i) => f64::from(*i),
        AvmValue::Number(n) => *n,
        AvmValue::Bool(b) => f64::from(u8::from(*b)),
        AvmValue::Text(s) => s.trim().parse().unwrap_or(f64::NAN),
        AvmValue::Null => 0.0,
        _ => f64::NAN,
    }
}

/// Runs every code block of a file and returns the variables.
pub fn file_variables(file: &crate::swf::SwfFile) -> Result<BTreeMap<String, AvmValue>, DataError> {
    let mut m = Vm::new();
    for b in file.tags() {
        let b = b?;
        if b.kind == crate::swf::TAG_DO_ACTION {
            m.run(b.data)?;
        }
    }
    Ok(m.variables())
}
