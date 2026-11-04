//! Núcleo do Montaê: domínio, catálogo, compatibilidade e motor de recomendação.
//!
//! Funções puras sobre dados em memória. Não depende de HTTP nem de banco de dados, para que a API e
//! as ferramentas de dados compartilhem as mesmas regras sem carregar o que não usam.
//!
//! Compatibilidade desconhecida nunca é tratada como compatibilidade confirmada.

pub mod catalog;
pub mod commerce;
pub mod compatibility;
pub mod domain;
pub mod lifecycle;
pub mod mounting;
pub mod py;
