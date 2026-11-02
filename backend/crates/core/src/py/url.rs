//! Parte de `urllib.parse.urlparse` usada na validação do catálogo.

/// Esquema (em minúsculas) e `netloc` de uma URL. `None` equivale a `ValueError`.
pub fn scheme_and_netloc(value: &str) -> Option<(String, String)> {
    let cleaned: String = value
        .trim_start_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\r' | '\n'))
        .collect();

    let mut scheme = String::new();
    let mut rest = cleaned.as_str();
    if let Some(index) = rest.find(':')
        && index > 0
        && rest.as_bytes()[0].is_ascii_alphabetic()
        && rest[..index]
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.'))
    {
        scheme = rest[..index].to_ascii_lowercase();
        rest = &rest[index + 1..];
    }

    let mut netloc = String::new();
    if let Some(after_slashes) = rest.strip_prefix("//") {
        let end = after_slashes
            .find(['/', '?', '#'])
            .unwrap_or(after_slashes.len());
        netloc = after_slashes[..end].to_owned();
        if netloc.contains('[') != netloc.contains(']') {
            return None;
        }
    }
    Some((scheme, netloc))
}
