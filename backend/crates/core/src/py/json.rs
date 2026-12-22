//! `json.loads` e `json.dumps` do CPython.
//!
//! Segue a estrutura de `Modules/_json.c`: as mensagens e as posições de erro fazem parte do campo
//! `details` de `VALIDATION_ERROR`. Também aceita `NaN`/`Infinity`, preserva a ordem das chaves e
//! mantém o último valor de chaves duplicadas, na posição da primeira ocorrência.

use std::collections::HashMap;

use super::text::float_repr;

/// Profundidade máxima de aninhamento, acima da qual o decodificador desiste.
///
/// O limite do CPython depende da pilha disponível. Aqui ele protege a pilha da tarefa; o resultado
/// é o mesmo erro de um `RecursionError` no Python: `400 BAD_REQUEST`.
const MAX_DEPTH: usize = 1_000;

/// Limite padrão de `sys.get_int_max_str_digits()`.
const MAX_INT_DIGITS: usize = 4_300;

#[derive(Debug, Clone, PartialEq)]
pub enum PyValue {
    Null,
    Bool(bool),
    /// Inteiro de precisão arbitrária em decimal normalizado, com `-` quando negativo.
    Int(String),
    Float(f64),
    Str(String),
    Array(Vec<PyValue>),
    Object(Vec<(String, PyValue)>),
}

impl PyValue {
    pub fn str(value: impl Into<String>) -> Self {
        Self::Str(value.into())
    }

    pub fn int(value: impl ToString) -> Self {
        Self::Int(value.to_string())
    }

    pub fn object(fields: impl IntoIterator<Item = (&'static str, PyValue)>) -> Self {
        Self::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key.to_owned(), value))
                .collect(),
        )
    }

    pub fn get(&self, key: &str) -> Option<&PyValue> {
        match self {
            Self::Object(fields) => fields
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonError {
    /// `json.JSONDecodeError`.
    Decode { message: &'static str, pos: usize },
    /// Outra exceção durante a decodificação: `UnicodeDecodeError`, `RecursionError` ou o limite de
    /// dígitos de `int()`.
    Other,
}

/// `json.loads(bytes)`, com a detecção de codificação da RFC 4627 feita pelo Python.
pub fn loads_bytes(input: &[u8]) -> Result<PyValue, JsonError> {
    let chars = decode(input).ok_or(JsonError::Other)?;
    parse(&chars)
}

/// `json.loads(str)`.
pub fn loads_str(input: &str) -> Result<PyValue, JsonError> {
    if input.starts_with('\u{feff}') {
        return Err(JsonError::Decode {
            message: "Unexpected UTF-8 BOM (decode using utf-8-sig)",
            pos: 0,
        });
    }
    let chars: Vec<char> = input.chars().collect();
    parse(&chars)
}

fn decode(input: &[u8]) -> Option<Vec<char>> {
    const BOM8: &[u8] = &[0xef, 0xbb, 0xbf];
    const BOM16_LE: &[u8] = &[0xff, 0xfe];
    const BOM16_BE: &[u8] = &[0xfe, 0xff];
    const BOM32_LE: &[u8] = &[0xff, 0xfe, 0, 0];
    const BOM32_BE: &[u8] = &[0, 0, 0xfe, 0xff];

    if input.starts_with(BOM32_LE) {
        return decode_utf32(&input[4..], u32::from_le_bytes);
    }
    if input.starts_with(BOM32_BE) {
        return decode_utf32(&input[4..], u32::from_be_bytes);
    }
    if input.starts_with(BOM16_LE) {
        return decode_utf16(&input[2..], u16::from_le_bytes);
    }
    if input.starts_with(BOM16_BE) {
        return decode_utf16(&input[2..], u16::from_be_bytes);
    }
    if input.starts_with(BOM8) {
        return decode_utf8(&input[3..]);
    }
    if input.len() >= 4 {
        if input[0] == 0 {
            return if input[1] != 0 {
                decode_utf16(input, u16::from_be_bytes)
            } else {
                decode_utf32(input, u32::from_be_bytes)
            };
        }
        if input[1] == 0 {
            return if input[2] != 0 || input[3] != 0 {
                decode_utf16(input, u16::from_le_bytes)
            } else {
                decode_utf32(input, u32::from_le_bytes)
            };
        }
    } else if input.len() == 2 {
        if input[0] == 0 {
            return decode_utf16(input, u16::from_be_bytes);
        }
        if input[1] == 0 {
            return decode_utf16(input, u16::from_le_bytes);
        }
    }
    decode_utf8(input)
}

/// Decodifica como `bytes.decode(encoding, "surrogatepass")`. Surrogatos não existem em `char`: cada um
/// vira U+FFFD, um caractere como no Python, o que preserva as posições dos erros de JSON.
fn decode_utf8(input: &[u8]) -> Option<Vec<char>> {
    let mut chars = Vec::with_capacity(input.len());
    let mut rest = input;
    loop {
        match std::str::from_utf8(rest) {
            Ok(text) => {
                chars.extend(text.chars());
                return Some(chars);
            }
            Err(error) => {
                let (valid, invalid) = rest.split_at(error.valid_up_to());
                chars.extend(
                    std::str::from_utf8(valid)
                        .expect("trecho já validado")
                        .chars(),
                );
                match invalid {
                    [0xed, 0xa0..=0xbf, 0x80..=0xbf, ..] => {
                        chars.push('\u{fffd}');
                        rest = &invalid[3..];
                    }
                    _ => return None,
                }
            }
        }
    }
}

fn decode_utf16(input: &[u8], convert: fn([u8; 2]) -> u16) -> Option<Vec<char>> {
    if !input.len().is_multiple_of(2) {
        return None;
    }
    let units = input.chunks_exact(2).map(|c| convert([c[0], c[1]]));
    Some(
        char::decode_utf16(units)
            .map(|unit| unit.unwrap_or('\u{fffd}'))
            .collect(),
    )
}

fn decode_utf32(input: &[u8], convert: fn([u8; 4]) -> u32) -> Option<Vec<char>> {
    if !input.len().is_multiple_of(4) {
        return None;
    }
    input
        .chunks_exact(4)
        .map(|c| match convert([c[0], c[1], c[2], c[3]]) {
            0xd800..=0xdfff => Some('\u{fffd}'),
            code => char::from_u32(code),
        })
        .collect()
}

fn parse(chars: &[char]) -> Result<PyValue, JsonError> {
    let parser = Parser { s: chars };
    let start = parser.skip_ws(0);
    let (value, end) = parser.scan_once(start, 0)?;
    let end = parser.skip_ws(end);
    if end != chars.len() {
        return Err(decode_error("Extra data", end));
    }
    Ok(value)
}

fn decode_error(message: &'static str, pos: usize) -> JsonError {
    JsonError::Decode { message, pos }
}

struct Parser<'a> {
    s: &'a [char],
}

impl Parser<'_> {
    fn skip_ws(&self, mut idx: usize) -> usize {
        while matches!(self.s.get(idx), Some(' ' | '\t' | '\n' | '\r')) {
            idx += 1;
        }
        idx
    }

    fn matches_at(&self, idx: usize, literal: &str) -> bool {
        literal
            .chars()
            .enumerate()
            .all(|(offset, c)| self.s.get(idx + offset) == Some(&c))
    }

    fn scan_once(&self, idx: usize, depth: usize) -> Result<(PyValue, usize), JsonError> {
        let Some(&first) = self.s.get(idx) else {
            return Err(decode_error("Expecting value", idx));
        };
        match first {
            '"' => {
                let (text, next) = self.scan_string(idx + 1)?;
                return Ok((PyValue::Str(text), next));
            }
            '{' => return self.parse_object(idx + 1, depth + 1),
            '[' => return self.parse_array(idx + 1, depth + 1),
            'n' if self.matches_at(idx, "null") => return Ok((PyValue::Null, idx + 4)),
            't' if self.matches_at(idx, "true") => return Ok((PyValue::Bool(true), idx + 4)),
            'f' if self.matches_at(idx, "false") => return Ok((PyValue::Bool(false), idx + 5)),
            'N' if self.matches_at(idx, "NaN") => {
                return Ok((PyValue::Float(f64::NAN), idx + 3));
            }
            'I' if self.matches_at(idx, "Infinity") => {
                return Ok((PyValue::Float(f64::INFINITY), idx + 8));
            }
            '-' if self.matches_at(idx, "-Infinity") => {
                return Ok((PyValue::Float(f64::NEG_INFINITY), idx + 9));
            }
            _ => {}
        }
        self.match_number(idx)
    }

    fn parse_object(&self, start: usize, depth: usize) -> Result<(PyValue, usize), JsonError> {
        if depth > MAX_DEPTH {
            return Err(JsonError::Other);
        }
        let mut fields: Vec<(String, PyValue)> = Vec::new();
        let mut positions: HashMap<String, usize> = HashMap::new();
        let mut idx = self.skip_ws(start);
        if self.s.get(idx) != Some(&'}') {
            loop {
                if self.s.get(idx) != Some(&'"') {
                    return Err(decode_error(
                        "Expecting property name enclosed in double quotes",
                        idx,
                    ));
                }
                let (key, next) = self.scan_string(idx + 1)?;
                idx = self.skip_ws(next);
                if self.s.get(idx) != Some(&':') {
                    return Err(decode_error("Expecting ':' delimiter", idx));
                }
                idx = self.skip_ws(idx + 1);
                let (value, next) = self.scan_once(idx, depth)?;
                match positions.get(&key) {
                    Some(&position) => fields[position].1 = value,
                    None => {
                        positions.insert(key.clone(), fields.len());
                        fields.push((key, value));
                    }
                }
                idx = self.skip_ws(next);
                match self.s.get(idx) {
                    Some('}') => break,
                    Some(',') => {}
                    _ => return Err(decode_error("Expecting ',' delimiter", idx)),
                }
                let comma = idx;
                idx = self.skip_ws(idx + 1);
                if self.s.get(idx) == Some(&'}') {
                    return Err(decode_error(
                        "Illegal trailing comma before end of object",
                        comma,
                    ));
                }
            }
        }
        Ok((PyValue::Object(fields), idx + 1))
    }

    fn parse_array(&self, start: usize, depth: usize) -> Result<(PyValue, usize), JsonError> {
        if depth > MAX_DEPTH {
            return Err(JsonError::Other);
        }
        let mut items = Vec::new();
        let mut idx = self.skip_ws(start);
        if self.s.get(idx) != Some(&']') {
            loop {
                let (value, next) = self.scan_once(idx, depth)?;
                items.push(value);
                idx = self.skip_ws(next);
                match self.s.get(idx) {
                    Some(']') => break,
                    Some(',') => {}
                    _ => return Err(decode_error("Expecting ',' delimiter", idx)),
                }
                let comma = idx;
                idx = self.skip_ws(idx + 1);
                if self.s.get(idx) == Some(&']') {
                    return Err(decode_error(
                        "Illegal trailing comma before end of array",
                        comma,
                    ));
                }
            }
        }
        Ok((PyValue::Array(items), idx + 1))
    }

    fn is_digit(&self, idx: usize) -> bool {
        self.s.get(idx).is_some_and(char::is_ascii_digit)
    }

    fn match_number(&self, start: usize) -> Result<(PyValue, usize), JsonError> {
        let not_a_number = || decode_error("Expecting value", start);
        let mut idx = start;
        if self.s.get(idx) == Some(&'-') {
            idx += 1;
        }
        match self.s.get(idx) {
            Some('1'..='9') => {
                idx += 1;
                while self.is_digit(idx) {
                    idx += 1;
                }
            }
            Some('0') => idx += 1,
            _ => return Err(not_a_number()),
        }
        let mut is_float = false;
        if self.s.get(idx) == Some(&'.') && self.is_digit(idx + 1) {
            is_float = true;
            idx += 2;
            while self.is_digit(idx) {
                idx += 1;
            }
        }
        if matches!(self.s.get(idx), Some('e' | 'E')) {
            let exponent_start = idx;
            idx += 1;
            if matches!(self.s.get(idx), Some('-' | '+')) {
                idx += 1;
            }
            let digits_start = idx;
            while self.is_digit(idx) {
                idx += 1;
            }
            if idx > digits_start {
                is_float = true;
            } else {
                idx = exponent_start;
            }
        }
        let text: String = self.s[start..idx].iter().collect();
        if is_float {
            let value = text
                .parse::<f64>()
                .expect("a gramática aceita apenas floats válidos");
            return Ok((PyValue::Float(value), idx));
        }
        if text.trim_start_matches('-').len() > MAX_INT_DIGITS {
            return Err(JsonError::Other);
        }
        let normalized = if text == "-0" { "0".to_owned() } else { text };
        Ok((PyValue::Int(normalized), idx))
    }

    fn scan_string(&self, start: usize) -> Result<(String, usize), JsonError> {
        let begin = start - 1;
        let len = self.s.len();
        let mut out = String::new();
        let mut end = start;
        loop {
            let mut next = end;
            let mut terminator = None;
            while next < len {
                let c = self.s[next];
                if c == '"' || c == '\\' {
                    terminator = Some(c);
                    break;
                }
                if c <= '\u{1f}' {
                    return Err(decode_error("Invalid control character at", next));
                }
                next += 1;
            }
            let Some(terminator) = terminator else {
                return Err(decode_error("Unterminated string starting at", begin));
            };
            out.extend(&self.s[end..next]);
            next += 1;
            if terminator == '"' {
                return Ok((out, next));
            }
            if next == len {
                return Err(decode_error("Unterminated string starting at", begin));
            }
            let escape = self.s[next];
            if escape == 'u' {
                next += 1;
                end = next + 4;
                if end > len {
                    return Err(decode_error("Invalid \\uXXXX escape", next - 1));
                }
                let mut code = self.hex4(next, end)?;
                if (0xd800..0xdc00).contains(&code)
                    && end + 6 < len
                    && self.s[end] == '\\'
                    && self.s[end + 1] == 'u'
                {
                    let low_end = end + 6;
                    let low = self.hex4(end + 2, low_end)?;
                    if (0xdc00..0xe000).contains(&low) {
                        code = 0x10000 + ((code - 0xd800) << 10) + (low - 0xdc00);
                        end = low_end;
                    }
                }
                // Surrogatos isolados não existem em `String`. Ver "Limites de transporte" em docs/API_CONTRACT.md.
                out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
            } else {
                end = next + 1;
                out.push(match escape {
                    '"' => '"',
                    '\\' => '\\',
                    '/' => '/',
                    'b' => '\u{8}',
                    'f' => '\u{c}',
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    _ => return Err(decode_error("Invalid \\escape", end - 2)),
                });
            }
        }
    }

    fn hex4(&self, start: usize, end: usize) -> Result<u32, JsonError> {
        let mut code = 0;
        for &c in &self.s[start..end] {
            let Some(digit) = c.to_digit(16) else {
                return Err(decode_error("Invalid \\uXXXX escape", end - 5));
            };
            code = code * 16 + digit;
        }
        Ok(code)
    }
}

/// `json.dumps(value, ensure_ascii=False)`, com os separadores padrão `", "` e `": "`.
pub fn dumps(value: &PyValue) -> String {
    let mut out = String::new();
    write_value(value, &mut out);
    out
}

fn write_value(value: &PyValue, out: &mut String) {
    match value {
        PyValue::Null => out.push_str("null"),
        PyValue::Bool(true) => out.push_str("true"),
        PyValue::Bool(false) => out.push_str("false"),
        PyValue::Int(digits) => out.push_str(digits),
        PyValue::Float(number) => out.push_str(&float_repr(*number)),
        PyValue::Str(text) => write_string(text, out),
        PyValue::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                write_value(item, out);
            }
            out.push(']');
        }
        PyValue::Object(fields) => {
            out.push('{');
            for (index, (key, item)) in fields.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                write_string(key, out);
                out.push_str(": ");
                write_value(item, out);
            }
            out.push('}');
        }
    }
}

fn write_string(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
}
