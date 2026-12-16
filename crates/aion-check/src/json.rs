pub(crate) enum Value {
    Null,
    Bool(bool),
    Num(f64),
    Str(String, u32),
    Arr(Vec<Value>),
    Obj(Vec<(String, Value)>),
}

impl Value {
    pub(crate) fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Obj(members) => members.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub(crate) fn items(&self) -> &[Value] {
        match self {
            Value::Arr(items) => items,
            _ => &[],
        }
    }

    pub(crate) fn num(&self) -> Option<f64> {
        match self {
            Value::Num(n) => Some(*n),
            Value::Bool(b) => Some(f64::from(u8::from(*b))),
            _ => None,
        }
    }

    pub(crate) fn str(&self) -> Option<(&str, u32)> {
        match self {
            Value::Str(s, line) => Some((s, *line)),
            _ => None,
        }
    }
}

const COMMENT_KEYS: &[&str] = &["//", "#", "comment", "_comment", "$comment"];

pub(crate) struct Parsed {
    pub(crate) value: Value,
    pub(crate) comments: Vec<u32>,
}

struct P<'a> {
    b: &'a [u8],
    i: usize,
    line: u32,
    comments: Vec<u32>,
}

impl P<'_> {
    fn ws(&mut self) {
        loop {
            match self.b.get(self.i) {
                Some(b'\n') => {
                    self.line += 1;
                    self.i += 1;
                }
                Some(b' ' | b'\t' | b'\r') => self.i += 1,
                Some(b'/') if self.b.get(self.i + 1) == Some(&b'/') => {
                    self.comments.push(self.line);
                    while self.i < self.b.len() && self.b[self.i] != b'\n' {
                        self.i += 1;
                    }
                }
                Some(b'/') if self.b.get(self.i + 1) == Some(&b'*') => {
                    self.comments.push(self.line);
                    self.i += 2;
                    while self.i < self.b.len() && !self.b[self.i..].starts_with(b"*/") {
                        if self.b[self.i] == b'\n' {
                            self.line += 1;
                        }
                        self.i += 1;
                    }
                    self.i = (self.i + 2).min(self.b.len());
                }
                _ => return,
            }
        }
    }

    fn eat(&mut self, ch: u8) -> Result<(), u32> {
        self.ws();
        if self.b.get(self.i) == Some(&ch) {
            self.i += 1;
            Ok(())
        } else {
            Err(self.line)
        }
    }

    fn string(&mut self) -> Result<String, u32> {
        self.eat(b'"')?;
        let mut out = Vec::new();
        loop {
            let ch = *self.b.get(self.i).ok_or(self.line)?;
            self.i += 1;
            match ch {
                b'"' => break,
                b'\\' => {
                    let e = *self.b.get(self.i).ok_or(self.line)?;
                    self.i += 1;
                    match e {
                        b'"' | b'\\' | b'/' => out.push(e),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'u' => {
                            let hex = self.b.get(self.i..self.i + 4).ok_or(self.line)?;
                            let text = std::str::from_utf8(hex).map_err(|_| self.line)?;
                            let code = u32::from_str_radix(text, 16).map_err(|_| self.line)?;
                            let ch = char::from_u32(code).unwrap_or('\u{fffd}');
                            let mut buf = [0; 4];
                            out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                            self.i += 4;
                        }
                        _ => return Err(self.line),
                    }
                }
                0..=31 => return Err(self.line),
                _ => out.push(ch),
            }
        }
        String::from_utf8(out).map_err(|_| self.line)
    }

    fn value(&mut self, depth: u32) -> Result<Value, u32> {
        if depth > 512 {
            return Err(self.line);
        }
        self.ws();
        let line = self.line;
        match self.b.get(self.i) {
            Some(b'{') => {
                self.i += 1;
                let mut members = Vec::new();
                self.ws();
                if self.b.get(self.i) == Some(&b'}') {
                    self.i += 1;
                    return Ok(Value::Obj(members));
                }
                loop {
                    self.ws();
                    let key_line = self.line;
                    let key = self.string()?;
                    if COMMENT_KEYS.contains(&key.as_str()) {
                        self.comments.push(key_line);
                    }
                    self.eat(b':')?;
                    let v = self.value(depth + 1)?;
                    members.push((key, v));
                    self.ws();
                    match self.b.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {
                            self.i += 1;
                            return Ok(Value::Obj(members));
                        }
                        _ => return Err(self.line),
                    }
                }
            }
            Some(b'[') => {
                self.i += 1;
                let mut items = Vec::new();
                self.ws();
                if self.b.get(self.i) == Some(&b']') {
                    self.i += 1;
                    return Ok(Value::Arr(items));
                }
                loop {
                    items.push(self.value(depth + 1)?);
                    self.ws();
                    match self.b.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            return Ok(Value::Arr(items));
                        }
                        _ => return Err(self.line),
                    }
                }
            }
            Some(b'"') => {
                let s = self.string()?;
                Ok(Value::Str(s, line))
            }
            Some(b't') if self.b[self.i..].starts_with(b"true") => {
                self.i += 4;
                Ok(Value::Bool(true))
            }
            Some(b'f') if self.b[self.i..].starts_with(b"false") => {
                self.i += 5;
                Ok(Value::Bool(false))
            }
            Some(b'n') if self.b[self.i..].starts_with(b"null") => {
                self.i += 4;
                Ok(Value::Null)
            }
            Some(b'-' | b'0'..=b'9') => {
                let start = self.i;
                while self
                    .b
                    .get(self.i)
                    .is_some_and(|c| c.is_ascii_digit() || b"+-.eE".contains(c))
                {
                    self.i += 1;
                }
                let text = std::str::from_utf8(&self.b[start..self.i]).map_err(|_| line)?;
                if text.starts_with("0") && text.len() > 1 && text.as_bytes()[1].is_ascii_digit()
                    || text.starts_with("-0")
                        && text.len() > 2
                        && text.as_bytes()[2].is_ascii_digit()
                {
                    return Err(line);
                }
                text.parse::<f64>().map(Value::Num).map_err(|_| line)
            }
            _ => Err(line),
        }
    }
}

pub(crate) fn parse(bytes: &[u8]) -> Result<Parsed, u32> {
    let mut p = P {
        b: bytes,
        i: 0,
        line: 1,
        comments: Vec::new(),
    };
    let value = p.value(0)?;
    p.ws();
    if p.i != p.b.len() {
        return Err(p.line);
    }
    Ok(Parsed {
        value,
        comments: p.comments,
    })
}
