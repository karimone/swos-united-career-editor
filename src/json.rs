// A small span-preserving JSON reader. Only changed integer tokens are rewritten.
use std::{collections::BTreeMap, ops::Range};

pub type Result<T> = std::result::Result<T, String>;

#[derive(Debug)]
pub struct Node {
    pub span: Range<usize>,
    pub kind: Kind,
}
#[derive(Debug)]
pub enum Kind {
    Object(BTreeMap<String, Node>),
    Array(Vec<Node>),
    String(String),
    Number,
    Literal,
}
impl Node {
    pub fn get(&self, key: &str) -> Option<&Node> {
        match &self.kind {
            Kind::Object(v) => v.get(key),
            _ => None,
        }
    }
    pub fn array(&self) -> Option<&[Node]> {
        match &self.kind {
            Kind::Array(v) => Some(v),
            _ => None,
        }
    }
    pub fn text(&self) -> Option<&str> {
        match &self.kind {
            Kind::String(v) => Some(v),
            _ => None,
        }
    }
    pub fn int(&self, source: &str) -> Option<i64> {
        match self.kind {
            Kind::Number => source[self.span.clone()].parse().ok(),
            _ => None,
        }
    }
}
pub fn parse(s: &str) -> Result<Node> {
    let mut p = Parser { s, i: 0 };
    let n = p.value(0)?;
    p.ws();
    if p.i != s.len() {
        return Err(p.error("Trailing data"));
    }
    Ok(n)
}
struct Parser<'a> {
    s: &'a str,
    i: usize,
}
impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.as_bytes().get(self.i).copied()
    }
    fn ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.i += 1;
        }
    }
    fn error(&self, m: &str) -> String {
        format!("{m} at byte {}", self.i)
    }
    fn take(&mut self, b: u8) -> bool {
        self.ws();
        if self.peek() == Some(b) {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, b: u8) -> Result<()> {
        if self.take(b) {
            Ok(())
        } else {
            Err(self.error(&format!("Expected {}", b as char)))
        }
    }
    fn string(&mut self) -> Result<String> {
        self.expect(b'"')?;
        let mut out = String::new();
        loop {
            let b = self
                .peek()
                .ok_or_else(|| self.error("Unterminated string"))?;
            self.i += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = self.peek().ok_or_else(|| self.error("Invalid escape"))?;
                    self.i += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let a = self.hex4()?;
                            let cp = if (0xd800..=0xdbff).contains(&a) {
                                if !self.s[self.i..].starts_with("\\u") {
                                    return Err(self.error("Invalid surrogate"));
                                }
                                self.i += 2;
                                let b = self.hex4()?;
                                if !(0xdc00..=0xdfff).contains(&b) {
                                    return Err(self.error("Invalid surrogate"));
                                }
                                0x10000 + ((a - 0xd800) << 10) + (b - 0xdc00)
                            } else {
                                a
                            };
                            out.push(
                                char::from_u32(cp).ok_or_else(|| self.error("Invalid Unicode"))?,
                            );
                        }
                        _ => return Err(self.error("Invalid escape")),
                    }
                }
                0..=31 => return Err(self.error("Control character in string")),
                32..=127 => out.push(b as char),
                _ => {
                    self.i -= 1;
                    let c = self.s[self.i..]
                        .chars()
                        .next()
                        .ok_or_else(|| self.error("Invalid UTF-8"))?;
                    self.i += c.len_utf8();
                    out.push(c);
                }
            }
        }
    }
    fn hex4(&mut self) -> Result<u32> {
        let mut n = 0;
        for _ in 0..4 {
            let b = self
                .peek()
                .ok_or_else(|| self.error("Incomplete Unicode escape"))?;
            n = n * 16
                + (b as char)
                    .to_digit(16)
                    .ok_or_else(|| self.error("Invalid Unicode escape"))?;
            self.i += 1;
        }
        Ok(n)
    }
    fn digits(&mut self) -> Result<()> {
        let start = self.i;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.i += 1;
        }
        if start == self.i {
            Err(self.error("Expected digit"))
        } else {
            Ok(())
        }
    }
    fn number(&mut self) -> Result<()> {
        if self.peek() == Some(b'-') {
            self.i += 1;
        }
        if self.peek() == Some(b'0') {
            self.i += 1;
        } else {
            self.digits()?;
        }
        if self.peek() == Some(b'.') {
            self.i += 1;
            self.digits()?;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.i += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.i += 1;
            }
            self.digits()?;
        }
        Ok(())
    }
    fn value(&mut self, depth: usize) -> Result<Node> {
        if depth > 128 {
            return Err(self.error("Nesting too deep"));
        }
        self.ws();
        let start = self.i;
        let kind = match self.peek() {
            Some(b'{') => {
                self.i += 1;
                let mut m = BTreeMap::new();
                if !self.take(b'}') {
                    loop {
                        let k = self.string()?;
                        self.expect(b':')?;
                        let v = self.value(depth + 1)?;
                        if m.insert(k, v).is_some() {
                            return Err(self.error("Duplicate key"));
                        }
                        if self.take(b'}') {
                            break;
                        }
                        self.expect(b',')?;
                    }
                }
                Kind::Object(m)
            }
            Some(b'[') => {
                self.i += 1;
                let mut a = Vec::new();
                if !self.take(b']') {
                    loop {
                        a.push(self.value(depth + 1)?);
                        if self.take(b']') {
                            break;
                        }
                        self.expect(b',')?;
                    }
                }
                Kind::Array(a)
            }
            Some(b'"') => Kind::String(self.string()?),
            Some(b'-' | b'0'..=b'9') => {
                self.number()?;
                Kind::Number
            }
            Some(b't' | b'f' | b'n') => {
                let word = match self.peek() {
                    Some(b't') => "true",
                    Some(b'f') => "false",
                    _ => "null",
                };
                if !self.s[self.i..].starts_with(word) {
                    return Err(self.error("Invalid literal"));
                }
                self.i += word.len();
                Kind::Literal
            }
            _ => return Err(self.error("Expected JSON value")),
        };
        Ok(Node {
            span: start..self.i,
            kind,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_spans_and_unicode() {
        let s = r#"{"a":[-12,2.3e-2,"à\uD83D\uDE00"],"b":null}"#;
        let n = parse(s).unwrap();
        let a = n.get("a").unwrap().array().unwrap();
        assert_eq!(a[0].int(s), Some(-12));
        assert_eq!(a[2].text(), Some("à😀"));
    }
    #[test]
    fn rejects_invalid() {
        for s in ["{", "[1,]", "01", "1e", "{\"a\":1,\"a\":2}", "true false"] {
            assert!(parse(s).is_err(), "{s}");
        }
    }
}
