//! Confere o comportamento contra valores capturados do backend Python e da biblioteca padrão do
//! Python 3.14 antes da remoção do Python (`docs/HISTORY.md`). As fixtures são dados estáticos e não
//! podem mais ser regeneradas: uma mudança proposital de contrato atualiza o caso afetado à mão.

mod common;

use axum::body::Body;
use axum::http::Request;
use common::send;
use montador_backend::api::build_app;
use montador_backend::catalog::Catalog;
use montador_backend::py::datetime::{from_iso_format, is_canonical_date};
use montador_backend::py::text::{casefold, float_repr, parse_non_negative_int, strip};
use montador_backend::py::url::scheme_and_netloc;
use serde_json::Value;

fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

#[tokio::test]
async fn validation_responses_match_the_python_backend_byte_for_byte() {
    let app = build_app(Catalog::empty(None));
    let cases = fixture("validation_golden.json");
    let cases = cases.as_array().unwrap();
    assert!(cases.len() > 800);
    let mut failures = Vec::new();
    for case in cases {
        let mut request = Request::post(case["path"].as_str().unwrap());
        if let Some(content_type) = case["content_type"].as_str() {
            request = request.header("content-type", content_type);
        }
        let body = unhex(case["body_hex"].as_str().unwrap());
        let reply = send(&app, request.body(Body::from(body)).unwrap()).await;
        let text = String::from_utf8_lossy(&reply.body);
        if u64::from(reply.status.as_u16()) != case["status"].as_u64().unwrap()
            || text != case["response"].as_str().unwrap()
        {
            failures.push(format!("{case}\n  obtido: {} {text}", reply.status));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn datetime_matches_fromisoformat() {
    let cases = fixture("py_semantics.json");
    let mut failures = Vec::new();
    for case in cases["datetime"].as_array().unwrap() {
        let input = case["input"].as_str().unwrap();
        let parsed = from_iso_format(input);
        if parsed.is_some() != case["valid"].as_bool().unwrap()
            || parsed.is_some_and(|p| p.utc_micros() != case["utc_micros"].as_i64())
        {
            failures.push(format!("{input:?}: rust {parsed:?}, python {case}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn date_matches_fromisoformat_roundtrip() {
    let cases = fixture("py_semantics.json");
    for case in cases["date"].as_array().unwrap() {
        let input = case["input"].as_str().unwrap();
        assert_eq!(
            is_canonical_date(input),
            case["valid"].as_bool().unwrap(),
            "{input:?}"
        );
    }
}

#[test]
fn int_matches_python_int() {
    let cases = fixture("py_semantics.json");
    let mut failures = Vec::new();
    for case in cases["int"].as_array().unwrap() {
        let input = case["input"].as_str().unwrap();
        let parsed = parse_non_negative_int(input);
        if parsed != case["value"].as_u64() {
            failures.push(format!("{input:?}: rust {parsed:?}, python {case}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn url_matches_urlparse() {
    let cases = fixture("py_semantics.json");
    for case in cases["url"].as_array().unwrap() {
        let input = case["input"].as_str().unwrap();
        let parsed = scheme_and_netloc(input);
        assert_eq!(
            parsed.is_some(),
            case["valid"].as_bool().unwrap(),
            "{input:?}"
        );
        if let Some((scheme, netloc)) = parsed {
            assert_eq!(scheme, case["scheme"].as_str().unwrap(), "{input:?}");
            assert_eq!(netloc, case["netloc"].as_str().unwrap(), "{input:?}");
        }
    }
}

#[test]
fn float_repr_matches_python_repr() {
    let cases = fixture("py_semantics.json");
    for case in cases["float_repr"].as_array().unwrap() {
        let bits = u64::from_str_radix(case["bits"].as_str().unwrap().trim_start_matches("0x"), 16);
        let value = f64::from_bits(bits.unwrap());
        assert_eq!(float_repr(value), case["repr"].as_str().unwrap());
    }
}

#[test]
fn casefold_and_strip_match_python() {
    let cases = fixture("py_semantics.json");
    for case in cases["casefold"].as_array().unwrap() {
        assert_eq!(
            casefold(case["input"].as_str().unwrap()),
            case["output"].as_str().unwrap()
        );
    }
    for case in cases["strip"].as_array().unwrap() {
        assert_eq!(
            strip(case["input"].as_str().unwrap()),
            case["output"].as_str().unwrap()
        );
    }
}
