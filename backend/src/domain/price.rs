use super::enums::Currency;
use crate::py::datetime::from_iso_format;
use crate::py::text::is_blank;
use crate::py::url::scheme_and_netloc;

/// Tamanho máximo de um id de preço, que aparece em `/r/{price_id}`.
pub const MAX_PRICE_ID_LEN: usize = 120;

/// Valor monetário exato, em centavos inteiros. Moedas diferentes nunca são somadas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Money {
    pub amount_cents: u128,
    pub currency: Currency,
}

impl Money {
    pub const fn new(amount_cents: u128, currency: Currency) -> Self {
        Self {
            amount_cents,
            currency,
        }
    }

    pub fn checked_add(self, other: Self) -> Result<Self, String> {
        if self.currency != other.currency {
            return Err("cannot add money values in different currencies".to_owned());
        }
        Ok(Self::new(
            self.amount_cents + other.amount_cents,
            self.currency,
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriceRecord {
    /// Id estável do registro, usado no redirecionamento `/r/{price_id}`. No formato 2 do catálogo
    /// ele é explícito; no formato 1 e em registros construídos em código, deriva de componente e loja.
    pub id: String,
    pub component_id: String,
    pub store: String,
    pub price_cents: u64,
    pub last_updated_iso8601: String,
    pub source: String,
    pub currency: Currency,
    pub url: Option<String>,
    pub affiliate_url: Option<String>,
    pub in_stock: Option<bool>,
    pub shipping_available: Option<bool>,
    pub shipping_note: Option<String>,
    pub note: Option<String>,
    /// Instante de observação em UTC, calculado na construção. `None` significa não avaliável.
    observed_utc_micros: Option<i64>,
}

impl PriceRecord {
    pub fn new(
        component_id: impl Into<String>,
        store: impl Into<String>,
        price_cents: u64,
        currency: Currency,
        last_updated_iso8601: impl Into<String>,
        source: impl Into<String>,
    ) -> Self {
        let component_id = component_id.into();
        let store = store.into();
        let last_updated_iso8601 = last_updated_iso8601.into();
        let observed_utc_micros = parse_utc_micros(&last_updated_iso8601);
        Self {
            id: derived_price_id(&component_id, &store),
            component_id,
            store,
            price_cents,
            last_updated_iso8601,
            source: source.into(),
            currency,
            url: None,
            affiliate_url: None,
            in_stock: None,
            shipping_available: None,
            shipping_note: None,
            note: None,
            observed_utc_micros,
        }
    }

    pub const fn observed_utc_micros(&self) -> Option<i64> {
        self.observed_utc_micros
    }

    /// Deriva de `affiliate_url`: uma URL de anúncio nunca marca o registro como afiliado.
    pub const fn affiliate(&self) -> bool {
        self.affiliate_url.is_some()
    }

    pub fn validate(&self) -> Result<(), String> {
        for (field, value) in [
            ("component_id", &self.component_id),
            ("store", &self.store),
            ("last_updated_iso8601", &self.last_updated_iso8601),
            ("source", &self.source),
        ] {
            if is_blank(value) {
                return Err(format!("price {field} must be a non-empty string"));
            }
        }
        if !is_valid_price_id(&self.id) {
            return Err(format!(
                "price id {:?} must use lowercase letters, digits and single hyphens, up to {MAX_PRICE_ID_LEN} characters",
                self.id
            ));
        }
        if let Some(affiliate_url) = &self.affiliate_url {
            if Some(affiliate_url) == self.url.as_ref() {
                return Err(
                    "affiliate_url must be a distinct affiliate link, not the listing url"
                        .to_owned(),
                );
            }
            validate_affiliate_url(affiliate_url, self.url.as_deref())?;
        }
        Ok(())
    }
}

/// `affiliate_url` só vale com HTTPS e no domínio do anúncio (ou um subdomínio dele): o
/// redirecionamento nunca leva a um site diferente da loja registrada.
fn validate_affiliate_url(affiliate_url: &str, listing_url: Option<&str>) -> Result<(), String> {
    let Some((scheme, netloc)) = scheme_and_netloc(affiliate_url) else {
        return Err("affiliate_url must be an absolute https URL".to_owned());
    };
    if scheme != "https" || netloc.is_empty() {
        return Err("affiliate_url must be an absolute https URL".to_owned());
    }
    if netloc.contains('@') {
        return Err("affiliate_url must not contain credentials".to_owned());
    }
    let Some(listing_host) = listing_url.and_then(host_of) else {
        return Err("affiliate_url requires the listing url to check the store domain".to_owned());
    };
    let Some(affiliate_host) = host_of(affiliate_url) else {
        return Err("affiliate_url must be an absolute https URL".to_owned());
    };
    let store_domain = registrable_domain(&listing_host);
    let same_store = affiliate_host == store_domain
        || affiliate_host
            .strip_suffix(&store_domain)
            .is_some_and(|prefix| prefix.ends_with('.'));
    let is_suffix = SECOND_LEVEL_SUFFIXES.contains(&store_domain.as_str());
    if !store_domain.contains('.') || is_suffix || !same_store {
        return Err(format!(
            "affiliate_url host {affiliate_host} must belong to the store domain {store_domain}"
        ));
    }
    Ok(())
}

/// Sufixos públicos de dois níveis em que o domínio da loja tem três rótulos (`kabum.com.br`).
/// Lista curta, sem dependência de uma Public Suffix List: cobre as lojas brasileiras e as
/// internacionais mais comuns. Um sufixo fora dela cai na regra de dois rótulos.
const SECOND_LEVEL_SUFFIXES: [&str; 12] = [
    "com.br", "net.br", "org.br", "ind.br", "inf.br", "app.br", "dev.br", "eco.br", "art.br",
    "co.uk", "com.ar", "com.mx",
];

/// Domínio registrável do host: os dois últimos rótulos, ou três sob um sufixo de dois níveis.
/// `produto.mercadolivre.com.br` → `mercadolivre.com.br`; `www.amazon.com.br` → `amazon.com.br`.
fn registrable_domain(host: &str) -> String {
    let labels: Vec<&str> = host.split('.').collect();
    let two = labels.len().saturating_sub(2);
    let keep =
        if labels.len() >= 3 && SECOND_LEVEL_SUFFIXES.contains(&labels[two..].join(".").as_str()) {
            3
        } else {
            2
        };
    labels[labels.len().saturating_sub(keep)..].join(".")
}

/// Host em minúsculas, sem credenciais nem porta.
fn host_of(url: &str) -> Option<String> {
    let (_, netloc) = scheme_and_netloc(url)?;
    let host = netloc.rsplit('@').next()?;
    let host = match host.rsplit_once(':') {
        Some((name, port)) if port.bytes().all(|byte| byte.is_ascii_digit()) => name,
        _ => host,
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    (!host.is_empty()).then_some(host)
}

/// `minúsculas-com-hífens`, sem hífen nas pontas nem repetido.
pub fn is_valid_price_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_PRICE_ID_LEN
        && id.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

/// Id derivado de componente e loja, como `cpu-x-kabum`. Acentos comuns viram a letra base; o resto
/// que não é letra ou dígito vira separador.
pub fn derived_price_id(component_id: &str, store: &str) -> String {
    let mut id = String::new();
    for c in format!("{component_id}-{store}").chars() {
        let c = fold_accent(c.to_lowercase().next().unwrap_or(c));
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            id.push(c);
        } else if !id.is_empty() && !id.ends_with('-') {
            id.push('-');
        }
    }
    while id.ends_with('-') {
        id.pop();
    }
    while id.len() > MAX_PRICE_ID_LEN {
        id.pop();
    }
    while id.ends_with('-') {
        id.pop();
    }
    if id.is_empty() {
        "preco".to_owned()
    } else {
        id
    }
}

const fn fold_accent(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    }
}

/// Torna únicos os ids repetidos, na ordem do arquivo: o segundo ganha `-2`, o terceiro `-3`.
pub fn dedupe_price_ids(prices: &mut [PriceRecord]) {
    let mut seen = std::collections::HashSet::new();
    for price in prices.iter_mut() {
        if seen.insert(price.id.clone()) {
            continue;
        }
        let base = price.id.clone();
        let mut counter = 2_u32;
        loop {
            let suffix = format!("-{counter}");
            let mut candidate = base.clone();
            while candidate.len() + suffix.len() > MAX_PRICE_ID_LEN {
                candidate.pop();
            }
            let candidate = format!("{}{suffix}", candidate.trim_end_matches('-'));
            if seen.insert(candidate.clone()) {
                price.id = candidate;
                break;
            }
            counter += 1;
        }
    }
}

/// Instante UTC de um texto ISO 8601 com timezone; `Z` é aceito em qualquer posição, como no
/// `value.replace("Z", "+00:00")` original.
pub fn parse_utc_micros(value: &str) -> Option<i64> {
    from_iso_format(&value.replace('Z', "+00:00"))?.utc_micros()
}
