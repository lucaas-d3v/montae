//! Operações de texto com a mesma semântica de `str` e `int()` do Python.

/// `str.isspace`: o `White_Space` do Unicode mais os separadores U+001C a U+001F.
pub fn is_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// `str.strip()`.
pub fn strip(value: &str) -> &str {
    value.trim_matches(is_space)
}

/// `not value.strip()`.
pub fn is_blank(value: &str) -> bool {
    strip(value).is_empty()
}

/// `str.casefold()`.
pub fn casefold(value: &str) -> String {
    caseless::default_case_fold_str(value)
}

/// `str.split()` sem argumentos.
pub fn split_whitespace(value: &str) -> impl Iterator<Item = &str> {
    value.split(is_space).filter(|part| !part.is_empty())
}

/// `int(value)` para um valor não negativo; `None` nos demais casos.
///
/// Aceita o que o Python aceita: espaços nas pontas, sinal, `_` entre dígitos e `-0`. Só dígitos
/// ASCII são reconhecidos, e valores acima de `u64::MAX` são tratados como não interpretáveis
/// (ver desvios em `docs/MIGRATION_RUST.md`): o dado fica desconhecido, sem inventar confirmação.
pub fn parse_non_negative_int(value: &str) -> Option<u64> {
    // `int()` não trata U+001C a U+001F como espaço, ao contrário de `str.strip()`.
    let stripped = value.trim();
    let (negative, digits) = match stripped.as_bytes().first()? {
        b'-' => (true, &stripped[1..]),
        b'+' => (false, &stripped[1..]),
        _ => (false, stripped),
    };
    let bytes = digits.as_bytes();
    if bytes.is_empty() || bytes[0] == b'_' || bytes[bytes.len() - 1] == b'_' {
        return None;
    }
    let mut result: u64 = 0;
    let mut overflow = false;
    let mut previous_underscore = false;
    for &byte in bytes {
        if byte == b'_' {
            if previous_underscore {
                return None;
            }
            previous_underscore = true;
            continue;
        }
        previous_underscore = false;
        if !byte.is_ascii_digit() {
            return None;
        }
        match result
            .checked_mul(10)
            .and_then(|n| n.checked_add(u64::from(byte - b'0')))
        {
            Some(next) => result = next,
            None => overflow = true,
        }
    }
    if overflow {
        return None;
    }
    if negative && result != 0 {
        return None;
    }
    Some(result)
}

/// `repr(float)`, que é também o que `json.dumps` emite para números finitos.
pub fn float_repr(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value.is_infinite() {
        return if value > 0.0 {
            "Infinity".to_owned()
        } else {
            "-Infinity".to_owned()
        };
    }
    let scientific = format!("{value:e}");
    let (mantissa, exponent) = scientific
        .split_once('e')
        .expect("o formato {:e} sempre contém expoente");
    let exponent: i32 = exponent.parse().expect("expoente de {:e} é inteiro");
    if (-4..16).contains(&exponent) {
        let fixed = format!("{value}");
        if fixed.contains('.') {
            fixed
        } else {
            format!("{fixed}.0")
        }
    } else {
        let sign = if exponent < 0 { '-' } else { '+' };
        format!("{mantissa}e{sign}{:02}", exponent.abs())
    }
}

/// `repr(bytes)`.
pub fn bytes_repr(value: &[u8]) -> String {
    let quote = if value.contains(&b'\'') && !value.contains(&b'"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::with_capacity(value.len() + 3);
    out.push('b');
    out.push(quote);
    for &byte in value {
        match byte {
            b'\\' => out.push_str("\\\\"),
            b'\t' => out.push_str("\\t"),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            _ if char::from(byte) == quote => {
                out.push('\\');
                out.push(quote);
            }
            0x20..=0x7e => out.push(char::from(byte)),
            _ => out.push_str(&format!("\\x{byte:02x}")),
        }
    }
    out.push(quote);
    out
}

/// `repr(str)` para mensagens de diagnóstico.
pub fn str_repr(value: &str) -> String {
    let quote = if value.contains('\'') && !value.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::with_capacity(value.len() + 2);
    out.push(quote);
    for c in value.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ if c == quote => {
                out.push('\\');
                out.push(quote);
            }
            _ => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// `urllib.parse.unquote` com `errors="replace"`.
pub fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    if !bytes.contains(&b'%') {
        return value.to_owned();
    }
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let (Some(high), Some(low)) = (hex(bytes[index + 1]), hex(bytes[index + 2]))
        {
            out.push(high * 16 + low);
            index += 3;
            continue;
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(byte: u8) -> Option<u8> {
    char::from(byte)
        .to_digit(16)
        .map(|digit| u8::try_from(digit).expect("dígito hexadecimal cabe em u8"))
}

/// `urllib.parse.parse_qsl(query, keep_blank_values=True)`.
pub fn parse_query(query: &str) -> Vec<(String, String)> {
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            (
                percent_decode(&name.replace('+', " ")),
                percent_decode(&value.replace('+', " ")),
            )
        })
        .collect()
}
