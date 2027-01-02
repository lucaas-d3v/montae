use super::enums::{Currency, OfferOrigin, SoldBy};
use crate::py::datetime::from_iso_format;
use crate::py::text::{is_blank, is_space, parse_query};
use crate::py::url::scheme_and_netloc;

const AWIN_HOST: &str = "www.awin1.com";
const AWIN_PATH: &str = "/cread.php";
const MERCADO_LIVRE_DOMAIN: &str = "mercadolivre.com.br";
/// Encurtador do próprio Mercado Livre, usado pelo gerador de links de afiliado.
const MERCADO_LIVRE_SHORT_HOST: &str = "meli.la";
const KABUM_STORE: &str = "KaBuM!";
const KABUM_DOMAIN: &str = "kabum.com.br";
const KABUM_AWIN_MID: &str = "17729";
const KABUM_AWIN_AFFID: &str = "3196224";
/// Encurtadores da própria Amazon.
const AMAZON_SHORT_HOSTS: [&str; 2] = ["amzn.to", "a.co"];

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
    pub pix_price_cents: Option<u64>,
    /// Imposto estimado de uma oferta internacional, já somado em `price_cents`. `None` significa
    /// oferta nacional.
    pub import_tax_cents: Option<u64>,
    pub last_updated_iso8601: String,
    pub source: String,
    pub currency: Currency,
    pub url: Option<String>,
    pub affiliate_url: Option<String>,
    pub in_stock: Option<bool>,
    pub shipping_available: Option<bool>,
    pub shipping_note: Option<String>,
    pub note: Option<String>,
    /// Origem do registro; `None` quando o catálogo não informa, sem presumir.
    pub origin: Option<OfferOrigin>,
    /// Quem vende; `None` quando a página não deixa claro, sem presumir.
    pub sold_by: Option<SoldBy>,
    /// Nome do vendedor de dentro da loja, oficial ou parceiro, como ela mostra. Separa as compras: cada vendedor envia a sua.
    pub seller: Option<String>,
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
            pix_price_cents: None,
            import_tax_cents: None,
            last_updated_iso8601,
            source: source.into(),
            currency,
            url: None,
            affiliate_url: None,
            in_stock: None,
            shipping_available: None,
            shipping_note: None,
            note: None,
            origin: None,
            sold_by: None,
            seller: None,
            observed_utc_micros,
        }
    }

    /// Vendida no Brasil pela própria loja ou por loja oficial. Vendedor desconhecido não conta como garantido.
    pub fn from_a_safe_seller(&self) -> bool {
        matches!(self.sold_by, Some(SoldBy::Store | SoldBy::Official))
            && self.import_tax_cents.is_none()
    }

    /// Quanto se paga por esta oferta. No PIX, vale o preço com desconto quando a loja o informa.
    pub const fn cents_when(&self, pay_with_pix: bool) -> u64 {
        match self.pix_price_cents {
            Some(pix) if pay_with_pix => pix,
            _ => self.price_cents,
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
        // Um zero seria somado como preço real, e não como preço ausente.
        if self.price_cents == 0 {
            return Err("price_cents must be positive".to_owned());
        }
        if let Some(pix) = self.pix_price_cents
            && (pix == 0 || pix > self.price_cents)
        {
            return Err("pix_price_cents must be positive and not exceed price_cents".to_owned());
        }
        if let Some(tax) = self.import_tax_cents
            && tax >= self.price_cents
        {
            return Err("import_tax_cents must be lower than price_cents".to_owned());
        }
        if let Some(seller) = &self.seller {
            if is_blank(seller) {
                return Err("price seller must be a non-empty string".to_owned());
            }
            if !matches!(self.sold_by, Some(SoldBy::Partner | SoldBy::Official)) {
                return Err(
                    "price seller is only for offers sold by a partner or an official store"
                        .to_owned(),
                );
            }
        } else if self.sold_by == Some(SoldBy::Official) {
            return Err("an official store offer must name its seller".to_owned());
        }
        if is_amazon(&self.store, self.url.as_deref()) && self.origin != Some(OfferOrigin::Api) {
            return Err(
                "Amazon price and stock must come from its official API (origin \"api\"), never typed by hand; see docs/AFFILIATES.md"
                    .to_owned(),
            );
        }
        if let Some(affiliate_url) = &self.affiliate_url {
            if Some(affiliate_url) == self.url.as_ref() {
                return Err(
                    "affiliate_url must be a distinct affiliate link, not the listing url"
                        .to_owned(),
                );
            }
            validate_affiliate_url(&self.store, affiliate_url, self.url.as_deref())?;
        }
        Ok(())
    }
}

/// O Programa de Associados só deixa mostrar preço e estoque da Amazon vindos de link servido por
/// ela ou da API oficial. O link também conta: trocar só o nome da loja não contorna a regra.
fn is_amazon(store: &str, url: Option<&str>) -> bool {
    store
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| word.eq_ignore_ascii_case("amazon"))
        || url.and_then(host_of).is_some_and(|host| {
            host.split('.').any(|label| label == "amazon")
                || AMAZON_SHORT_HOSTS.contains(&host.as_str())
        })
}

/// `affiliate_url` só vale com HTTPS, sem credenciais e no domínio do anúncio (ou subdomínio), ou
/// na exceção explícita da Awin para a loja KaBuM! (`www.awin1.com/cread.php` com `awinmid=17729`,
/// `awinaffid=3196224` e `ued` igual à URL do preço).
fn validate_affiliate_url(
    store: &str,
    affiliate_url: &str,
    listing_url: Option<&str>,
) -> Result<(), String> {
    if affiliate_url.chars().any(|c| c.is_control() || is_space(c)) {
        return Err("affiliate_url must not contain whitespace or control characters".to_owned());
    }
    let Some((scheme, netloc)) = scheme_and_netloc(affiliate_url) else {
        return Err("affiliate_url must be an absolute https URL".to_owned());
    };
    if scheme != "https" || netloc.is_empty() {
        return Err("affiliate_url must be an absolute https URL".to_owned());
    }
    if netloc.contains('@') {
        return Err("affiliate_url must not contain credentials".to_owned());
    }
    let Some(listing_url) = listing_url else {
        return Err("affiliate_url requires the listing url to check the store domain".to_owned());
    };
    let Some(listing_host) = host_of(listing_url) else {
        return Err("affiliate_url requires the listing url to check the store domain".to_owned());
    };
    let Some((affiliate_host, port)) = host_and_port(affiliate_url) else {
        return Err("affiliate_url must be an absolute https URL".to_owned());
    };
    if let Some(port) = port
        && port == 0
    {
        return Err("affiliate_url port must be between 1 and 65535".to_owned());
    }
    let store_domain = registrable_domain(&listing_host);
    let is_suffix = SECOND_LEVEL_SUFFIXES.contains(&store_domain.as_str());
    if !store_domain.contains('.') || is_suffix {
        return Err(format!(
            "affiliate_url host {affiliate_host} must belong to the store domain {store_domain}"
        ));
    }
    let same_store = affiliate_host == store_domain
        || affiliate_host
            .strip_suffix(&store_domain)
            .is_some_and(|prefix| prefix.ends_with('.'));
    if same_store {
        return Ok(());
    }
    // O Mercado Livre gera links de afiliado em `mercadolivre.com`, sem o `.br` do anúncio.
    if store_domain == MERCADO_LIVRE_DOMAIN
        && matches!(
            affiliate_host.as_str(),
            "mercadolivre.com" | "www.mercadolivre.com"
        )
    {
        return Ok(());
    }
    if affiliate_host == MERCADO_LIVRE_SHORT_HOST {
        return validate_mercado_livre_short_url(&store_domain, port, affiliate_url);
    }
    if affiliate_host == AWIN_HOST {
        return validate_kabum_awin_url(store, &store_domain, port, affiliate_url, listing_url);
    }
    Err(format!(
        "affiliate_url host {affiliate_host} must belong to the store domain {store_domain}"
    ))
}

/// O link curto não mostra o destino, então só entra no formato exato que o gerador entrega.
fn validate_mercado_livre_short_url(
    store_domain: &str,
    port: Option<u16>,
    affiliate_url: &str,
) -> Result<(), String> {
    if store_domain != MERCADO_LIVRE_DOMAIN {
        return Err("affiliate_url on meli.la is only allowed for Mercado Livre".to_owned());
    }
    let code = affiliate_url
        .strip_prefix("https://meli.la/")
        .unwrap_or_default();
    if port.is_some() || code.is_empty() || !code.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err(
            "affiliate_url on meli.la must be https://meli.la/ and a single code".to_owned(),
        );
    }
    Ok(())
}

fn validate_kabum_awin_url(
    store: &str,
    store_domain: &str,
    port: Option<u16>,
    affiliate_url: &str,
    listing_url: &str,
) -> Result<(), String> {
    if store != KABUM_STORE || store_domain != KABUM_DOMAIN {
        return Err("affiliate_url on www.awin1.com is only allowed for KaBuM!".to_owned());
    }
    if port.is_some_and(|p| p != 443) {
        return Err("affiliate_url on www.awin1.com must use default HTTPS port 443".to_owned());
    }
    if affiliate_url.contains('#') {
        return Err("affiliate_url on www.awin1.com must not contain a fragment".to_owned());
    }
    let after_scheme = affiliate_url
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or_default();
    let Some((_, rest)) = after_scheme.split_once('/') else {
        return Err("affiliate_url on www.awin1.com must use path /cread.php".to_owned());
    };
    let path_and_query = format!("/{rest}");
    let Some((path, query)) = path_and_query.split_once('?') else {
        return Err("affiliate_url on www.awin1.com must include query parameters".to_owned());
    };
    if path != AWIN_PATH || query.is_empty() {
        return Err("affiliate_url on www.awin1.com must use path /cread.php".to_owned());
    }
    let mut seen = std::collections::HashMap::new();
    for (key, value) in parse_query(query) {
        if !matches!(key.as_str(), "awinmid" | "awinaffid" | "ued" | "clickref") {
            return Err(format!(
                "affiliate_url on www.awin1.com contains disallowed query parameter {key:?}"
            ));
        }
        if seen.insert(key.clone(), value).is_some() {
            return Err(format!(
                "affiliate_url on www.awin1.com contains duplicate query parameter {key:?}"
            ));
        }
    }
    if seen.get("awinmid").map(String::as_str) != Some(KABUM_AWIN_MID) {
        return Err("affiliate_url on www.awin1.com requires awinmid=17729".to_owned());
    }
    if seen.get("awinaffid").map(String::as_str) != Some(KABUM_AWIN_AFFID) {
        return Err("affiliate_url on www.awin1.com requires awinaffid=3196224".to_owned());
    }
    if seen.get("ued").map(String::as_str) != Some(listing_url) {
        return Err(
            "affiliate_url on www.awin1.com requires ued equal to the price url".to_owned(),
        );
    }
    Ok(())
}

/// Sufixos públicos de dois níveis em que o domínio da loja tem três rótulos (`kabum.com.br`).
const SECOND_LEVEL_SUFFIXES: [&str; 12] = [
    "com.br", "net.br", "org.br", "ind.br", "inf.br", "app.br", "dev.br", "eco.br", "art.br",
    "co.uk", "com.ar", "com.mx",
];

/// Domínio registrável do host: os dois últimos rótulos, ou três sob um sufixo de dois níveis.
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
    host_and_port(url).map(|(host, _)| host)
}

fn host_and_port(url: &str) -> Option<(String, Option<u16>)> {
    let (_, netloc) = scheme_and_netloc(url)?;
    let authority = netloc.rsplit('@').next()?;
    let (raw_host, port) = match authority.rsplit_once(':') {
        Some((name, port_str)) if port_str.bytes().all(|byte| byte.is_ascii_digit()) => {
            if port_str.is_empty() {
                (name, None)
            } else {
                (name, Some(port_str.parse::<u16>().ok()?))
            }
        }
        Some(_) => return None,
        None => (authority, None),
    };
    let host = raw_host.trim_end_matches('.').to_ascii_lowercase();
    (!host.is_empty()).then_some((host, port))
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
