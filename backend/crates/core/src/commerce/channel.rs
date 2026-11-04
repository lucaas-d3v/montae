//! Canais de aquisição de tráfego.
//!
//! A política diz, por programa, o que cada canal pode. A visita é classificada no navegador, a partir
//! dos parâmetros de campanha e da categoria do site de origem, e só a categoria viaja nos eventos: nem
//! o endereço de origem nem os parâmetros são guardados. Lances na marca e palavras-chave da loja são
//! tipos de campanha em buscador; não se distinguem numa visita e só aparecem na política.

use crate::domain::enums::string_enum;

string_enum!(
    #[derive(PartialOrd, Ord)]
    TrafficChannel {
        GoogleAds => "google_ads",
        MetaAds => "meta_ads",
        SearchAds => "search_ads",
        BrandBidding => "brand_bidding",
        StoreKeywords => "store_keywords",
        Retargeting => "retargeting",
        Organic => "organic",
        Seo => "seo",
        Social => "social",
        Direct => "direct",
        Unknown => "unknown",
    }
);

impl TrafficChannel {
    /// Canais que toda regra de programa precisa declarar.
    pub const POLICY: &'static [Self] = &[
        Self::GoogleAds,
        Self::MetaAds,
        Self::SearchAds,
        Self::BrandBidding,
        Self::StoreKeywords,
        Self::Retargeting,
        Self::Organic,
        Self::Seo,
        Self::Social,
        Self::Direct,
    ];

    pub fn is_policy_channel(self) -> bool {
        Self::POLICY.contains(&self)
    }

    /// Canal que uma visita pode receber. Os dois tipos de campanha em buscador não são observáveis.
    pub const fn is_visit_channel(self) -> bool {
        !matches!(self, Self::BrandBidding | Self::StoreKeywords)
    }
}
