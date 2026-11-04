//! Links de compra: o link direto da loja e, quando um programa está ativo, o de afiliado.
//!
//! Não há redirecionador próprio. O navegador vai direto ao endereço da loja ou da rede, que aparece no
//! link como é, sem encurtador nem mascaramento. O destino sai sempre do catálogo, nunca do pedido do
//! visitante, e só é emitido para domínios declarados na política: comparação exata de host, só
//! `https`, sem credencial nem porta na URL. A URL da loja é preservada byte a byte: o link de afiliado
//! só acrescenta os parâmetros do programa e nunca remove nem troca os que já estão lá.

use crate::domain::enums::string_enum;
use crate::domain::price::PriceRecord;

use super::channel::TrafficChannel;
use super::policy::{CommercialPolicy, Credentials, LinkFormat, Program, is_host};

string_enum!(
    /// Situação do link de compra de uma oferta. Fora de `Ok`, a oferta não tem botão de compra.
    LinkStatus {
        Ok => "ok",
        MissingUrl => "missing_url",
        InvalidUrl => "invalid_url",
        HostNotAllowed => "host_not_allowed",
        StoreNotConfigured => "store_not_configured",
    }
);

string_enum!(
    /// Por que a oferta tem, ou não, link de afiliado. `Active`: link montado. `NoProgram`: nenhum
    /// programa ativo cobre a loja, só o link direto. `CredentialMissing`: programa ativo sem a credencial
    /// no ambiente. `Unavailable`: programa ativo, mas a rede não forneceu link válido ou a URL não
    /// comporta o parâmetro.
    AffiliateStatus {
        Active => "active",
        NoProgram => "no_program",
        CredentialMissing => "credential_missing",
        Unavailable => "unavailable",
    }
);

string_enum!(
    /// Tipo de link usado numa visita.
    LinkKind {
        Direct => "direct",
        Affiliate => "affiliate",
        None => "none",
    }
);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AffiliateLink {
    pub url: String,
    pub program: String,
    pub disclosure: String,
    /// Canais em que o programa permite o link de afiliado.
    pub channels: Vec<TrafficChannel>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PurchaseLink {
    /// URL da loja, conferida contra os domínios dela.
    pub direct_url: String,
    pub affiliate: Option<AffiliateLink>,
    pub affiliate_status: AffiliateStatus,
    /// Programa ativo da loja, mesmo quando o link de afiliado não pôde ser montado.
    pub program: Option<String>,
}

impl PurchaseLink {
    /// O link de uma visita: o de afiliado só quando o programa permite o canal dela; senão, o direto.
    pub fn choose(&self, channel: TrafficChannel) -> (&str, LinkKind, Option<&str>) {
        match &self.affiliate {
            Some(affiliate) if affiliate.channels.contains(&channel) => (
                affiliate.url.as_str(),
                LinkKind::Affiliate,
                Some(affiliate.program.as_str()),
            ),
            _ => (self.direct_url.as_str(), LinkKind::Direct, None),
        }
    }
}

/// Resolve o link de compra de uma oferta. `campaign` só entra se o programa aceitar campanha.
pub fn resolve(
    policy: &CommercialPolicy,
    credentials: &Credentials,
    price: &PriceRecord,
    campaign: Option<&str>,
) -> Result<PurchaseLink, LinkStatus> {
    let Some(url) = price.url.as_deref() else {
        return Err(LinkStatus::MissingUrl);
    };
    let Some(store) = policy.store(&price.store) else {
        return Err(LinkStatus::StoreNotConfigured);
    };
    let Some((host, _)) = https_parts(url) else {
        return Err(LinkStatus::InvalidUrl);
    };
    if !store.hosts.contains(&host) {
        return Err(LinkStatus::HostNotAllowed);
    }

    let Some(program) = policy.active_program_for(&price.store) else {
        return Ok(PurchaseLink {
            direct_url: url.to_owned(),
            affiliate: None,
            affiliate_status: AffiliateStatus::NoProgram,
            program: None,
        });
    };
    let (affiliate, status) = match affiliate_url(program, credentials, url, price, campaign) {
        Ok(affiliate_url) => (
            Some(AffiliateLink {
                url: affiliate_url,
                program: program.key.clone(),
                disclosure: program.disclosure.clone().unwrap_or_default(),
                channels: program.permitted_channels(),
            }),
            AffiliateStatus::Active,
        ),
        Err(status) => (None, status),
    };
    Ok(PurchaseLink {
        direct_url: url.to_owned(),
        affiliate,
        affiliate_status: status,
        program: Some(program.key.clone()),
    })
}

fn affiliate_url(
    program: &Program,
    credentials: &Credentials,
    direct_url: &str,
    price: &PriceRecord,
    campaign: Option<&str>,
) -> Result<String, AffiliateStatus> {
    let campaign = campaign
        .filter(|value| is_token(value))
        .and_then(|value| Some((program.campaign_param.as_deref()?, value)));
    let credential = || {
        program
            .credential_env
            .as_deref()
            .and_then(|name| credentials.get(name))
            .ok_or(AffiliateStatus::CredentialMissing)
    };
    let url = match &program.format {
        LinkFormat::QueryTag { param } => {
            let tag = credential()?;
            let mut params = vec![(param.as_str(), tag)];
            params.extend(campaign);
            with_query_params(direct_url, &params).ok_or(AffiliateStatus::Unavailable)?
        }
        LinkFormat::AwinDeeplink { advertiser_id } => {
            let publisher = credential()?;
            let mut url = format!(
                "https://www.awin1.com/cread.php?awinmid={advertiser_id}&awinaffid={publisher}"
            );
            if let Some((name, value)) = campaign {
                url.push_str(&format!("&{name}={value}"));
            }
            url.push_str("&ued=");
            url.push_str(&percent_encode(direct_url));
            url
        }
        LinkFormat::Provided => price
            .affiliate_url
            .clone()
            .ok_or(AffiliateStatus::Unavailable)?,
        LinkFormat::Unknown => return Err(AffiliateStatus::Unavailable),
    };
    // O link de afiliado também só aponta para domínios declarados do programa.
    match https_parts(&url) {
        Some((host, _)) if program.hosts.contains(&host) => Ok(url),
        _ => Err(AffiliateStatus::Unavailable),
    }
}

/// Host em minúsculas e o resto (caminho, consulta e fragmento) de uma URL `https` absoluta. Recusa
/// credencial, porta, host codificado, espaço, caractere de controle, barra invertida e texto fora de
/// ASCII: são os truques comuns para disfarçar o destino.
pub fn https_parts(url: &str) -> Option<(String, &str)> {
    if !url.is_ascii()
        || url
            .bytes()
            .any(|byte| byte <= b' ' || byte == 0x7f || byte == b'\\')
    {
        return None;
    }
    let scheme = url.get(..8)?;
    if !scheme.eq_ignore_ascii_case("https://") {
        return None;
    }
    let rest = &url[8..];
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    if authority.contains(['@', ':', '%', '[', ']']) {
        return None;
    }
    let host = authority.to_ascii_lowercase();
    if !is_host(&host) {
        return None;
    }
    Some((host, &rest[end..]))
}

/// Acrescenta parâmetros antes do fragmento, sem tocar no resto. `None` se algum deles já existe: um
/// parâmetro de outra pessoa nunca é sobrescrito.
fn with_query_params(url: &str, params: &[(&str, &str)]) -> Option<String> {
    let (before_fragment, fragment) = url.find('#').map_or((url, ""), |index| url.split_at(index));
    let query = before_fragment
        .find('?')
        .map(|index| &before_fragment[index + 1..]);
    if let Some(query) = query {
        for pair in query.split('&') {
            let name = pair.split('=').next().unwrap_or_default();
            if params.iter().any(|(param, _)| *param == name) {
                return None;
            }
        }
    }
    let mut out = String::with_capacity(url.len() + 64);
    out.push_str(before_fragment);
    match query {
        None => out.push('?'),
        Some(query) if query.is_empty() || query.ends_with('&') => {}
        Some(_) => out.push('&'),
    }
    let encoded: Vec<String> = params
        .iter()
        .map(|(name, value)| format!("{name}={}", percent_encode(value)))
        .collect();
    out.push_str(&encoded.join("&"));
    out.push_str(fragment);
    Some(out)
}

/// Codificação de componente de URL: só os não reservados (`A-Z a-z 0-9 - _ . ~`) passam.
pub fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len() * 3);
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Valor de campanha: letras, dígitos, `-` e `_`, até 64 caracteres.
pub fn is_token(value: &str) -> bool {
    (1..=64).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

/// Referência estável da oferta: componente, loja e URL. A mesma no arquivo e no banco, e muda só
/// quando a identidade da oferta muda (FNV-1a de 64 bits).
pub fn offer_ref(price: &PriceRecord) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for part in [
        price.component_id.as_str(),
        price.store.as_str(),
        price.url.as_deref().unwrap_or_default(),
    ] {
        for byte in part.bytes().chain(std::iter::once(0x1f)) {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    format!("o{hash:016x}")
}

/// Se o texto tem a forma de uma referência de oferta.
pub fn is_offer_ref(value: &str) -> bool {
    value.len() == 17
        && value.starts_with('o')
        && value[1..]
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
