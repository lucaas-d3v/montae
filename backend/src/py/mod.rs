//! Semântica da biblioteca padrão do Python da qual o contrato observável depende.
//!
//! O backend anterior expunha mensagens do decodificador JSON do CPython nos erros de validação e
//! aceitava as formas de `int()` e `datetime.fromisoformat` no catálogo. Estes módulos reproduzem
//! esse comportamento; `tests/py_semantics.rs` os confere com valores capturados do Python real.

pub mod datetime;
pub mod json;
pub mod text;
pub mod url;
