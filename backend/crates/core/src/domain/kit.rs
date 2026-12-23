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
    /// O que a pessoa precisa saber antes de comprar. Com algum, o kit não entra no modo seguro.
    pub risks: Vec<String>,
    /// Os mesmos avisos em poucas palavras, para onde o preço aparece sem espaço para todos.
    pub risk_summary: Option<String>,
    /// Verificações que podem ficar por confirmar sem tirar a montagem das recomendadas, porque `risks`
    /// avisa delas. O resultado continua sendo "por confirmar"; incompatível nunca é aceito.
    pub accepts: Vec<String>,
}

/// O que um aviso pode cobrir: medida que o anúncio não traz e BIOS que o fabricante ainda chama de beta.
const ACCEPTABLE_CODES: [&str; 3] = [
    "cpu_beta_bios_only",
    "missing_case_form_factor_data",
    "missing_cooler_height_data",
];

/// Cabe em duas linhas no celular.
const MAX_RISK_SUMMARY_CHARS: usize = 80;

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

    pub fn accepts(&self, code: &str) -> bool {
        self.accepts.iter().any(|accepted| accepted == code)
    }

    pub fn validate(&self, components: &[Component]) -> Result<(), String> {
        let id = &self.id;
        if id.trim().is_empty() || self.name.trim().is_empty() {
            return Err("kit id and name must be non-empty strings".to_owned());
        }
        if components.iter().any(|component| component.id == *id) {
            return Err(format!("kit id is already a component: {id}"));
        }
        if self.risks.iter().any(|risk| risk.trim().is_empty()) {
            return Err(format!("kit {id} has an empty risk"));
        }
        match &self.risk_summary {
            None if !self.risks.is_empty() => {
                return Err(format!("kit {id} has risks without a risk_summary"));
            }
            Some(_) if self.risks.is_empty() => {
                return Err(format!("kit {id} has a risk_summary without risks"));
            }
            Some(text)
                if text.trim().is_empty() || text.chars().count() > MAX_RISK_SUMMARY_CHARS =>
            {
                return Err(format!(
                    "kit {id} risk_summary must have 1 to {MAX_RISK_SUMMARY_CHARS} characters"
                ));
            }
            _ => {}
        }
        if let Some(code) = self
            .accepts
            .iter()
            .find(|code| !ACCEPTABLE_CODES.contains(&code.as_str()))
        {
            return Err(format!("kit {id} cannot accept {code}"));
        }
        if !self.accepts.is_empty() && self.risks.is_empty() {
            return Err(format!("kit {id} accepts a check without telling the risk"));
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
