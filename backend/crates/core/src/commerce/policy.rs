//! Política comercial: lojas, fontes de dados de preço e programas de afiliados.
//!
//! As regras de cada fornecedor ficam em `data/commercial_policy.json`, revisado pelo proprietário, e não
//! espalhadas pelo código. Regra que a documentação oficial não confirma vale `"unknown"`, e regra
//! desconhecida impede a ativação: uma fonte ou um programa só fica `active` com todas as regras
//! conhecidas e ao menos uma evidência confirmada em página oficial.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::Deserialize;
use serde_json::Value;

use crate::domain::enums::{OfferOrigin, string_enum};
use crate::py::datetime::is_canonical_date;
use crate::py::text::is_blank;

use super::channel::TrafficChannel;

/// Versão do formato do arquivo de política.
pub const POLICY_FORMAT_VERSION: u32 = 1;
/// Fonte da coleta manual (C-02). As linhas antigas do banco são dela.
pub const MANUAL_SOURCE: &str = "manual";
const MICROS_PER_HOUR: i64 = 3_600_000_000;

string_enum!(
    /// Situação de uma fonte de preços. Só `Active` alimenta o catálogo.
    SourceStatus {
        Active => "active",
        PendingApproval => "pending_approval",
        Unavailable => "unavailable",
        Unknown => "unknown",
    }
);

string_enum!(
    /// Situação do Montaê num programa de afiliados. Só `Active` gera link de afiliado.
    ProgramStatus {
        NotEnrolled => "not_enrolled",
        Applied => "applied",
        Active => "active",
        Suspended => "suspended",
        Ineligible => "ineligible",
    }
);

string_enum!(
    /// Grau de certeza de uma evidência. `Confirmed`: lida em página oficial na data. `Unconfirmed`: a
    /// página oficial recusou leitura ou não trata do ponto. `Secondary`: só em fonte de terceiros, sem
    /// valor de prova.
    Certainty {
        Confirmed => "confirmed",
        Unconfirmed => "unconfirmed",
        Secondary => "secondary",
    }
);

string_enum!(
    /// Regra de um programa para um canal de aquisição de tráfego.
    TrafficRule {
        Permitted => "permitted",
        Prohibited => "prohibited",
        Conditional => "conditional",
        Unclear => "unclear",
    }
);

/// Regra conhecida ou ainda não confirmada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rule<T> {
    Known(T),
    Unknown,
}

impl<T> Rule<T> {
    pub const fn known(&self) -> Option<&T> {
        match self {
            Self::Known(value) => Some(value),
            Self::Unknown => None,
        }
    }

    pub const fn is_known(&self) -> bool {
        matches!(self, Self::Known(_))
    }
}

/// Permissão de uso dada pelo fornecedor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Permission {
    Allowed,
    Forbidden,
}

/// Por quanto tempo o dado pode ficar guardado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Storage {
    Unlimited,
    MaxHours(u32),
}

/// Regras de licença de uma fonte de dados.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataRules {
    /// Por quantas horas um preço pode ser exibido depois de verificado.
    pub cache_hours: Rule<u32>,
    /// Por quanto tempo o valor do preço pode ficar guardado.
    pub price_storage: Rule<Storage>,
    /// Por quanto tempo os metadados (identificador na loja, URL, vínculo com o componente) podem ficar.
    pub metadata_storage: Rule<Storage>,
    pub public_display: Rule<Permission>,
    /// Se a série de preços pode ser guardada e mostrada.
    pub price_history: Rule<Permission>,
    pub image_storage: Rule<Permission>,
    /// Intervalo máximo entre atualizações exigido pela fonte; `None` sem exigência.
    pub refresh_hours: Rule<Option<u32>>,
    /// Texto de atribuição obrigatório ao lado do dado; `None` sem exigência.
    pub attribution: Rule<Option<String>>,
    /// Se o dado pode sair do Montaê em arquivo aberto (exportação versionada).
    pub redistribution: Rule<Permission>,
}

impl DataRules {
    fn all_known(&self) -> bool {
        self.cache_hours.is_known()
            && self.price_storage.is_known()
            && self.metadata_storage.is_known()
            && self.public_display.is_known()
            && self.price_history.is_known()
            && self.image_storage.is_known()
            && self.refresh_hours.is_known()
            && self.attribution.is_known()
            && self.redistribution.is_known()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    /// Página oficial (`https://`) ou documento do repositório (`docs/`).
    pub reference: String,
    pub consulted_at: String,
    pub excerpt: String,
    pub certainty: Certainty,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataSource {
    pub key: String,
    pub name: String,
    pub origin: OfferOrigin,
    pub status: SourceStatus,
    pub stores: Vec<String>,
    pub rules: DataRules,
    pub evidence: Vec<Evidence>,
    pub notes: Option<String>,
}

/// Como o link de afiliado é formado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkFormat {
    /// Parâmetro acrescentado à URL da loja, como o `tag` da Amazon.
    QueryTag { param: String },
    /// Deeplink da Awin: `cread.php` com o anunciante, o publisher e a URL de destino.
    AwinDeeplink { advertiser_id: String },
    /// O link vem pronto da rede, por oferta (`affiliate_url`).
    Provided,
    /// Formato não confirmado: o programa não pode ser ativado.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub key: String,
    pub name: String,
    pub network: String,
    pub stores: Vec<String>,
    pub status: ProgramStatus,
    pub format: LinkFormat,
    /// Domínios para onde o link de afiliado pode apontar.
    pub hosts: Vec<String>,
    /// Variável de ambiente com o identificador do Montaê no programa. Nunca no arquivo nem no Git.
    pub credential_env: Option<String>,
    /// Parâmetro de campanha aceito pelo programa; `None`: campanha não permitida.
    pub campaign_param: Option<String>,
    pub disclosure: Option<String>,
    /// Com o programa ativo, preço manual das lojas dele deixa de ser exibido (Amazon: só link ou API).
    pub requires_official_prices: bool,
    pub traffic: BTreeMap<TrafficChannel, TrafficRule>,
    pub evidence: Vec<Evidence>,
    pub notes: Option<String>,
}

impl Program {
    pub fn traffic_rule(&self, channel: TrafficChannel) -> TrafficRule {
        self.traffic
            .get(&channel)
            .copied()
            .unwrap_or(TrafficRule::Unclear)
    }

    /// Canais em que o link de afiliado pode ser usado: só os expressamente permitidos.
    pub fn permitted_channels(&self) -> Vec<TrafficChannel> {
        self.traffic
            .iter()
            .filter(|(_, rule)| **rule == TrafficRule::Permitted)
            .map(|(channel, _)| *channel)
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreRules {
    pub name: String,
    /// Domínios aceitos para o link direto da loja; comparação exata, sem subdomínio implícito.
    pub hosts: Vec<String>,
}

/// Política validada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommercialPolicy {
    pub reviewed_at: String,
    pub stores: Vec<StoreRules>,
    pub sources: Vec<DataSource>,
    pub programs: Vec<Program>,
}

/// Erro de leitura ou validação da política, com o caminho do campo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyError(pub String);

impl std::fmt::Display for PolicyError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for PolicyError {}

fn fail<T>(message: impl Into<String>) -> Result<T, PolicyError> {
    Err(PolicyError(message.into()))
}

impl CommercialPolicy {
    /// Lê e valida o JSON da política.
    pub fn from_json(text: &str) -> Result<Self, PolicyError> {
        let raw: RawPolicy = serde_json::from_str(text)
            .map_err(|error| PolicyError(format!("commercial policy: {error}")))?;
        raw.validate()
    }

    /// Política sem lojas, fontes nem programas: nenhum link é emitido e só a coleta manual existe.
    /// Serve aos testes que não tratam de comércio.
    pub fn empty() -> Self {
        Self {
            reviewed_at: "2026-11-04".to_owned(),
            stores: Vec::new(),
            sources: Vec::new(),
            programs: Vec::new(),
        }
    }

    pub fn store(&self, name: &str) -> Option<&StoreRules> {
        self.stores.iter().find(|store| store.name == name)
    }

    pub fn source(&self, key: &str) -> Option<&DataSource> {
        self.sources.iter().find(|source| source.key == key)
    }

    pub fn program(&self, key: &str) -> Option<&Program> {
        self.programs.iter().find(|program| program.key == key)
    }

    /// Programa ativo que cobre a loja, se houver.
    pub fn active_program_for(&self, store: &str) -> Option<&Program> {
        self.programs.iter().find(|program| {
            program.status == ProgramStatus::Active && program.stores.iter().any(|s| s == store)
        })
    }

    /// Fonte ativa com a origem dada; recusa fonte inexistente, inativa ou de outra origem. É a
    /// verificação que o worker faz antes de aceitar um adaptador.
    pub fn active_source(
        &self,
        key: &str,
        origin: OfferOrigin,
    ) -> Result<&DataSource, PolicyError> {
        let Some(source) = self.source(key) else {
            return fail(format!("source {key:?} is not in the commercial policy"));
        };
        if source.status != SourceStatus::Active {
            return fail(format!(
                "source {key:?} is {}, not active",
                source.status.as_str()
            ));
        }
        if source.origin != origin {
            return fail(format!(
                "source {key:?} has origin {}, not {}",
                source.origin.as_str(),
                origin.as_str()
            ));
        }
        Ok(source)
    }

    /// Se a série de preços da fonte pode ser guardada. Regra desconhecida ou fonte ausente: não.
    pub fn history_allowed(&self, source_key: &str) -> bool {
        self.source(source_key)
            .is_some_and(|source| source.rules.price_history == Rule::Known(Permission::Allowed))
    }

    /// Se o dado da fonte pode ir para a exportação versionada. Regra desconhecida ou fonte ausente: não.
    pub fn redistribution_allowed(&self, source_key: &str) -> bool {
        self.source(source_key)
            .is_some_and(|source| source.rules.redistribution == Rule::Known(Permission::Allowed))
    }

    /// Validade de exibição de cada fonte oficial com regra conhecida, em microssegundos. A coleta manual
    /// segue `max_price_age_days` do catálogo (C-02).
    pub fn display_validity(&self) -> HashMap<String, i64> {
        self.sources
            .iter()
            .filter(|source| source.origin.is_official())
            .filter_map(|source| {
                let hours = source.rules.cache_hours.known()?;
                Some((source.key.clone(), i64::from(*hours) * MICROS_PER_HOUR))
            })
            .collect()
    }

    /// Prazo de guarda do valor do preço; `None` sem limite. Fonte ausente ou regra desconhecida: zero,
    /// ou seja, nada pode ficar guardado.
    pub fn price_storage_micros(&self, source_key: &str) -> Option<i64> {
        match self
            .source(source_key)
            .map(|source| &source.rules.price_storage)
        {
            Some(Rule::Known(Storage::Unlimited)) => None,
            Some(Rule::Known(Storage::MaxHours(hours))) => {
                Some(i64::from(*hours) * MICROS_PER_HOUR)
            }
            Some(Rule::Unknown) | None => Some(0),
        }
    }

    /// Se preço de coleta manual da loja pode aparecer. Deixa de poder quando um programa ativo da loja
    /// exige preço de fonte oficial (Amazon).
    pub fn manual_prices_allowed(&self, store: &str) -> bool {
        !self.programs.iter().any(|program| {
            program.status == ProgramStatus::Active
                && program.requires_official_prices
                && program.stores.iter().any(|s| s == store)
        })
    }
}

/// Identificadores do Montaê nos programas, lidos do ambiente. O valor nunca aparece em log.
#[derive(Clone, Default)]
pub struct Credentials {
    values: HashMap<String, String>,
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Credentials")
            .field("names", &self.values.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl Credentials {
    /// Lê a credencial de cada programa da política. Valor vazio ou fora do formato é ignorado e listado
    /// em `invalid`, sem o valor.
    pub fn from_lookup(
        policy: &CommercialPolicy,
        lookup: impl Fn(&str) -> Option<String>,
    ) -> (Self, Vec<String>) {
        let mut values = HashMap::new();
        let mut invalid = Vec::new();
        for name in policy
            .programs
            .iter()
            .filter_map(|program| program.credential_env.as_deref())
        {
            let Some(value) = lookup(name) else { continue };
            let value = value.trim().to_owned();
            if is_credential(&value) {
                values.insert(name.to_owned(), value);
            } else {
                invalid.push(name.to_owned());
            }
        }
        (Self { values }, invalid)
    }

    /// Para os testes: credenciais dadas diretamente.
    pub fn from_pairs<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        Self {
            values: pairs
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
        }
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }
}

fn is_credential(value: &str) -> bool {
    (1..=64).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

pub(crate) fn is_key(value: &str) -> bool {
    let bytes = value.as_bytes();
    (1..=64).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase() | bytes[0].is_ascii_digit()
        && bytes.iter().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_')
        })
}

/// Nome de host em minúsculas, com ao menos dois rótulos, sem porta nem caractere fora de `[a-z0-9-.]`.
pub(crate) fn is_host(value: &str) -> bool {
    let labels: Vec<&str> = value.split('.').collect();
    value.len() <= 253
        && labels.len() >= 2
        && labels.iter().all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        })
}

fn is_param(value: &str) -> bool {
    (1..=32).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

fn is_env_name(value: &str) -> bool {
    value.len() <= 64
        && value.starts_with("MONTADOR_")
        && value.len() > "MONTADOR_".len()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
}

// Formato bruto do arquivo. Campos desconhecidos são recusados.

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPolicy {
    format_version: u32,
    reviewed_at: String,
    stores: Vec<RawStore>,
    sources: Vec<RawSource>,
    programs: Vec<RawProgram>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStore {
    name: String,
    hosts: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSource {
    key: String,
    name: String,
    origin: String,
    status: String,
    stores: Vec<String>,
    rules: RawRules,
    evidence: Vec<RawEvidence>,
    #[serde(default)]
    notes: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRules {
    cache_hours: Value,
    price_storage: Value,
    metadata_storage: Value,
    public_display: Value,
    price_history: Value,
    image_storage: Value,
    refresh_hours: Value,
    attribution: Value,
    redistribution: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawEvidence {
    reference: String,
    consulted_at: String,
    excerpt: String,
    certainty: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProgram {
    key: String,
    name: String,
    network: String,
    stores: Vec<String>,
    status: String,
    link: RawLink,
    disclosure: Option<String>,
    requires_official_prices: bool,
    traffic: BTreeMap<String, String>,
    evidence: Vec<RawEvidence>,
    #[serde(default)]
    notes: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLink {
    kind: String,
    hosts: Vec<String>,
    credential_env: Option<String>,
    #[serde(default)]
    param: Option<String>,
    #[serde(default)]
    advertiser_id: Option<String>,
    campaign_param: Option<String>,
}

const UNKNOWN: &str = "unknown";

fn is_unknown(value: &Value) -> bool {
    value.as_str() == Some(UNKNOWN)
}

fn hours_rule(value: &Value, context: &str) -> Result<Rule<u32>, PolicyError> {
    if is_unknown(value) {
        return Ok(Rule::Unknown);
    }
    match value.as_u64().and_then(|hours| u32::try_from(hours).ok()) {
        Some(hours) if hours > 0 => Ok(Rule::Known(hours)),
        _ => fail(format!(
            "{context} must be a positive number of hours or \"unknown\""
        )),
    }
}

fn optional_hours_rule(value: &Value, context: &str) -> Result<Rule<Option<u32>>, PolicyError> {
    if value.is_null() {
        return Ok(Rule::Known(None));
    }
    Ok(match hours_rule(value, context)? {
        Rule::Known(hours) => Rule::Known(Some(hours)),
        Rule::Unknown => Rule::Unknown,
    })
}

fn storage_rule(value: &Value, context: &str) -> Result<Rule<Storage>, PolicyError> {
    if is_unknown(value) {
        return Ok(Rule::Unknown);
    }
    if value.as_str() == Some("unlimited") {
        return Ok(Rule::Known(Storage::Unlimited));
    }
    if let Some(object) = value.as_object()
        && object.len() == 1
        && let Some(hours) = object
            .get("max_hours")
            .and_then(Value::as_u64)
            .and_then(|hours| u32::try_from(hours).ok())
        && hours > 0
    {
        return Ok(Rule::Known(Storage::MaxHours(hours)));
    }
    fail(format!(
        "{context} must be \"unlimited\", {{\"max_hours\": n}} or \"unknown\""
    ))
}

fn permission_rule(value: &Value, context: &str) -> Result<Rule<Permission>, PolicyError> {
    match value.as_str() {
        Some(UNKNOWN) => Ok(Rule::Unknown),
        Some("allowed") => Ok(Rule::Known(Permission::Allowed)),
        Some("forbidden") => Ok(Rule::Known(Permission::Forbidden)),
        _ => fail(format!(
            "{context} must be \"allowed\", \"forbidden\" or \"unknown\""
        )),
    }
}

fn text_rule(value: &Value, context: &str) -> Result<Rule<Option<String>>, PolicyError> {
    match value {
        Value::Null => Ok(Rule::Known(None)),
        Value::String(text) if text == UNKNOWN => Ok(Rule::Unknown),
        Value::String(text) if !is_blank(text) => Ok(Rule::Known(Some(text.clone()))),
        _ => fail(format!("{context} must be null, a text or \"unknown\"")),
    }
}

fn required_text(value: &str, context: &str) -> Result<String, PolicyError> {
    if is_blank(value) {
        return fail(format!("{context} must be a non-empty string"));
    }
    Ok(value.to_owned())
}

fn optional_text(value: Option<String>, context: &str) -> Result<Option<String>, PolicyError> {
    value.map(|text| required_text(&text, context)).transpose()
}

fn hosts(values: Vec<String>, context: &str) -> Result<Vec<String>, PolicyError> {
    let mut seen = HashSet::new();
    for (index, host) in values.iter().enumerate() {
        if !is_host(host) {
            return fail(format!(
                "{context}[{index}] must be a lowercase host name without port"
            ));
        }
        if !seen.insert(host.as_str()) {
            return fail(format!("{context}[{index}] is duplicated: {host}"));
        }
    }
    Ok(values)
}

fn evidence(values: Vec<RawEvidence>, context: &str) -> Result<Vec<Evidence>, PolicyError> {
    if values.is_empty() {
        return fail(format!("{context} must list at least one evidence"));
    }
    values
        .into_iter()
        .enumerate()
        .map(|(index, raw)| {
            let context = format!("{context}[{index}]");
            let reference_ok = raw.reference.starts_with("https://") && raw.reference.len() > 12
                || raw.reference.starts_with("docs/");
            if !reference_ok {
                return fail(format!(
                    "{context}.reference must be an https:// page or a docs/ document"
                ));
            }
            if !is_canonical_date(&raw.consulted_at) {
                return fail(format!("{context}.consulted_at must be a YYYY-MM-DD date"));
            }
            let Some(certainty) = Certainty::parse(&raw.certainty) else {
                return fail(format!(
                    "{context}.certainty must be confirmed, unconfirmed or secondary"
                ));
            };
            Ok(Evidence {
                reference: raw.reference,
                consulted_at: raw.consulted_at,
                excerpt: required_text(&raw.excerpt, &format!("{context}.excerpt"))?,
                certainty,
            })
        })
        .collect()
}

fn has_confirmed(evidence: &[Evidence]) -> bool {
    evidence
        .iter()
        .any(|item| item.certainty == Certainty::Confirmed)
}

fn known_stores(
    stores: &[String],
    names: &HashSet<&str>,
    context: &str,
) -> Result<(), PolicyError> {
    if stores.is_empty() {
        return fail(format!("{context} must list at least one store"));
    }
    for (index, store) in stores.iter().enumerate() {
        if !names.contains(store.as_str()) {
            return fail(format!(
                "{context}[{index}] is not a store of the policy: {store}"
            ));
        }
    }
    Ok(())
}

impl RawPolicy {
    fn validate(self) -> Result<CommercialPolicy, PolicyError> {
        if self.format_version != POLICY_FORMAT_VERSION {
            return fail(format!(
                "commercial policy format_version must be {POLICY_FORMAT_VERSION}"
            ));
        }
        if !is_canonical_date(&self.reviewed_at) {
            return fail("commercial policy reviewed_at must be a YYYY-MM-DD date");
        }

        let mut stores = Vec::with_capacity(self.stores.len());
        let mut store_names = HashSet::new();
        for (index, raw) in self.stores.into_iter().enumerate() {
            let context = format!("stores[{index}]");
            let name = required_text(&raw.name, &format!("{context}.name"))?;
            if !store_names.insert(name.clone()) {
                return fail(format!("{context}.name is duplicated: {name}"));
            }
            let hosts = hosts(raw.hosts, &format!("{context}.hosts"))?;
            if hosts.is_empty() {
                return fail(format!("{context}.hosts must list at least one host"));
            }
            stores.push(StoreRules { name, hosts });
        }
        let names: HashSet<&str> = store_names.iter().map(String::as_str).collect();

        let mut sources = Vec::with_capacity(self.sources.len());
        let mut source_keys = HashSet::new();
        for (index, raw) in self.sources.into_iter().enumerate() {
            let source = raw.validate(&format!("sources[{index}]"), &names)?;
            if !source_keys.insert(source.key.clone()) {
                return fail(format!(
                    "sources[{index}].key is duplicated: {}",
                    source.key
                ));
            }
            sources.push(source);
        }
        match sources.iter().find(|source| source.key == MANUAL_SOURCE) {
            Some(source) if source.origin == OfferOrigin::Manual => {}
            Some(_) => return fail("source \"manual\" must have origin manual"),
            None => return fail("commercial policy must declare the \"manual\" source"),
        }

        let mut programs = Vec::with_capacity(self.programs.len());
        let mut program_keys = HashSet::new();
        for (index, raw) in self.programs.into_iter().enumerate() {
            let program = raw.validate(&format!("programs[{index}]"), &names)?;
            if !program_keys.insert(program.key.clone()) {
                return fail(format!(
                    "programs[{index}].key is duplicated: {}",
                    program.key
                ));
            }
            programs.push(program);
        }
        for store in &stores {
            let active = programs
                .iter()
                .filter(|program| {
                    program.status == ProgramStatus::Active && program.stores.contains(&store.name)
                })
                .count();
            if active > 1 {
                return fail(format!(
                    "store {} has more than one active affiliate program",
                    store.name
                ));
            }
        }

        Ok(CommercialPolicy {
            reviewed_at: self.reviewed_at,
            stores,
            sources,
            programs,
        })
    }
}

impl RawSource {
    fn validate(self, context: &str, stores: &HashSet<&str>) -> Result<DataSource, PolicyError> {
        if !is_key(&self.key) {
            return fail(format!(
                "{context}.key must match [a-z0-9][a-z0-9_-]{{0,63}}"
            ));
        }
        let Some(origin) = OfferOrigin::parse(&self.origin) else {
            return fail(format!("{context}.origin must be manual, api or feed"));
        };
        let Some(status) = SourceStatus::parse(&self.status) else {
            return fail(format!(
                "{context}.status must be active, pending_approval, unavailable or unknown"
            ));
        };
        known_stores(&self.stores, stores, &format!("{context}.stores"))?;
        let rules_context = format!("{context}.rules");
        let raw = &self.rules;
        let rules = DataRules {
            cache_hours: hours_rule(&raw.cache_hours, &format!("{rules_context}.cache_hours"))?,
            price_storage: storage_rule(
                &raw.price_storage,
                &format!("{rules_context}.price_storage"),
            )?,
            metadata_storage: storage_rule(
                &raw.metadata_storage,
                &format!("{rules_context}.metadata_storage"),
            )?,
            public_display: permission_rule(
                &raw.public_display,
                &format!("{rules_context}.public_display"),
            )?,
            price_history: permission_rule(
                &raw.price_history,
                &format!("{rules_context}.price_history"),
            )?,
            image_storage: permission_rule(
                &raw.image_storage,
                &format!("{rules_context}.image_storage"),
            )?,
            refresh_hours: optional_hours_rule(
                &raw.refresh_hours,
                &format!("{rules_context}.refresh_hours"),
            )?,
            attribution: text_rule(&raw.attribution, &format!("{rules_context}.attribution"))?,
            redistribution: permission_rule(
                &raw.redistribution,
                &format!("{rules_context}.redistribution"),
            )?,
        };
        // Histórico só cresce (RF-21): guardar a série exige poder guardar o preço sem prazo.
        if rules.price_history == Rule::Known(Permission::Allowed)
            && matches!(rules.price_storage, Rule::Known(Storage::MaxHours(_)))
        {
            return fail(format!(
                "{rules_context}: price_history allowed requires price_storage unlimited"
            ));
        }
        let evidence = evidence(self.evidence, &format!("{context}.evidence"))?;
        if status == SourceStatus::Active {
            if !rules.all_known() {
                return fail(format!(
                    "{context}: an active source must have every rule known"
                ));
            }
            if !has_confirmed(&evidence) {
                return fail(format!(
                    "{context}: an active source needs a confirmed evidence"
                ));
            }
        }
        Ok(DataSource {
            name: required_text(&self.name, &format!("{context}.name"))?,
            notes: optional_text(self.notes, &format!("{context}.notes"))?,
            key: self.key,
            origin,
            status,
            stores: self.stores,
            rules,
            evidence,
        })
    }
}

impl RawProgram {
    fn validate(self, context: &str, stores: &HashSet<&str>) -> Result<Program, PolicyError> {
        if !is_key(&self.key) {
            return fail(format!(
                "{context}.key must match [a-z0-9][a-z0-9_-]{{0,63}}"
            ));
        }
        let Some(status) = ProgramStatus::parse(&self.status) else {
            return fail(format!(
                "{context}.status must be not_enrolled, applied, active, suspended or ineligible"
            ));
        };
        known_stores(&self.stores, stores, &format!("{context}.stores"))?;
        let link_context = format!("{context}.link");
        let link = self.link;
        let format = match link.kind.as_str() {
            "query_tag" => {
                let Some(param) = link.param.clone().filter(|param| is_param(param)) else {
                    return fail(format!(
                        "{link_context}.param must be a lowercase parameter"
                    ));
                };
                LinkFormat::QueryTag { param }
            }
            "awin_deeplink" => {
                let Some(advertiser_id) = link.advertiser_id.clone().filter(|id| {
                    !id.is_empty() && id.len() <= 16 && id.bytes().all(|b| b.is_ascii_digit())
                }) else {
                    return fail(format!("{link_context}.advertiser_id must be digits"));
                };
                LinkFormat::AwinDeeplink { advertiser_id }
            }
            "provided" => LinkFormat::Provided,
            UNKNOWN => LinkFormat::Unknown,
            _ => {
                return fail(format!(
                    "{link_context}.kind must be query_tag, awin_deeplink, provided or unknown"
                ));
            }
        };
        if !matches!(format, LinkFormat::QueryTag { .. }) && link.param.is_some() {
            return fail(format!("{link_context}.param is only for query_tag"));
        }
        if !matches!(format, LinkFormat::AwinDeeplink { .. }) && link.advertiser_id.is_some() {
            return fail(format!(
                "{link_context}.advertiser_id is only for awin_deeplink"
            ));
        }
        let hosts = hosts(link.hosts, &format!("{link_context}.hosts"))?;
        if let Some(name) = &link.credential_env
            && !is_env_name(name)
        {
            return fail(format!(
                "{link_context}.credential_env must be a MONTADOR_* variable name"
            ));
        }
        if let Some(param) = &link.campaign_param
            && !is_param(param)
        {
            return fail(format!(
                "{link_context}.campaign_param must be a lowercase parameter"
            ));
        }

        let mut traffic = BTreeMap::new();
        for (name, rule) in &self.traffic {
            let Some(channel) =
                TrafficChannel::parse(name).filter(|channel| channel.is_policy_channel())
            else {
                return fail(format!("{context}.traffic has an unknown channel: {name}"));
            };
            let Some(rule) = TrafficRule::parse(rule) else {
                return fail(format!(
                    "{context}.traffic.{name} must be permitted, prohibited, conditional or unclear"
                ));
            };
            traffic.insert(channel, rule);
        }
        for channel in TrafficChannel::POLICY {
            if !traffic.contains_key(channel) {
                return fail(format!(
                    "{context}.traffic must state the rule for {}",
                    channel.as_str()
                ));
            }
        }

        let disclosure = optional_text(self.disclosure, &format!("{context}.disclosure"))?;
        let evidence = evidence(self.evidence, &format!("{context}.evidence"))?;
        if status == ProgramStatus::Active {
            let buildable = match &format {
                LinkFormat::QueryTag { .. } | LinkFormat::AwinDeeplink { .. } => {
                    link.credential_env.is_some()
                }
                LinkFormat::Provided => true,
                LinkFormat::Unknown => false,
            };
            if !buildable {
                return fail(format!(
                    "{context}: an active program needs a known link format and its credential"
                ));
            }
            if hosts.is_empty() {
                return fail(format!("{context}: an active program needs its link hosts"));
            }
            if disclosure.is_none() {
                return fail(format!("{context}: an active program needs its disclosure"));
            }
            if !has_confirmed(&evidence) {
                return fail(format!(
                    "{context}: an active program needs a confirmed evidence"
                ));
            }
        }

        Ok(Program {
            name: required_text(&self.name, &format!("{context}.name"))?,
            network: required_text(&self.network, &format!("{context}.network"))?,
            notes: optional_text(self.notes, &format!("{context}.notes"))?,
            key: self.key,
            stores: self.stores,
            status,
            format,
            hosts,
            credential_env: link.credential_env,
            campaign_param: link.campaign_param,
            disclosure,
            requires_official_prices: self.requires_official_prices,
            traffic,
            evidence,
        })
    }
}
