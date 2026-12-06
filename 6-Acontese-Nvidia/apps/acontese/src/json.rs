//! Minimalist pure-Rust JSON parser (zero external dependencies) for GitHub
//! Releases API responses and `LARP_TELEMETRY_JSONL` streams.

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Value>),
    Object(BTreeMap<String, Value>),
}

impl Value {
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Object(map) => map.get(key),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Value::Number(n) if n.is_finite() && *n >= 0.0 => Some(*n as u64),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Value::Array(a) => Some(a.as_slice()),
            _ => None,
        }
    }

    pub fn as_object(&self) -> Option<&BTreeMap<String, Value>> {
        match self {
            Value::Object(m) => Some(m),
            _ => None,
        }
    }
}

struct Parser<'a> {
    src: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        let s = input.strip_prefix('\u{feff}').unwrap_or(input);
        Self { src: s.as_bytes(), pos: 0 }
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.src.get(self.pos) {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.src.get(self.pos).copied()
    }

    fn expect(&mut self, expected: u8) -> Result<(), String> {
        self.skip_ws();
        match self.src.get(self.pos) {
            Some(&b) if b == expected => {
                self.pos += 1;
                Ok(())
            }
            Some(&b) => Err(format!("esperado '{}' na posição {}, achei '{}'", expected as char, self.pos, b as char)),
            None => Err(format!("esperado '{}' no fim do JSON", expected as char)),
        }
    }

    fn parse_value(&mut self) -> Result<Value, String> {
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(Value::String),
            Some(b't') => self.parse_lit(b"true", Value::Bool(true)),
            Some(b'f') => self.parse_lit(b"false", Value::Bool(false)),
            Some(b'n') => self.parse_lit(b"null", Value::Null),
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            Some(b) => Err(format!("token inesperado '{}' na posição {}", b as char, self.pos)),
            None => Err("JSON vazio".to_owned()),
        }
    }

    fn parse_lit(&mut self, lit: &[u8], val: Value) -> Result<Value, String> {
        if self.src.get(self.pos..self.pos + lit.len()) == Some(lit) {
            self.pos += lit.len();
            Ok(val)
        } else {
            Err(format!("literal inválido na posição {}", self.pos))
        }
    }

    fn parse_hex4(&mut self) -> Result<u16, String> {
        let mut val = 0u16;
        for _ in 0..4 {
            let b = *self.src.get(self.pos).ok_or("fim inesperado em \\uXXXX")?;
            self.pos += 1;
            let digit = match b {
                b'0'..=b'9' => b - b'0',
                b'a'..=b'f' => b - b'a' + 10,
                b'A'..=b'F' => b - b'A' + 10,
                _ => return Err(format!("hex inválido '{}' em \\uXXXX", b as char)),
            };
            val = (val << 4) | u16::from(digit);
        }
        Ok(val)
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut out = String::new();
        while self.pos < self.src.len() {
            let b = self.src[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = *self.src.get(self.pos).ok_or("escape incompleto")?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code) {
                            if self.src.get(self.pos..self.pos + 2) != Some(b"\\u") {
                                return Err("par substituto UTF-16 incompleto".to_owned());
                            }
                            self.pos += 2;
                            let low = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err("par substituto UTF-16 inválido".to_owned());
                            }
                            let cp = 0x10000 + (((u32::from(code) - 0xD800) << 10) | (u32::from(low) - 0xDC00));
                            out.push(char::from_u32(cp).ok_or("código Unicode inválido")?);
                        } else {
                            out.push(char::from_u32(u32::from(code)).ok_or("código Unicode inválido")?);
                        }
                    }
                    other => return Err(format!("escape não suportado \\{}", other as char)),
                }
                continue;
            }
            if b < 0x20 {
                return Err(format!("byte de controle 0x{b:02X} sem escape"));
            }
            let rest = std::str::from_utf8(&self.src[self.pos..]).map_err(|e| format!("UTF-8 inválido: {e}"))?;
            let ch = rest.chars().next().ok_or("UTF-8 vazio")?;
            out.push(ch);
            self.pos += ch.len_utf8();
        }
        Err("string sem aspas de fechamento".to_owned())
    }

    fn parse_number(&mut self) -> Result<Value, String> {
        let start = self.pos;
        if self.src.get(self.pos) == Some(&b'-') {
            self.pos += 1;
        }
        let mut has_digits = false;
        while let Some(&b) = self.src.get(self.pos) {
            if b.is_ascii_digit() {
                has_digits = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        if !has_digits {
            return Err(format!("número inválido na posição {start}"));
        }
        if self.src.get(self.pos) == Some(&b'.') {
            self.pos += 1;
            let mut frac = false;
            while let Some(&b) = self.src.get(self.pos) {
                if b.is_ascii_digit() {
                    frac = true;
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if !frac {
                return Err(format!("fração inválida na posição {start}"));
            }
        }
        if matches!(self.src.get(self.pos), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.src.get(self.pos), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let mut exp = false;
            while let Some(&b) = self.src.get(self.pos) {
                if b.is_ascii_digit() {
                    exp = true;
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if !exp {
                return Err(format!("expoente inválido na posição {start}"));
            }
        }
        let raw = std::str::from_utf8(&self.src[start..self.pos]).map_err(|e| e.to_string())?;
        let n = raw.parse::<f64>().map_err(|e| format!("número inválido {raw:?}: {e}"))?;
        Ok(Value::Number(n))
    }

    fn parse_array(&mut self) -> Result<Value, String> {
        self.expect(b'[')?;
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(Value::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(Value::Array(items));
                }
                other => return Err(format!("esperado ',' ou ']' no array, achei {other:?}")),
            }
        }
    }

    fn parse_object(&mut self) -> Result<Value, String> {
        self.expect(b'{')?;
        let mut map = BTreeMap::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(Value::Object(map));
        }
        loop {
            let key = self.parse_string()?;
            self.expect(b':')?;
            let val = self.parse_value()?;
            map.insert(key, val);
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(Value::Object(map));
                }
                other => return Err(format!("esperado ',' ou '}}' no objeto, achei {other:?}")),
            }
        }
    }
}

pub fn parse(input: &str) -> Result<Value, String> {
    let mut p = Parser::new(input);
    let val = p.parse_value()?;
    if p.peek().is_some() {
        return Err(format!("conteúdo sobrando na posição {}", p.pos));
    }
    Ok(val)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_github_release_and_telemetry_jsonl() {
        let gh = r#"{
            "tag_name": "v1.1.0",
            "name": "AconteseNvidia v1.1.0",
            "body": "Notas\n\"ok\" \u00e9",
            "assets": [
                {"name": "AconteseNvidia-v1.1.0.zip", "browser_download_url": "https://example.com/a.zip", "size": 123456},
                {"name": "AconteseNvidia-v1.1.0.zip.sig", "browser_download_url": "https://example.com/a.sig", "size": 128}
            ]
        }"#;
        let v = parse(gh).unwrap();
        assert_eq!(v.get("tag_name").and_then(Value::as_str), Some("v1.1.0"));
        assert_eq!(v.get("body").and_then(Value::as_str), Some("Notas\n\"ok\" é"));
        let assets = v.get("assets").and_then(Value::as_array).unwrap();
        assert_eq!(assets.len(), 2);
        assert_eq!(assets[0].get("size").and_then(Value::as_u64), Some(123456));

        let telem = r#"{"ts_ms":1700,"fps":33.5,"fg_fps":null,"vram_pools":{"streamed":3200.5}}"#;
        let t = parse(telem).unwrap();
        assert_eq!(t.get("fps").and_then(Value::as_f64), Some(33.5));
        assert!(matches!(t.get("fg_fps"), Some(Value::Null)));
        assert_eq!(
            t.get("vram_pools")
                .and_then(|p| p.get("streamed"))
                .and_then(Value::as_f64),
            Some(3200.5)
        );
    }

    #[test]
    fn rejects_malformed_json() {
        assert!(parse("").is_err());
        assert!(parse("{\"a\":1} trailing").is_err());
        assert!(parse("{\"a\":1.}").is_err());
    }
}
