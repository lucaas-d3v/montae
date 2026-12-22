use super::component::Component;
use super::enums::ComponentType;

/// Peças vendidas juntas, num anúncio só. O preço vem das ofertas com o id do kit em `component_id`.
///
/// Sempre traz um processador e uma placa-mãe; memória e cooler são opcionais. Vir no mesmo anúncio não
/// confirma nada: o par ainda passa pelas mesmas regras das peças avulsas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kit {
    pub id: String,
    pub name: String,
    pub component_ids: Vec<String>,
}

const KIT_TYPES: [ComponentType; 4] = [
    ComponentType::Cpu,
    ComponentType::Motherboard,
    ComponentType::Ram,
    ComponentType::Cooler,
];

impl Kit {
    pub fn contains(&self, component_id: &str) -> bool {
        self.component_ids.iter().any(|id| id == component_id)
    }

    pub fn validate(&self, components: &[Component]) -> Result<(), String> {
        let id = &self.id;
        if id.trim().is_empty() || self.name.trim().is_empty() {
            return Err("kit id and name must be non-empty strings".to_owned());
        }
        if components.iter().any(|component| component.id == *id) {
            return Err(format!("kit id is already a component: {id}"));
        }
        let mut types = Vec::new();
        for component_id in &self.component_ids {
            let Some(component) = components.iter().find(|other| other.id == *component_id) else {
                return Err(format!(
                    "kit {id} references unknown component: {component_id}"
                ));
            };
            let component_type = component.component_type;
            if !KIT_TYPES.contains(&component_type) {
                return Err(format!(
                    "kit {id} cannot include {}",
                    component_type.as_str()
                ));
            }
            if types.contains(&component_type) {
                return Err(format!(
                    "kit {id} has more than one {}",
                    component_type.as_str()
                ));
            }
            types.push(component_type);
        }
        if !types.contains(&ComponentType::Cpu) || !types.contains(&ComponentType::Motherboard) {
            return Err(format!("kit {id} must include a cpu and a motherboard"));
        }
        Ok(())
    }
}
