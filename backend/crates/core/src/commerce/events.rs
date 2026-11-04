//! Medição mínima: visualização e clique em oferta.
//!
//! O evento guarda o que a medição precisa e nada que identifique quem navega: tipo, componente, loja,
//! referência da oferta, situação dela, tipo de link, programa, lugar da página, canal de aquisição e
//! horário arredondado ao minuto. Não há IP, user agent, cookie, identificador de sessão, endereço de
//! origem nem texto livre. O destino e a situação da oferta saem do catálogo do servidor, nunca do
//! pedido. Clique não é venda: conversões só entram pelo relatório da rede (`conversions`).

use serde::Deserialize;

use crate::catalog::Catalog;
use crate::domain::enums::string_enum;

use super::channel::TrafficChannel;
use super::links::{LinkKind, is_offer_ref, offer_ref, resolve};
use super::policy::{CommercialPolicy, Credentials};

/// Eventos por pedido.
pub const MAX_EVENTS_PER_BATCH: usize = 20;
/// Tamanho máximo do corpo de um pedido de eventos.
pub const MAX_BATCH_BYTES: usize = 8 * 1024;
const MICROS_PER_MINUTE: i64 = 60_000_000;

string_enum!(EventKind {
    OfferView => "offer_view",
    OfferClick => "offer_click",
});

string_enum!(
    /// Onde a oferta apareceu.
    Placement {
        ComponentDetail => "component_detail",
        Recommendation => "recommendation",
    }
);

string_enum!(
    /// Situação da oferta no catálogo do servidor quando o evento chegou. `Withdrawn`: a oferta saiu do
    /// catálogo depois que a página foi aberta.
    OfferState {
        Active => "active",
        Stale => "stale",
        Unavailable => "unavailable",
        Withdrawn => "withdrawn",
    }
);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventInput {
    pub kind: EventKind,
    pub offer_ref: String,
    pub component_id: String,
    pub store: String,
    pub placement: Placement,
    pub channel: TrafficChannel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedEvent {
    /// Horário do servidor, arredondado para baixo ao minuto.
    pub occurred_at_micros: i64,
    pub kind: EventKind,
    pub component_id: String,
    pub store: String,
    pub offer_ref: String,
    pub offer_state: OfferState,
    pub link_kind: LinkKind,
    pub program: Option<String>,
    pub placement: Placement,
    pub channel: TrafficChannel,
    pub catalog_version: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventError {
    /// Corpo que não é o JSON esperado, com campo a mais ou a menos.
    Malformed(String),
    Empty,
    TooMany,
    Invalid {
        index: usize,
        message: String,
    },
    UnknownComponent {
        index: usize,
    },
    UnknownStore {
        index: usize,
    },
}

impl std::fmt::Display for EventError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Malformed(message) => write!(formatter, "corpo inválido: {message}"),
            Self::Empty => formatter.write_str("events precisa ter ao menos um evento"),
            Self::TooMany => write!(
                formatter,
                "events aceita no máximo {MAX_EVENTS_PER_BATCH} eventos por pedido"
            ),
            Self::Invalid { index, message } => write!(formatter, "events[{index}]: {message}"),
            Self::UnknownComponent { index } => {
                write!(
                    formatter,
                    "events[{index}].component_id não está no catálogo"
                )
            }
            Self::UnknownStore { index } => {
                write!(
                    formatter,
                    "events[{index}].store não é uma loja do catálogo"
                )
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBatch {
    events: Vec<RawEvent>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawEvent {
    #[serde(rename = "type")]
    kind: String,
    offer_ref: String,
    component_id: String,
    store: String,
    placement: String,
    channel: String,
}

/// Lê um lote de eventos. Campos fora do formato são recusados, para que nada além do previsto chegue.
pub fn parse_batch(body: &[u8]) -> Result<Vec<EventInput>, EventError> {
    let batch: RawBatch =
        serde_json::from_slice(body).map_err(|error| EventError::Malformed(error.to_string()))?;
    if batch.events.is_empty() {
        return Err(EventError::Empty);
    }
    if batch.events.len() > MAX_EVENTS_PER_BATCH {
        return Err(EventError::TooMany);
    }
    batch
        .events
        .into_iter()
        .enumerate()
        .map(|(index, raw)| {
            let invalid = |message: &str| EventError::Invalid {
                index,
                message: message.to_owned(),
            };
            let kind = EventKind::parse(&raw.kind)
                .ok_or_else(|| invalid("type deve ser offer_view ou offer_click"))?;
            if !is_offer_ref(&raw.offer_ref) {
                return Err(invalid("offer_ref fora do formato"));
            }
            if raw.component_id.is_empty() || raw.component_id.len() > 200 {
                return Err(invalid("component_id deve ter de 1 a 200 caracteres"));
            }
            if raw.store.is_empty() || raw.store.len() > 100 {
                return Err(invalid("store deve ter de 1 a 100 caracteres"));
            }
            let placement = Placement::parse(&raw.placement)
                .ok_or_else(|| invalid("placement deve ser component_detail ou recommendation"))?;
            let channel = TrafficChannel::parse(&raw.channel)
                .filter(|channel| channel.is_visit_channel())
                .ok_or_else(|| invalid("channel fora da lista de canais de visita"))?;
            Ok(EventInput {
                kind,
                offer_ref: raw.offer_ref,
                component_id: raw.component_id,
                store: raw.store,
                placement,
                channel,
            })
        })
        .collect()
}

/// Confere o evento contra o catálogo servido e completa o que vem do servidor: situação da oferta, tipo
/// de link e programa, pelas mesmas regras que montaram o link mostrado.
pub fn resolve_event(
    index: usize,
    input: EventInput,
    catalog: &Catalog,
    policy: &CommercialPolicy,
    credentials: &Credentials,
    now_utc_micros: i64,
    catalog_version: Option<i64>,
) -> Result<RecordedEvent, EventError> {
    if catalog.component_by_id(&input.component_id).is_none() {
        return Err(EventError::UnknownComponent { index });
    }
    let known_store = policy.store(&input.store).is_some()
        || catalog
            .prices
            .iter()
            .any(|price| price.store == input.store);
    if !known_store {
        return Err(EventError::UnknownStore { index });
    }
    let offer = catalog
        .prices_of(&input.component_id)
        .find(|price| price.store == input.store && offer_ref(price) == input.offer_ref);
    let (offer_state, link_kind, program) = match offer {
        None => (OfferState::Withdrawn, LinkKind::None, None),
        Some(price) => {
            let state = if price.in_stock == Some(false) {
                OfferState::Unavailable
            } else if catalog.is_price_stale(price, now_utc_micros) {
                OfferState::Stale
            } else {
                OfferState::Active
            };
            match resolve(policy, credentials, price, None) {
                Ok(link) => {
                    let (_, kind, program) = link.choose(input.channel);
                    (state, kind, program.map(str::to_owned))
                }
                Err(_) => (state, LinkKind::None, None),
            }
        }
    };
    Ok(RecordedEvent {
        occurred_at_micros: now_utc_micros - now_utc_micros.rem_euclid(MICROS_PER_MINUTE),
        kind: input.kind,
        component_id: input.component_id,
        store: input.store,
        offer_ref: input.offer_ref,
        offer_state,
        link_kind,
        program,
        placement: input.placement,
        channel: input.channel,
        catalog_version,
    })
}
