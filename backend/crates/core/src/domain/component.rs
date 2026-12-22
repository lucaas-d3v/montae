use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};

use super::enums::{ComponentType, CpuSupportStatus, Platform, SupportSource};
use crate::py::text::is_blank;

/// Especificações em ordem de declaração no catálogo; a ordem aparece nas respostas JSON.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Specs(Vec<(String, String)>);

impl Specs {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
    }
}

impl<K: Into<String>, V: Into<String>> FromIterator<(K, V)> for Specs {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(entries: I) -> Self {
        let mut specs = Specs::default();
        for (key, value) in entries {
            let (key, value) = (key.into(), value.into());
            match specs.0.iter_mut().find(|(name, _)| *name == key) {
                Some(existing) => existing.1 = value,
                None => specs.0.push((key, value)),
            }
        }
        specs
    }
}

impl Serialize for Specs {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (key, value) in &self.0 {
            map.serialize_entry(key, value)?;
        }
        map.end()
    }
}

pub const MAX_PERFORMANCE_TIER: u8 = 10;

/// O que a lista de processadores da placa-mãe diz sobre um processador do catálogo.
///
/// Soquete igual não basta: a placa também precisa reconhecer o processador, às vezes só a partir de
/// uma versão da BIOS.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CpuSupport {
    pub cpu_id: String,
    pub status: CpuSupportStatus,
    /// Versão mínima da BIOS. `None` quando a fonte não exige uma.
    pub min_bios: Option<String>,
    /// A fonte aceita o processador, mas não publica a partir de qual BIOS: quem compra precisa perguntar.
    pub bios_unlisted: bool,
    pub source: SupportSource,
    pub source_url: String,
    /// Dia em que a fonte foi lida (`AAAA-MM-DD`).
    pub checked_at: String,
}

/// Cooler que vem na caixa do processador, quando a página do produto diz isso.
///
/// A ficha do fabricante não basta: há loja que vende o mesmo processador sem o cooler.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IncludedCooler {
    pub name: String,
    pub height_mm: u32,
    /// Página que diz que o cooler vem na caixa.
    pub source_url: String,
    /// De onde veio a altura.
    pub height_source_url: String,
    /// Dia em que as fontes foram lidas (`AAAA-MM-DD`).
    pub checked_at: String,
}

/// Placa de vídeo cujo comprimento não deu para conferir no gabinete da montagem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct UnverifiedGpuLength {
    /// Limite do gabinete, quando a ficha dele informa.
    pub max_length_mm: Option<u64>,
}

/// Componente do catálogo. Informação desconhecida é `None` (ou `Platform::Unknown`), nunca um
/// valor inventado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Component {
    pub id: String,
    pub component_type: ComponentType,
    pub name: String,
    /// Nome curto para listas, como "Ryzen 5 5500". Sem ele vale `name`, o título da loja.
    pub short_name: Option<String>,
    pub brand: Option<String>,
    pub platform: Platform,
    pub socket: Option<String>,
    pub specs: Specs,
    pub notes: Option<String>,
    pub spec_conflicts: Vec<String>,
    pub image_url: Option<String>,
    pub image_source_url: Option<String>,
    pub image_verified_at: Option<String>,
    /// Classificação própria do Montaê, de 0 a 10, só para CPU e GPU (`docs/DESEMPENHO.md`).
    pub performance_tier: Option<u8>,
    /// Em que a classificação se baseia. Obrigatória quando há classificação.
    pub performance_basis: Option<String>,
    /// Só para placa-mãe. Um processador ausente daqui é desconhecido, nunca confirmado.
    pub cpu_support: Vec<CpuSupport>,
    /// Só para processador. `None` quer dizer que o cooler precisa ser comprado.
    pub included_cooler: Option<IncludedCooler>,
    /// Só para memória: o id do pente de que este item são dois iguais, do mesmo anúncio.
    pub pair_of: Option<String>,
}

impl Component {
    pub fn new(
        id: impl Into<String>,
        component_type: ComponentType,
        name: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            component_type,
            name: name.into(),
            short_name: None,
            brand: None,
            platform: Platform::Unknown,
            socket: None,
            specs: Specs::default(),
            notes: None,
            spec_conflicts: Vec::new(),
            image_url: None,
            image_source_url: None,
            image_verified_at: None,
            performance_tier: None,
            performance_basis: None,
            cpu_support: Vec::new(),
            included_cooler: None,
            pair_of: None,
        }
    }

    /// Dois pentes iguais, comprados juntos: a ficha é a de um, com o dobro da capacidade.
    pub fn pair(id: impl Into<String>, single: &Component) -> Result<Self, String> {
        if single.component_type != ComponentType::Ram || single.pair_of.is_some() {
            return Err(format!("{} is not a single memory module", single.id));
        }
        let capacity: u32 = single
            .specs
            .get("capacity_gb")
            .and_then(|value| value.parse().ok())
            .ok_or_else(|| format!("{} has no capacity_gb to double", single.id))?;
        let doubled = capacity.saturating_mul(2).to_string();
        let specs = single
            .specs
            .iter()
            .chain([("capacity_gb", doubled.as_str()), ("modules", "2")])
            .collect();
        Ok(Self {
            id: id.into(),
            name: format!("2x {}", single.name),
            short_name: Some(format!("2x {}", single.display_name())),
            specs,
            pair_of: Some(single.id.clone()),
            ..single.clone()
        })
    }

    pub fn cpu_support_for(&self, cpu: &Component) -> Option<&CpuSupport> {
        self.cpu_support.iter().find(|entry| entry.cpu_id == cpu.id)
    }

    pub fn display_name(&self) -> &str {
        self.short_name.as_deref().unwrap_or(&self.name)
    }

    /// Invariantes do domínio; `Catalog::new` as aplica a todo componente.
    pub fn validate(&self) -> Result<(), String> {
        if is_blank(&self.id) {
            return Err("component id must be a non-empty string".to_owned());
        }
        if is_blank(&self.name) {
            return Err("component name must be a non-empty string".to_owned());
        }
        if self.short_name.as_deref().is_some_and(is_blank) {
            return Err("component short_name must be a non-empty string or None".to_owned());
        }
        if self
            .performance_tier
            .is_some_and(|tier| tier > MAX_PERFORMANCE_TIER)
        {
            return Err(format!(
                "performance_tier must be between 0 and {MAX_PERFORMANCE_TIER}"
            ));
        }
        if self.performance_tier.is_some() != self.performance_basis.is_some() {
            return Err("performance_tier and performance_basis must come together".to_owned());
        }
        if self.socket.as_deref().is_some_and(is_blank) {
            return Err("component socket must not be blank; use None when unknown".to_owned());
        }
        if self.specs.iter().any(|(key, _)| key.is_empty()) {
            return Err("spec keys must be non-empty strings".to_owned());
        }
        for (index, conflict) in self.spec_conflicts.iter().enumerate() {
            if is_blank(conflict) {
                return Err("spec conflicts must be non-empty strings".to_owned());
            }
            if self.spec_conflicts[..index].contains(conflict) {
                return Err(format!("duplicate spec conflict: {conflict}"));
            }
        }
        if !self.cpu_support.is_empty() && self.component_type != ComponentType::Motherboard {
            return Err("cpu_support only applies to motherboards".to_owned());
        }
        if let Some(cooler) = &self.included_cooler {
            if self.component_type != ComponentType::Cpu {
                return Err("included_cooler only applies to cpus".to_owned());
            }
            if cooler.height_mm == 0 {
                return Err("included_cooler height_mm must be positive".to_owned());
            }
        }
        for (index, entry) in self.cpu_support.iter().enumerate() {
            if self.cpu_support[..index]
                .iter()
                .any(|other| other.cpu_id == entry.cpu_id)
            {
                return Err(format!("duplicate cpu_support for {}", entry.cpu_id));
            }
            if entry.min_bios.is_some() && entry.status != CpuSupportStatus::Supported {
                return Err("min_bios only applies to a supported cpu".to_owned());
            }
            if entry.bios_unlisted
                && (entry.min_bios.is_some() || entry.status != CpuSupportStatus::Supported)
            {
                return Err(
                    "bios_unlisted only applies to a supported cpu without min_bios".to_owned(),
                );
            }
        }
        for (field, value) in [
            ("image_url", &self.image_url),
            ("image_source_url", &self.image_source_url),
            ("image_verified_at", &self.image_verified_at),
        ] {
            if value.as_deref().is_some_and(is_blank) {
                return Err(format!(
                    "component {field} must be a non-empty string or None"
                ));
            }
        }
        Ok(())
    }
}
