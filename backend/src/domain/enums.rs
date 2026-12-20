use serde::Serialize;

macro_rules! string_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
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

string_enum!(
    /// Idade de um preço em relação ao instante atual. `Fresh` até `fresh_price_days`, `Aging` até
    /// `max_price_age_days` e `Stale` depois disso. A ordem das variantes é a gravidade: o pior estado
    /// de uma montagem é o maior.
    PriceFreshness {
        Fresh => "fresh",
        Aging => "aging",
        Stale => "stale",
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
