use super::enums::{Currency, Usage};

/// Como a pessoa vai comprar: muda qual oferta vale para cada peça.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Buying {
    pub pay_with_pix: bool,
    pub store_sold_only: bool,
}

/// Pedido de montagem já validado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MountRequest {
    /// O contrato aceita inteiros de qualquer tamanho. Valores acima de `u128::MAX` são saturados,
    /// o que não altera nenhuma comparação: a soma de 8 preços `u64` nunca chega perto desse limite.
    pub budget_cents: u128,
    pub currency: Currency,
    pub must_use_existing: Vec<String>,
    /// Peças que a pessoa já tem: fixas como as de `must_use_existing`, mas custando zero; o
    /// orçamento vale só para o que falta comprar. Um ID não pode estar nas duas listas.
    pub owned_component_ids: Vec<String>,
    /// Soma e escolhe ofertas pelo preço no PIX, quando a loja o informa.
    pub pay_with_pix: bool,
    /// Só ofertas vendidas pela própria loja, no Brasil (`PriceRecord::from_the_store`).
    pub store_sold_only: bool,
    /// Preservado no contrato. Como o preço é sempre o desempate, não altera a ordem observável.
    pub prefer_lower_price: bool,
    pub usage: Usage,
}

impl MountRequest {
    pub fn new(budget_cents: u128) -> Self {
        Self {
            budget_cents,
            currency: Currency::Brl,
            must_use_existing: Vec::new(),
            owned_component_ids: Vec::new(),
            pay_with_pix: false,
            store_sold_only: false,
            prefer_lower_price: true,
            usage: Usage::Games,
        }
    }
    pub const fn buying(&self) -> Buying {
        Buying {
            pay_with_pix: self.pay_with_pix,
            store_sold_only: self.store_sold_only,
        }
    }
}
