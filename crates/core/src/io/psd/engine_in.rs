//! Reads the text engine's own way of writing things down: `<< /Key value >>`
//! lists, `[ ]` rows, numbers, names and strings.

/// One value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Nothing,
    Number(f64),
    Bool(bool),
    Text(String),
    Row(Vec<Value>),
    List(Vec<(String, Value)>),
}

impl Value {
    /// Goes down one level: a named entry, or a numbered one.
    fn down(&self, key: &str) -> Option<&Self> {
        match self {
            Self::List(all) => all.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            Self::Row(all) => all.get(key.parse::<usize>().ok()?),
            _ => None,
        }
    }

    /// Goes down several levels, written with dots between them.
    pub fn at(&self, way: &str) -> Option<&Self> {
        way.split('.').try_fold(self, Self::down)
    }

    pub fn number(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub fn numbers(&self) -> Vec<f64> {
        match self {
            Self::Row(all) => all.iter().filter_map(Self::number).collect(),
            _ => Vec::new(),
        }
    }

    /// A switch, which may be written as a number.
    pub fn on(&self) -> bool {
        *self == Self::Bool(true) || self.number().is_some_and(|n| n > 0.0)
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn space(&mut self) {
        while self
            .peek()
            .is_some_and(|b| b.is_ascii_whitespace() || b == 0)
        {
            self.at += 1;
        }
    }

    fn eat(&mut self, what: &[u8]) -> bool {
        self.space();
        let here = self.bytes[self.at..].starts_with(what);
        self.at += if here { what.len() } else { 0 };
        here
    }

    fn word(&mut self) -> String {
        let from = self.at;
        let ends = |b: u8| b.is_ascii_whitespace() || b"[]<>()/\0".contains(&b);
        while self.peek().is_some_and(|b| !ends(b)) {
            self.at += 1;
        }
        String::from_utf8_lossy(&self.bytes[from..self.at]).into_owned()
    }

    /// After the opening bracket. A `\` keeps the byte behind it.
    fn text(&mut self) -> String {
        let mut raw = Vec::new();
        while let Some(b) = self.peek() {
            self.at += 1;
            match b {
                b')' => break,
                b'\\' => {
                    raw.extend(self.peek());
                    self.at += 1;
                }
                _ => raw.push(b),
            }
        }
        match raw.strip_prefix(b"\xfe\xff") {
            Some(wide) => {
                let pairs = wide.chunks_exact(2);
                let units: Vec<u16> = pairs.map(|p| u16::from_be_bytes([p[0], p[1]])).collect();
                String::from_utf16_lossy(&units)
            }
            None => String::from_utf8_lossy(&raw).into_owned(),
        }
    }

    /// The entries of a list up to its end, or to the end of everything.
    fn list(&mut self, depth: usize) -> Vec<(String, Value)> {
        let mut out = Vec::new();
        while !self.eat(b">>") && self.eat(b"/") {
            let key = self.word();
            let Some(value) = self.value(depth + 1) else {
                break;
            };
            out.push((key, value));
        }
        out
    }

    fn value(&mut self, depth: usize) -> Option<Value> {
        if depth > 200 {
            return None;
        }
        if self.eat(b"<<") {
            return Some(Value::List(self.list(depth)));
        }
        if self.eat(b"[") {
            let mut out = Vec::new();
            while !self.eat(b"]") {
                out.push(self.value(depth + 1)?);
            }
            return Some(Value::Row(out));
        }
        if self.eat(b"(") {
            return Some(Value::Text(self.text()));
        }
        if self.eat(b"/") {
            return Some(Value::Text(self.word()));
        }
        let word = self.word();
        match word.as_str() {
            "" => None,
            "true" => Some(Value::Bool(true)),
            "false" => Some(Value::Bool(false)),
            w => Some(w.parse().map_or(Value::Nothing, Value::Number)),
        }
    }
}

/// The outermost list, with or without its brackets.
pub fn read(bytes: &[u8]) -> Value {
    let mut r = Reader { bytes, at: 0 };
    let _ = r.eat(b"<<");
    Value::List(r.list(0))
}
