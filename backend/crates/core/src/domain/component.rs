use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};

use super::enums::{ComponentType, Platform};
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
        }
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
