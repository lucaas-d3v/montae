//! Interface entre o worker e as fontes de preço (RF-32, RF-33, PT-09).
//!
//! Um adaptador sabe falar com **uma** fonte oficial (API ou feed da loja ou do programa de afiliados dela).
//! O worker não conhece nada específico de fornecedor: ele pede as ofertas da loja, recebe itens com preço
//! e moeda como vieram, e aplica as regras do núcleo.
//!
//! **Contrato de execução e cancelamento.** Cada busca roda numa thread própria, com um runtime tokio só
//! dela, criado para a busca e descartado no fim: não guarde conexões nem tarefas entre buscas. No limite da
//! tentativa (RF-76) ou num pedido de parada, o worker manda cancelar e o futuro da busca é descartado: uma
//! busca assíncrona é cancelada de fato no próximo `.await`. Um adaptador que prenda a thread (I/O síncrono,
//! laço sem `.await`) não pode ser cancelado no meio; mesmo assim o worker não espera por ele: registra o
//! timeout e segue para a próxima loja, e a thread termina quando o código preso terminar. Adaptador assim
//! deve ser corrigido antes de entrar em produção.
//!
//! **Nenhuma fonte está autorizada em 03/11/2026** (`docs/fontes/FONTES_E_AFILIADOS.md`): o registro de
//! produção ([`Registry::authorized`]) está vazio. Adaptadores de teste existem só nos testes, com
//! fixtures, e nunca alcançam o catálogo publicado.

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use montae_core::domain::enums::{Currency, OfferOrigin};
use montae_core::lifecycle::collect::RawPrice;

/// Futuro devolvido por um adaptador; a busca pode emprestar o adaptador e o pedido.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Uma oferta do catálogo que a fonte deve confirmar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestedOffer {
    pub offer_id: i64,
    /// Identificador na fonte (SKU, id do anúncio), quando conhecido.
    pub external_id: Option<String>,
    pub url: Option<String>,
    pub currency: Currency,
}

/// O que o worker pede à fonte: todas as ofertas da loja, inclusive as que não mudaram (RF-83).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FetchRequest {
    pub store_id: i64,
    pub store_name: String,
    pub offers: Vec<RequestedOffer>,
}

/// O que a fonte disse sobre um item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemResult {
    /// A fonte trouxe o item, com preço, moeda e estoque como vieram; o worker valida.
    Found(RawPrice),
    /// A fonte respondeu e o item não está nela (RF-16): o dado anterior fica e vence pelo relógio.
    NotFound,
    /// A fonte trouxe o item malformado; o texto explica, sem credenciais.
    Invalid(String),
}

/// Um item da resposta, identificado pelo id na fonte ou pela URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceItem {
    pub external_id: Option<String>,
    pub url: Option<String>,
    pub result: ItemResult,
}

/// Resposta da fonte para a loja.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FetchBatch {
    pub items: Vec<SourceItem>,
}

/// Falha da fonte inteira.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceErrorKind {
    /// Indisponibilidade, limite de taxa, rede: tentar de novo pela agenda.
    Temporary,
    /// Credencial recusada, programa encerrado, recurso removido: tentar de novo não deve resolver.
    Permanent,
    /// A fonte respondeu algo que não dá para interpretar.
    InvalidResponse,
}

impl SourceErrorKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Temporary => "temporary",
            Self::Permanent => "permanent",
            Self::InvalidResponse => "invalid_response",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceError {
    pub kind: SourceErrorKind,
    /// Descrição para o registro da tentativa. Nunca deve conter credencial, token ou URL assinada.
    pub detail: String,
}

/// Uma fonte oficial de preços.
pub trait SourceAdapter: Send + Sync {
    /// Identificador gravado em `stores.adapter` (minúsculas, dígitos, `-` e `_`).
    fn key(&self) -> &str;
    /// `Api` ou `Feed`: só fontes oficiais entram (RF-32).
    fn origin(&self) -> OfferOrigin;
    /// Consulta as ofertas da loja. Assíncrona e cancelável: ver o contrato do módulo.
    fn fetch<'a>(
        &'a self,
        request: &'a FetchRequest,
    ) -> BoxFuture<'a, Result<FetchBatch, SourceError>>;
}

/// Adaptadores disponíveis para um processo do worker.
#[derive(Clone, Default)]
pub struct Registry {
    adapters: BTreeMap<String, Arc<dyn SourceAdapter>>,
}

impl Registry {
    /// Fontes autorizadas neste binário. Hoje nenhuma: nenhuma loja do catálogo tem API ou feed oficial
    /// verificado, com termos e credencial (PT-09). Uma integração entra aqui só depois disso (M8).
    pub fn authorized() -> Self {
        Self::default()
    }

    /// Acrescenta um adaptador. Recusa chave inválida, chave repetida e origem que não seja oficial.
    pub fn register(&mut self, adapter: Arc<dyn SourceAdapter>) -> Result<(), String> {
        let key = adapter.key().to_owned();
        let valid = !key.is_empty()
            && key.len() <= 64
            && key.bytes().all(|byte| {
                byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"-_".contains(&byte)
            })
            && key.as_bytes()[0].is_ascii_alphanumeric();
        if !valid {
            return Err(format!("chave de adaptador inválida: {key:?}"));
        }
        if !adapter.origin().is_official() {
            return Err(format!(
                "o adaptador {key} não declara API nem feed oficial; coleta manual não passa pelo worker"
            ));
        }
        if self.adapters.contains_key(&key) {
            return Err(format!("adaptador repetido: {key}"));
        }
        self.adapters.insert(key, adapter);
        Ok(())
    }

    pub fn get(&self, key: &str) -> Option<Arc<dyn SourceAdapter>> {
        self.adapters.get(key).cloned()
    }

    /// Chaves registradas, em ordem.
    pub fn keys(&self) -> Vec<String> {
        self.adapters.keys().cloned().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.adapters.is_empty()
    }
}
