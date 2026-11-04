//! Política comercial, links de compra, procedência, medição e conversões.

use std::path::Path;

use montae_core::catalog::loader::load_catalog;
use montae_core::catalog::{Catalog, CatalogParts};
use montae_core::commerce::channel::TrafficChannel;
use montae_core::commerce::conversions::{ConversionStatus, parse_conversions};
use montae_core::commerce::events::{
    EventError, EventKind, OfferState, Placement, parse_batch, resolve_event,
};
use montae_core::commerce::links::{
    AffiliateStatus, LinkKind, LinkStatus, https_parts, offer_ref, resolve,
};
use montae_core::commerce::policy::{
    CommercialPolicy, Credentials, ProgramStatus, SourceStatus, TrafficRule,
};
use montae_core::commerce::provenance::{
    PriceRetention, Provenance, classify, price_retention, publishable, storage_expired,
};
use montae_core::domain::component::Component;
use montae_core::domain::enums::{ComponentType, Currency, OfferOrigin, Platform};
use montae_core::domain::price::{PriceRecord, parse_utc_micros};
use serde_json::{Value, json};

const POLICY: &str = include_str!("../../../../data/commercial_policy.json");
const HOUR: i64 = 3_600_000_000;
const KABUM_URL: &str =
    "https://www.kabum.com.br/produto/998284/processador-intel?utm_source=x&cor=preto#avaliacoes";
const AMAZON_URL: &str = "https://www.amazon.com.br/dp/B0BBJDS62N?th=1&psc=1";

fn real_policy() -> CommercialPolicy {
    CommercialPolicy::from_json(POLICY).expect("a política versionada é válida")
}

fn policy_value() -> Value {
    serde_json::from_str(POLICY).unwrap()
}

fn with(edit: impl FnOnce(&mut Value)) -> Result<CommercialPolicy, String> {
    let mut value = policy_value();
    edit(&mut value);
    CommercialPolicy::from_json(&value.to_string()).map_err(|error| error.0)
}

fn program_mut<'a>(value: &'a mut Value, key: &str) -> &'a mut Value {
    value["programs"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|program| program["key"] == key)
        .unwrap()
}

fn source_mut<'a>(value: &'a mut Value, key: &str) -> &'a mut Value {
    value["sources"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|source| source["key"] == key)
        .unwrap()
}

/// Política real com os programas da Amazon e da KaBuM! ativos, como ficariam depois da aprovação.
fn active_programs() -> CommercialPolicy {
    with(|value| {
        program_mut(value, "amazon-associados")["status"] = json!("active");
        program_mut(value, "awin-kabum")["status"] = json!("active");
    })
    .unwrap()
}

fn credentials() -> Credentials {
    Credentials::from_pairs([
        ("MONTADOR_AMAZON_ASSOCIATE_TAG", "montae-20"),
        ("MONTADOR_AWIN_PUBLISHER_ID", "123456"),
    ])
}

fn price(store: &str, url: Option<&str>) -> PriceRecord {
    let mut price = PriceRecord::new(
        "cpu-teste",
        store,
        99_990,
        Currency::Brl,
        "2026-11-01T13:45:17Z",
        "página do produto",
    );
    price.url = url.map(str::to_owned);
    price.origin = Some(OfferOrigin::Manual);
    price
}

fn decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            out.push(u8::from_str_radix(&value[index + 1..index + 3], 16).unwrap());
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

fn component(id: &str) -> Component {
    let mut component = Component::new(id, ComponentType::Cpu, "Processador de teste");
    component.platform = Platform::AmdAm5;
    component.socket = Some("AM5".to_owned());
    component
}

fn catalog(prices: Vec<PriceRecord>) -> Catalog {
    Catalog::new(CatalogParts {
        components: vec![component("cpu-teste")],
        prices,
        ..CatalogParts::default()
    })
    .unwrap()
}

// Política versionada

#[test]
fn versioned_policy_is_valid_and_nothing_is_active_but_manual_collection() {
    let policy = real_policy();
    let active: Vec<&str> = policy
        .sources
        .iter()
        .filter(|source| source.status == SourceStatus::Active)
        .map(|source| source.key.as_str())
        .collect();
    assert_eq!(active, ["manual"]);
    assert!(
        policy
            .programs
            .iter()
            .all(|program| program.status != ProgramStatus::Active),
        "nenhum programa de afiliados foi aprovado: nenhum pode estar ativo"
    );
}

#[test]
fn every_store_and_link_of_the_versioned_catalog_is_covered_by_the_policy() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data/catalog.json");
    let catalog = load_catalog(&path).expect("o catálogo versionado carrega");
    let policy = real_policy();
    assert!(!catalog.prices.is_empty());
    for price in &catalog.prices {
        let link = resolve(&policy, &Credentials::default(), price, None)
            .unwrap_or_else(|status| panic!("{}: {}", price.store, status.as_str()));
        assert_eq!(Some(link.direct_url.as_str()), price.url.as_deref());
        assert!(
            link.affiliate.is_none(),
            "nenhum link de afiliado sem programa ativo"
        );
        assert_eq!(link.affiliate_status, AffiliateStatus::NoProgram);
        assert_eq!(classify(price, &policy), Provenance::Manual);
    }
}

#[test]
fn policy_rejects_unknown_fields() {
    let error = with(|value| value["extra"] = json!(true)).unwrap_err();
    assert!(error.contains("unknown field"), "{error}");
    let error = with(|value| source_mut(value, "manual")["rules"]["ttl"] = json!(1)).unwrap_err();
    assert!(error.contains("unknown field"), "{error}");
}

#[test]
fn unknown_rules_block_activation_of_a_source() {
    let error =
        with(|value| source_mut(value, "awin-kabum-feed")["status"] = json!("active")).unwrap_err();
    assert!(error.contains("every rule known"), "{error}");
}

#[test]
fn source_without_confirmed_evidence_cannot_be_active() {
    let error = with(|value| {
        let source = source_mut(value, "amazon-creators-api");
        source["status"] = json!("active");
        for evidence in source["evidence"].as_array_mut().unwrap() {
            evidence["certainty"] = json!("secondary");
        }
    })
    .unwrap_err();
    assert!(error.contains("confirmed evidence"), "{error}");
}

#[test]
fn price_history_requires_unlimited_price_storage() {
    let error = with(|value| {
        source_mut(value, "amazon-creators-api")["rules"]["price_history"] = json!("allowed");
    })
    .unwrap_err();
    assert!(error.contains("price_storage unlimited"), "{error}");
}

#[test]
fn active_program_needs_a_known_format_credential_and_disclosure() {
    let error = with(|value| program_mut(value, "pichau-creators")["status"] = json!("active"))
        .unwrap_err();
    assert!(error.contains("known link format"), "{error}");
    let error = with(|value| {
        let program = program_mut(value, "amazon-associados");
        program["status"] = json!("active");
        program["disclosure"] = Value::Null;
    })
    .unwrap_err();
    assert!(error.contains("disclosure"), "{error}");
    let error = with(|value| {
        let program = program_mut(value, "amazon-associados");
        program["status"] = json!("active");
        program["link"]["credential_env"] = Value::Null;
    })
    .unwrap_err();
    assert!(error.contains("credential"), "{error}");
}

#[test]
fn traffic_rules_must_cover_every_channel() {
    let error = with(|value| {
        program_mut(value, "awin-kabum")["traffic"]
            .as_object_mut()
            .unwrap()
            .remove("retargeting");
    })
    .unwrap_err();
    assert!(error.contains("retargeting"), "{error}");
    let error =
        with(|value| program_mut(value, "awin-kabum")["traffic"]["tv"] = json!("permitted"))
            .unwrap_err();
    assert!(error.contains("unknown channel"), "{error}");
}

#[test]
fn hosts_must_be_plain_lowercase_names() {
    for host in [
        "WWW.KABUM.COM.BR",
        "www.kabum.com.br:443",
        "kabum",
        "*.kabum.com.br",
        "www.kabum.com.br.",
    ] {
        let error = with(|value| value["stores"][0]["hosts"] = json!([host])).unwrap_err();
        assert!(error.contains("host"), "{host}: {error}");
    }
}

#[test]
fn credentials_never_appear_in_debug_output() {
    let policy = active_programs();
    let (credentials, invalid) = Credentials::from_lookup(&policy, |name| match name {
        "MONTADOR_AMAZON_ASSOCIATE_TAG" => Some("segredo-20".to_owned()),
        "MONTADOR_AWIN_PUBLISHER_ID" => Some("com espaço".to_owned()),
        _ => None,
    });
    assert_eq!(invalid, ["MONTADOR_AWIN_PUBLISHER_ID"]);
    assert_eq!(
        credentials.get("MONTADOR_AMAZON_ASSOCIATE_TAG"),
        Some("segredo-20")
    );
    assert!(!format!("{credentials:?}").contains("segredo"));
}

// Links diretos

#[test]
fn direct_link_is_the_exact_store_url() {
    let link = resolve(
        &real_policy(),
        &credentials(),
        &price("KaBuM!", Some(KABUM_URL)),
        None,
    )
    .unwrap();
    assert_eq!(link.direct_url, KABUM_URL);
    assert_eq!(link.affiliate, None);
    assert_eq!(link.affiliate_status, AffiliateStatus::NoProgram);
    assert_eq!(
        link.choose(TrafficChannel::Seo),
        (KABUM_URL, LinkKind::Direct, None)
    );
}

#[test]
fn links_to_hosts_outside_the_store_are_refused() {
    let policy = real_policy();
    for url in [
        "https://www.kabum.com.br.golpe.example/produto/1",
        "https://golpe.example/www.kabum.com.br/produto/1",
        "https://kabum.com.br/produto/1",
        "https://www.amazon.com.br/dp/B0BBJDS62N",
    ] {
        let result = resolve(&policy, &credentials(), &price("KaBuM!", Some(url)), None);
        assert_eq!(result.unwrap_err(), LinkStatus::HostNotAllowed, "{url}");
    }
}

#[test]
fn disguised_destinations_are_invalid() {
    let policy = real_policy();
    for url in [
        "http://www.kabum.com.br/produto/1",
        "https://www.kabum.com.br@golpe.example/produto/1",
        "https://www.kabum.com.br:8443/produto/1",
        "https://www.kabum.com.br\\@golpe.example/",
        "https://www.kabum%2Ecom.br/produto/1",
        "https://www.kabum.com.br/produto/1 extra",
        "javascript:alert(1)",
        "//www.kabum.com.br/produto/1",
        "https://www.kabüm.com.br/produto/1",
    ] {
        let result = resolve(&policy, &credentials(), &price("KaBuM!", Some(url)), None);
        assert_eq!(result.unwrap_err(), LinkStatus::InvalidUrl, "{url}");
    }
    assert_eq!(
        https_parts("HTTPS://WWW.KABUM.COM.BR/Produto").map(|(host, rest)| (host, rest.to_owned())),
        Some(("www.kabum.com.br".to_owned(), "/Produto".to_owned()))
    );
}

#[test]
fn offer_without_url_or_unknown_store_has_no_purchase_link() {
    let policy = real_policy();
    assert_eq!(
        resolve(&policy, &credentials(), &price("KaBuM!", None), None).unwrap_err(),
        LinkStatus::MissingUrl
    );
    assert_eq!(
        resolve(
            &policy,
            &credentials(),
            &price("Loja Nova", Some(KABUM_URL)),
            None
        )
        .unwrap_err(),
        LinkStatus::StoreNotConfigured
    );
}

// Links de afiliado

#[test]
fn amazon_affiliate_link_appends_the_tag_and_keeps_every_parameter() {
    let link = resolve(
        &active_programs(),
        &credentials(),
        &price("Amazon Brasil", Some(AMAZON_URL)),
        None,
    )
    .unwrap();
    let affiliate = link.affiliate.as_ref().unwrap();
    assert_eq!(affiliate.url, format!("{AMAZON_URL}&tag=montae-20"));
    assert_eq!(affiliate.program, "amazon-associados");
    assert!(
        affiliate
            .disclosure
            .starts_with("Como participante do Programa de Associados")
    );
    assert_eq!(link.direct_url, AMAZON_URL);
}

#[test]
fn affiliate_parameter_goes_before_the_fragment_and_never_replaces_an_existing_one() {
    let policy = active_programs();
    let link = resolve(
        &policy,
        &credentials(),
        &price(
            "Amazon Brasil",
            Some("https://www.amazon.com.br/dp/B0BBJDS62N#detalhes"),
        ),
        None,
    )
    .unwrap();
    assert_eq!(
        link.affiliate.unwrap().url,
        "https://www.amazon.com.br/dp/B0BBJDS62N?tag=montae-20#detalhes"
    );
    let someone_else = price(
        "Amazon Brasil",
        Some("https://www.amazon.com.br/dp/B0BBJDS62N?tag=outro-20"),
    );
    let link = resolve(&policy, &credentials(), &someone_else, None).unwrap();
    assert_eq!(link.affiliate, None);
    assert_eq!(link.affiliate_status, AffiliateStatus::Unavailable);
    assert_eq!(
        link.direct_url,
        "https://www.amazon.com.br/dp/B0BBJDS62N?tag=outro-20"
    );
}

#[test]
fn awin_deeplink_carries_the_exact_store_url() {
    let link = resolve(
        &active_programs(),
        &credentials(),
        &price("KaBuM!", Some(KABUM_URL)),
        None,
    )
    .unwrap();
    let url = link.affiliate.unwrap().url;
    let (prefix, ued) = url.split_once("&ued=").unwrap();
    assert_eq!(
        prefix,
        "https://www.awin1.com/cread.php?awinmid=17729&awinaffid=123456"
    );
    assert_eq!(decode(ued), KABUM_URL, "a URL da loja volta byte a byte");
    assert!(!ued.contains(['?', '&', '#', '/']));
}

#[test]
fn campaign_enters_only_where_the_program_allows_it() {
    let policy = active_programs();
    let kabum = resolve(
        &policy,
        &credentials(),
        &price("KaBuM!", Some(KABUM_URL)),
        Some("bancada"),
    )
    .unwrap();
    assert!(
        kabum
            .affiliate
            .unwrap()
            .url
            .contains("&awinaffid=123456&clickref=bancada&ued=")
    );
    // A Amazon não documenta parâmetro de campanha: a campanha é descartada, o link continua válido.
    let amazon = resolve(
        &policy,
        &credentials(),
        &price("Amazon Brasil", Some(AMAZON_URL)),
        Some("bancada"),
    )
    .unwrap();
    assert_eq!(
        amazon.affiliate.unwrap().url,
        format!("{AMAZON_URL}&tag=montae-20")
    );
    // Campanha fora do formato nunca entra na URL.
    let odd = resolve(
        &policy,
        &credentials(),
        &price("KaBuM!", Some(KABUM_URL)),
        Some("a&b=c"),
    )
    .unwrap();
    assert!(!odd.affiliate.unwrap().url.contains("clickref"));
}

#[test]
fn missing_credential_falls_back_to_the_direct_link() {
    let link = resolve(
        &active_programs(),
        &Credentials::default(),
        &price("KaBuM!", Some(KABUM_URL)),
        None,
    )
    .unwrap();
    assert_eq!(link.affiliate, None);
    assert_eq!(link.affiliate_status, AffiliateStatus::CredentialMissing);
    assert_eq!(link.program.as_deref(), Some("awin-kabum"));
    assert_eq!(link.choose(TrafficChannel::Seo).0, KABUM_URL);
}

#[test]
fn network_provided_links_must_point_to_the_program_hosts() {
    let policy = with(|value| {
        let program = program_mut(value, "lomadee-terabyte");
        program["status"] = json!("active");
        program["link"]["hosts"] = json!(["redir.lomadee.example"]);
        program["disclosure"] = json!("Link de afiliado da Lomadee.");
    })
    .unwrap();
    let mut offer = price(
        "Terabyte",
        Some("https://www.terabyteshop.com.br/produto/1"),
    );
    // A rede não entregou o link (falha ou indisponibilidade): sobra o link direto.
    let link = resolve(&policy, &credentials(), &offer, None).unwrap();
    assert_eq!(link.affiliate_status, AffiliateStatus::Unavailable);
    assert_eq!(link.direct_url, "https://www.terabyteshop.com.br/produto/1");
    offer.affiliate_url = Some("https://outro.example/x?id=1".to_owned());
    let link = resolve(&policy, &credentials(), &offer, None).unwrap();
    assert_eq!(link.affiliate_status, AffiliateStatus::Unavailable);
    offer.affiliate_url = Some("https://redir.lomadee.example/v2/abc?sub=1".to_owned());
    let link = resolve(&policy, &credentials(), &offer, None).unwrap();
    assert_eq!(
        link.affiliate.unwrap().url,
        "https://redir.lomadee.example/v2/abc?sub=1"
    );
}

#[test]
fn affiliate_link_is_used_only_on_channels_the_program_permits() {
    let policy = active_programs();
    let kabum = resolve(
        &policy,
        &credentials(),
        &price("KaBuM!", Some(KABUM_URL)),
        None,
    )
    .unwrap();
    for channel in [
        TrafficChannel::GoogleAds,
        TrafficChannel::SearchAds,
        TrafficChannel::Retargeting,
        TrafficChannel::MetaAds,
        TrafficChannel::Unknown,
    ] {
        assert_eq!(
            kabum.choose(channel),
            (KABUM_URL, LinkKind::Direct, None),
            "{}",
            channel.as_str()
        );
    }
    for channel in [
        TrafficChannel::Seo,
        TrafficChannel::Social,
        TrafficChannel::Direct,
        TrafficChannel::Organic,
    ] {
        assert_eq!(
            kabum.choose(channel).1,
            LinkKind::Affiliate,
            "{}",
            channel.as_str()
        );
    }
    let program = policy.program("amazon-associados").unwrap();
    assert_eq!(
        program.traffic_rule(TrafficChannel::GoogleAds),
        TrafficRule::Prohibited
    );
    assert_eq!(
        program.traffic_rule(TrafficChannel::StoreKeywords),
        TrafficRule::Unclear
    );
}

#[test]
fn offer_ref_is_stable_and_follows_the_offer_identity() {
    let offer = price("KaBuM!", Some(KABUM_URL));
    assert_eq!(offer_ref(&offer), offer_ref(&offer.clone()));
    assert_eq!(offer_ref(&offer).len(), 17);
    let other = price("KaBuM!", Some("https://www.kabum.com.br/produto/2"));
    assert_ne!(offer_ref(&offer), offer_ref(&other));
}

// Procedência e licença

#[test]
fn provenance_distinguishes_manual_api_feed_unknown_and_unauthorized() {
    let policy = with(|value| {
        let rules = json!({
            "cache_hours": 1, "price_storage": {"max_hours": 24}, "metadata_storage": "unlimited",
            "public_display": "allowed", "price_history": "forbidden", "image_storage": "forbidden",
            "refresh_hours": 1, "attribution": "Data e hora ao lado do preço.", "redistribution": "forbidden"
        });
        source_mut(value, "amazon-creators-api")["status"] = json!("active");
        let feed = source_mut(value, "awin-kabum-feed");
        feed["status"] = json!("active");
        feed["rules"] = rules;
        feed["evidence"][0]["certainty"] = json!("confirmed");
    })
    .unwrap();
    let mut manual = price("KaBuM!", Some(KABUM_URL));
    assert_eq!(classify(&manual, &policy), Provenance::Manual);
    manual.origin = None;
    assert_eq!(classify(&manual, &policy), Provenance::Unknown);

    let mut api = price("Amazon Brasil", Some(AMAZON_URL));
    api.origin = Some(OfferOrigin::Api);
    api.source_key = Some("amazon-creators-api".to_owned());
    assert_eq!(classify(&api, &policy), Provenance::Api);
    api.source_key = None;
    assert_eq!(
        classify(&api, &policy),
        Provenance::Unauthorized,
        "API sem fonte declarada"
    );
    api.source_key = Some("lomadee-api".to_owned());
    assert_eq!(
        classify(&api, &policy),
        Provenance::Unauthorized,
        "fonte inativa"
    );

    let mut feed = price("KaBuM!", Some(KABUM_URL));
    feed.origin = Some(OfferOrigin::Feed);
    feed.source_key = Some("awin-kabum-feed".to_owned());
    assert_eq!(classify(&feed, &policy), Provenance::Feed);
    feed.store = "Amazon Brasil".to_owned();
    assert_eq!(
        classify(&feed, &policy),
        Provenance::Unauthorized,
        "fonte de outra loja"
    );
}

#[test]
fn manual_amazon_prices_leave_the_catalog_when_the_program_requires_its_api() {
    let offers = vec![
        price("KaBuM!", Some(KABUM_URL)),
        price("Amazon Brasil", Some(AMAZON_URL)),
    ];
    let (today, removed) = publishable(catalog(offers.clone()), &real_policy());
    assert_eq!((today.prices.len(), removed), (2, 0));
    let (enrolled, removed) = publishable(catalog(offers), &active_programs());
    assert_eq!(removed, 1);
    assert_eq!(
        enrolled
            .prices_of("cpu-teste")
            .map(|p| p.store.as_str())
            .collect::<Vec<_>>(),
        ["KaBuM!"]
    );
}

#[test]
fn display_validity_follows_the_provider() {
    let policy =
        with(|value| source_mut(value, "amazon-creators-api")["status"] = json!("active")).unwrap();
    let observed = parse_utc_micros("2026-11-01T13:45:17Z").unwrap();
    let mut api = price("Amazon Brasil", Some(AMAZON_URL));
    api.origin = Some(OfferOrigin::Api);
    api.source_key = Some("amazon-creators-api".to_owned());
    let manual = price("KaBuM!", Some(KABUM_URL));
    let (served, _) = publishable(catalog(vec![api, manual]), &policy);
    let now = observed + 2 * HOUR;
    let stale: Vec<bool> = served
        .prices
        .iter()
        .map(|p| served.is_price_stale(p, now))
        .collect();
    assert_eq!(
        stale,
        [true, false],
        "Amazon vence em 1 hora; a coleta manual, em 7 dias"
    );
    assert!(!served.is_price_stale(&served.prices[0], observed + HOUR / 2));
}

#[test]
fn history_is_kept_only_when_the_license_allows_it() {
    let policy = real_policy();
    assert_eq!(price_retention(&policy, "manual"), PriceRetention::History);
    assert_eq!(
        price_retention(&policy, "amazon-creators-api"),
        PriceRetention::CurrentOnly {
            max_micros: Some(24 * HOUR)
        }
    );
    assert_eq!(
        price_retention(&policy, "awin-kabum-feed"),
        PriceRetention::CurrentOnly {
            max_micros: Some(0)
        },
        "regra desconhecida: nada fica guardado"
    );
    assert!(!policy.history_allowed("fonte-inexistente"));
    assert!(policy.redistribution_allowed("manual"));
    assert!(!policy.redistribution_allowed("amazon-creators-api"));
}

#[test]
fn licensed_prices_expire_at_the_storage_deadline() {
    let policy = real_policy();
    let observed = parse_utc_micros("2026-11-01T00:00:00Z").unwrap();
    assert!(!storage_expired(
        &policy,
        "amazon-creators-api",
        observed,
        observed + 24 * HOUR
    ));
    assert!(storage_expired(
        &policy,
        "amazon-creators-api",
        observed,
        observed + 24 * HOUR + 1
    ));
    assert!(!storage_expired(
        &policy,
        "manual",
        observed,
        observed + 10_000 * HOUR
    ));
}

// Eventos

fn click(offer: &PriceRecord, channel: &str) -> String {
    json!({"events": [{
        "type": "offer_click", "offer_ref": offer_ref(offer), "component_id": offer.component_id,
        "store": offer.store, "placement": "component_detail", "channel": channel
    }]})
    .to_string()
}

#[test]
fn event_batches_accept_only_the_expected_fields() {
    let offer = price("KaBuM!", Some(KABUM_URL));
    let events = parse_batch(click(&offer, "seo").as_bytes()).unwrap();
    assert_eq!(events[0].kind, EventKind::OfferClick);
    assert_eq!(events[0].placement, Placement::ComponentDetail);

    let mut value: Value = serde_json::from_str(&click(&offer, "seo")).unwrap();
    value["events"][0]["email"] = json!("alguem@example.com");
    assert!(matches!(
        parse_batch(value.to_string().as_bytes()),
        Err(EventError::Malformed(_))
    ));
    let mut value: Value = serde_json::from_str(&click(&offer, "seo")).unwrap();
    value["events"][0]["url"] = json!("https://golpe.example");
    assert!(matches!(
        parse_batch(value.to_string().as_bytes()),
        Err(EventError::Malformed(_))
    ));
    assert_eq!(parse_batch(br#"{"events":[]}"#), Err(EventError::Empty));
    let many = json!({"events": vec![serde_json::from_str::<Value>(&click(&offer, "seo")).unwrap()["events"][0].clone(); 21]});
    assert_eq!(
        parse_batch(many.to_string().as_bytes()),
        Err(EventError::TooMany)
    );
    assert!(matches!(
        parse_batch(click(&offer, "brand_bidding").as_bytes()),
        Err(EventError::Invalid { .. })
    ));
    assert!(matches!(
        parse_batch(b"nao e json"),
        Err(EventError::Malformed(_))
    ));
}

#[test]
fn click_is_resolved_against_the_served_catalog() {
    let offer = price("KaBuM!", Some(KABUM_URL));
    let served = catalog(vec![offer.clone()]);
    let now = parse_utc_micros("2026-11-02T10:31:45.5Z").unwrap();
    let input = parse_batch(click(&offer, "seo").as_bytes())
        .unwrap()
        .remove(0);
    let event = resolve_event(
        0,
        input,
        &served,
        &real_policy(),
        &credentials(),
        now,
        Some(7),
    )
    .unwrap();
    assert_eq!(event.offer_state, OfferState::Active);
    assert_eq!(event.link_kind, LinkKind::Direct);
    assert_eq!(event.program, None);
    assert_eq!(
        event.occurred_at_micros,
        parse_utc_micros("2026-11-02T10:31:00Z").unwrap()
    );
    assert_eq!(event.catalog_version, Some(7));

    let input = parse_batch(click(&offer, "seo").as_bytes())
        .unwrap()
        .remove(0);
    let event = resolve_event(
        0,
        input,
        &served,
        &active_programs(),
        &credentials(),
        now,
        None,
    )
    .unwrap();
    assert_eq!(
        (event.link_kind, event.program.as_deref()),
        (LinkKind::Affiliate, Some("awin-kabum"))
    );
    let input = parse_batch(click(&offer, "google_ads").as_bytes())
        .unwrap()
        .remove(0);
    let event = resolve_event(
        0,
        input,
        &served,
        &active_programs(),
        &credentials(),
        now,
        None,
    )
    .unwrap();
    assert_eq!(
        event.link_kind,
        LinkKind::Direct,
        "canal proibido pelo programa usa o link direto"
    );
}

#[test]
fn click_on_a_withdrawn_stale_or_unavailable_offer_is_recorded_as_such() {
    let offer = price("KaBuM!", Some(KABUM_URL));
    let input = || {
        parse_batch(click(&offer, "direct").as_bytes())
            .unwrap()
            .remove(0)
    };
    let now = parse_utc_micros("2026-11-02T10:00:00Z").unwrap();

    let withdrawn = catalog(vec![price(
        "KaBuM!",
        Some("https://www.kabum.com.br/produto/2"),
    )]);
    let event = resolve_event(
        0,
        input(),
        &withdrawn,
        &real_policy(),
        &credentials(),
        now,
        None,
    )
    .unwrap();
    assert_eq!(
        (event.offer_state, event.link_kind),
        (OfferState::Withdrawn, LinkKind::None)
    );

    let current = catalog(vec![offer.clone()]);
    let later = parse_utc_micros("2026-11-20T10:00:00Z").unwrap();
    let event = resolve_event(
        0,
        input(),
        &current,
        &real_policy(),
        &credentials(),
        later,
        None,
    )
    .unwrap();
    assert_eq!(event.offer_state, OfferState::Stale);

    let mut out = offer.clone();
    out.in_stock = Some(false);
    let event = resolve_event(
        0,
        input(),
        &catalog(vec![out]),
        &real_policy(),
        &credentials(),
        now,
        None,
    )
    .unwrap();
    assert_eq!(event.offer_state, OfferState::Unavailable);
}

#[test]
fn events_for_unknown_components_or_stores_are_refused() {
    let offer = price("KaBuM!", Some(KABUM_URL));
    let served = catalog(vec![offer.clone()]);
    let now = parse_utc_micros("2026-11-02T10:00:00Z").unwrap();
    let mut value: Value = serde_json::from_str(&click(&offer, "seo")).unwrap();
    value["events"][0]["component_id"] = json!("cpu-inexistente");
    let input = parse_batch(value.to_string().as_bytes()).unwrap().remove(0);
    assert_eq!(
        resolve_event(0, input, &served, &real_policy(), &credentials(), now, None),
        Err(EventError::UnknownComponent { index: 0 })
    );
    let mut value: Value = serde_json::from_str(&click(&offer, "seo")).unwrap();
    value["events"][0]["store"] = json!("Loja Inventada");
    let input = parse_batch(value.to_string().as_bytes()).unwrap().remove(0);
    assert_eq!(
        resolve_event(0, input, &served, &real_policy(), &credentials(), now, None),
        Err(EventError::UnknownStore { index: 0 })
    );
}

// Conversões

const HEADER: &str =
    "program,network_ref,occurred_at,status,sale_cents,commission_cents,currency,click_ref";

#[test]
fn conversions_are_read_from_the_network_report_format() {
    let csv = format!(
        "{HEADER}\nawin-kabum,AW-1001,2026-11-10T14:03:00Z,pending,159990,3680,BRL,bancada\n\
         awin-kabum,AW-1002,2026-11-11T09:00:00Z,approved,49990,,BRL,\r\n\n\
         amazon-associados,AMZ-77,2026-11-12T20:15:00Z,declined,,,BRL,\n"
    );
    let conversions = parse_conversions(&csv, &active_programs()).unwrap();
    assert_eq!(conversions.len(), 3);
    assert_eq!(conversions[0].status, ConversionStatus::Pending);
    assert_eq!(conversions[0].commission_cents, Some(3680));
    assert_eq!(conversions[0].click_ref.as_deref(), Some("bancada"));
    assert_eq!(conversions[1].commission_cents, None);
    assert_eq!(conversions[2].status, ConversionStatus::Declined);
}

#[test]
fn conversions_of_programs_the_montae_never_joined_are_refused() {
    let csv = format!("{HEADER}\nawin-kabum,AW-1,2026-11-10T14:03:00Z,approved,100,2,BRL,\n");
    let error = parse_conversions(&csv, &real_policy()).unwrap_err();
    assert_eq!(error.line, 2);
    assert!(error.message.contains("não participa"), "{error}");
    let csv = format!("{HEADER}\nprograma-x,AW-1,2026-11-10T14:03:00Z,approved,100,2,BRL,\n");
    assert!(
        parse_conversions(&csv, &active_programs())
            .unwrap_err()
            .message
            .contains("fora da política")
    );
}

#[test]
fn malformed_conversion_reports_are_refused_with_the_line() {
    let policy = active_programs();
    for (body, expected) in [
        (
            "awin-kabum,AW-1,2026-11-10T14:03:00Z,paid,100,2,BRL,",
            "status",
        ),
        (
            "awin-kabum,AW-1,2026-11-10T14:03:00-03:00,approved,100,2,BRL,",
            "UTC",
        ),
        (
            "awin-kabum,AW-1,2026-11-10T14:03:00Z,approved,-5,2,BRL,",
            "centavos",
        ),
        (
            "awin-kabum,\"AW-1\",2026-11-10T14:03:00Z,approved,100,2,BRL,",
            "aspas",
        ),
        (
            "awin-kabum,AW-1,2026-11-10T14:03:00Z,approved,100,2,BRL",
            "8 campos",
        ),
        (
            "awin-kabum,AW-1,2026-11-10T14:03:00Z,approved,100,2,ARS,",
            "currency",
        ),
    ] {
        let error = parse_conversions(&format!("{HEADER}\n{body}\n"), &policy).unwrap_err();
        assert!(error.message.contains(expected), "{body}: {error}");
        assert_eq!(error.line, 2);
    }
    let duplicated = format!(
        "{HEADER}\nawin-kabum,AW-1,2026-11-10T14:03:00Z,pending,100,2,BRL,\nawin-kabum,AW-1,2026-11-10T14:03:00Z,approved,100,2,BRL,\n"
    );
    assert_eq!(parse_conversions(&duplicated, &policy).unwrap_err().line, 3);
    assert_eq!(
        parse_conversions("programa;ref\n", &policy)
            .unwrap_err()
            .line,
        1
    );
}
