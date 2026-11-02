use super::enums::Currency;

/// Pedido de montagem já validado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MountRequest {
    /// O contrato aceita inteiros de qualquer tamanho. Valores acima de `u128::MAX` são saturados,
    /// o que não altera nenhuma comparação: a soma de 8 preços `u64` nunca chega perto desse limite.
    pub budget_cents: u128,
    pub currency: Currency,
    pub must_use_existing: Vec<String>,
    /// Preservado no contrato. Como o preço é sempre o desempate, não altera a ordem observável.
    pub prefer_lower_price: bool,
}

impl MountRequest {
    pub fn new(budget_cents: u128) -> Self {
        Self {
            budget_cents,
            currency: Currency::Brl,
            must_use_existing: Vec::new(),
            prefer_lower_price: true,
        }
    }
}
