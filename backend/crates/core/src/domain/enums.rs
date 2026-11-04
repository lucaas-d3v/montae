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
pub(crate) use string_enum;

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
    IntelLga1700 => "intel_lga1700",
    IntelLga1851 => "intel_lga1851",
    IntelX99 => "intel_x99",
    IntelXeonLga2011_3 => "intel_xeon_lga2011_3",
    Unknown => "unknown",
});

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
    /// Como o registro de preço foi obtido. `Manual`: observado por uma pessoa na página da loja,
    /// exceção temporária autorizada em C-02 (02/11/2026). `Api` e `Feed`: API ou feed oficial da loja
    /// ou do programa dela (RF-32, RF-34), lidos pelo worker de coleta; só entram com uma integração
    /// autorizada. Nenhuma fonte oficial está ativa em 03/11/2026.
    OfferOrigin {
        Manual => "manual",
        Api => "api",
        Feed => "feed",
    }
);

impl OfferOrigin {
    /// API ou feed oficial: coleta automática, com validade de 6 horas (RF-02).
    pub const fn is_official(self) -> bool {
        matches!(self, Self::Api | Self::Feed)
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
    /// a evidência direta, que `psu-v1` não coleta: nunca deve mascarar uma estimativa.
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
