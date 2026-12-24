//! The part of JSON that project files need: whole numbers only. Any input gives a value or an error, never a panic.

#[derive(Clone, PartialEq, Debug)]
pub enum Json { Null, Bool(bool), Int(i64), Text(String), List(Vec<Json>), Object(Vec<(String, Json)>) }

const MAX_DEPTH: usize = 16;

impl Json {
    pub fn get(&self, key: &str) -> &Json {
        if let Json::Object(all) = self {
            for (k, v) in all.iter() { if k.as_str() == key { return v; } }
        }
        &Json::Null
    }
    pub fn int(&self) -> Option<i64> { match self { Json::Int(n) => Some(*n), _ => None } }
    pub fn text(&self) -> Option<&str> { match self { Json::Text(s) => Some(s.as_str()), _ => None } }
    pub fn flag(&self) -> Option<bool> { match self { Json::Bool(b) => Some(*b), _ => None } }
    pub fn list(&self) -> Option<&Vec<Json>> { match self { Json::List(l) => Some(l), _ => None } }
}

pub fn quote(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 32 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

pub fn parse(text: &str) -> Option<Json> {
    let mut p = Parser { s: text.as_bytes(), at: 0 };
    let v = p.value(0)?;
    p.space();
    if p.at == p.s.len() { Some(v) } else { None }
}

struct Parser<'a> { s: &'a [u8], at: usize }
impl<'a> Parser<'a> {
    fn peek(&self) -> u8 { if self.at < self.s.len() { self.s[self.at] } else { 0 } }
    fn space(&mut self) { while self.at < self.s.len() && matches!(self.s[self.at], b' ' | b'\n' | b'\r' | b'\t') { self.at += 1; } }
    fn eat(&mut self, c: u8) -> bool {
        self.space();
        if self.at < self.s.len() && self.s[self.at] == c { self.at += 1; true } else { false }
    }
    fn word(&mut self, w: &str, v: Json) -> Option<Json> {
        if self.s[self.at..].starts_with(w.as_bytes()) { self.at += w.len(); Some(v) } else { None }
    }
    fn value(&mut self, depth: usize) -> Option<Json> {
        if depth > MAX_DEPTH { return None; }
        self.space();
        match self.peek() {
            b'n' => self.word("null", Json::Null),
            b't' => self.word("true", Json::Bool(true)),
            b'f' => self.word("false", Json::Bool(false)),
            b'"' => Some(Json::Text(self.string()?)),
            b'[' => {
                self.at += 1;
                let mut all = Vec::new();
                if self.eat(b']') { return Some(Json::List(all)); }
                loop {
                    all.push(self.value(depth + 1)?);
                    if self.eat(b']') { return Some(Json::List(all)); }
                    if !self.eat(b',') { return None; }
                }
            }
            b'{' => {
                self.at += 1;
                let mut all = Vec::new();
                if self.eat(b'}') { return Some(Json::Object(all)); }
                loop {
                    self.space();
                    let k = self.string()?;
                    if !self.eat(b':') { return None; }
                    let v = self.value(depth + 1)?;
                    all.push((k, v));
                    if self.eat(b'}') { return Some(Json::Object(all)); }
                    if !self.eat(b',') { return None; }
                }
            }
            _ => self.number(),
        }
    }
    fn number(&mut self) -> Option<Json> {
        let start = self.at;
        if self.peek() == b'-' { self.at += 1; }
        while self.peek().is_ascii_digit() { self.at += 1; }
        let text = std::str::from_utf8(&self.s[start..self.at]).ok()?;
        text.parse::<i64>().ok().map(Json::Int)
    }
    fn string(&mut self) -> Option<String> {
        if self.peek() != b'"' { return None; }
        self.at += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            if self.at >= self.s.len() { return None; }
            let c = self.s[self.at];
            self.at += 1;
            if c == b'"' { return String::from_utf8(out).ok(); }
            if c < 32 { return None; }
            if c != b'\\' { out.push(c); continue; }
            let e = self.peek();
            self.at += 1;
            match e {
                b'"' | b'\\' | b'/' => out.push(e),
                b'n' => out.push(b'\n'),
                b'r' => out.push(b'\r'),
                b't' => out.push(b'\t'),
                b'u' => {
                    if self.at + 4 > self.s.len() { return None; }
                    let hex = std::str::from_utf8(&self.s[self.at..self.at + 4]).ok()?;
                    let n = u32::from_str_radix(hex, 16).ok()?;
                    self.at += 4;
                    let c = char::from_u32(n)?; // a surrogate pair is refused: this program never writes one
                    out.extend_from_slice(c.to_string().as_bytes());
                }
                _ => return None,
            }
        }
    }
}
