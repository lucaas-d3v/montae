use serde::Serialize;

macro_rules! string_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
        pub enum $name {
            $(#[serde(rename = $text)] $variant),+
        }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            pub const fn as_str(self) -> &'static str {
                match self { $($name::$variant => $text),+ }
            }

            pub fn parse(value: &str) -> Option<Self> {
                match value { $($text => Some($name::$variant),)+ _ => None }
            }
        }
    };
}

string_enum!(ComponentType {
    Cpu => "cpu",
    Motherboard => "motherboard",
    Ram => "ram",
    Storage => "storage",
    Gpu => "gpu",
    Psu => "psu",
    Cooler => "cooler",
    Case => "case",
    Other => "other",
});

string_enum!(Platform {
    AmdAm4 => "amd_am4",
    AmdAm5 => "amd_am5",
    IntelLga1155 => "intel_lga1155",
    IntelLga1700 => "intel_lga1700",
    IntelLga1851 => "intel_lga1851",
    IntelX99 => "intel_x99",
    IntelXeonLga2011_3 => "intel_xeon_lga2011_3",
    Unknown => "unknown",
});

string_enum!(
    /// Para que é o PC. Muda só quais montagens viram destaque, nunca o que pode ser recomendado.
    Usage {
        Games => "games",
        Work => "work",
    }
);

string_enum!(
    /// Moedas suportadas. Só BRL é usada pelo produto; as demais preservam a moeda original de um
    /// registro de preço. Nunca há conversão.
    Currency {
        Brl => "BRL",
        Usd => "USD",
        Eur => "EUR",
    }
);

string_enum!(
    /// Quem vende. `Store`: a própria loja do site. `Official`: uma loja com selo de oficial dentro de um
    /// marketplace. `Partner`: qualquer outro vendedor dentro dela.
    SoldBy {
        Store => "store",
        Official => "official",
        Partner => "partner",
    }
);

string_enum!(
    /// Como o registro de preço foi obtido. `Manual`: observado por uma pessoa na página da loja,
    /// exceção temporária autorizada em C-02 (02/11/2026). `Api`: lido na API oficial de afiliados da
    /// loja e aprovado antes de entrar no catálogo (RF-32, RF-34).
    OfferOrigin {
        Manual => "manual",
        Api => "api",
    }
);

string_enum!(
    /// O que a lista de processadores de uma placa-mãe diz sobre um processador.
    CpuSupportStatus {
        Supported => "supported",
        BetaBiosOnly => "beta_bios_only",
        NotListed => "not_listed",
    }
);

string_enum!(
    /// Quem publicou o dado. Uma lista do fabricante vale mais que a ficha de um anúncio.
    SupportSource {
        Manufacturer => "manufacturer",
        Store => "store",
    }
);

/// Validade de um preço no instante consultado. A ordem vai da melhor para a pior situação, para
/// que o maior valor represente o preço mais antigo de uma montagem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PriceFreshness {
    Fresh,
    Aging,
    Stale,
}

impl PriceFreshness {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fresh => "fresh",
            Self::Aging => "aging",
            Self::Stale => "stale",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "fresh" => Some(Self::Fresh),
            "aging" => Some(Self::Aging),
            "stale" => Some(Self::Stale),
            _ => None,
        }
    }
}

string_enum!(CompatStatus {
    Confirmed => "confirmed",
    Unknown => "unknown",
    Incompatible => "incompatible",
});

string_enum!(
    /// Adequação da fonte, independente da compatibilidade dos componentes.
    ///
    /// `AdequateByModel` é o estado positivo da estimativa documentada. `Confirmed` fica reservado
    /// a evidência direta, que `psu-v2` não coleta: nunca deve mascarar uma estimativa.
    PsuAdequacy {
        AdequateByModel => "adequate_by_model",
        Insufficient => "insufficient",
        Unknown => "unknown",
        Confirmed => "confirmed",
    }
);

string_enum!(RecommendationStatus {
    Recommended => "recommended",
    Review => "review",
});

string_enum!(
    /// O que dá para fazer hoje com uma peça do catálogo, pelas mesmas regras da recomendação.
    ///
    /// `Ready`: à venda avulsa e entra em pelo menos uma montagem recomendada com tudo confirmado. `KitOnly`:
    /// só entra em montagem recomendada comprada num kit, que pode ter risco. `Unconfirmed`: está à venda, mas
    /// nenhuma montagem com ela pode ser recomendada.
    /// `Unavailable`: nenhuma oferta em estoque e dentro da validade, nem avulsa nem em kit.
    BuildStatus {
        Ready => "ready",
        KitOnly => "kit_only",
        Unconfirmed => "unconfirmed",
        Unavailable => "unavailable",
    }
);

string_enum!(PowerValueBasis {
    Published => "published",
    ModelEstimate => "model_estimate",
});

string_enum!(FinancialStatus {
    WithinBudget => "within_budget",
    OverBudget => "over_budget",
    Indeterminate => "indeterminate",
});

string_enum!(
    /// `Loaded`: há componentes. `Empty`: catálogo válido, sem componentes. `Unavailable`: o arquivo
    /// esperado não foi encontrado.
    CatalogState {
        Loaded => "loaded",
        Empty => "empty",
        Unavailable => "unavailable",
    }
);
