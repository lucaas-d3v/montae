# Auditoria independente — 2026-12-22

Testador: OpenCode (Muse) em cópia isolada `/tmp/montae-opencode2`, branch
`docs/auditoria` a partir de `origin/main` (`3d21607`). Nenhum código nem `data/`
foi alterado; esta auditoria só mexe neste arquivo, em `README.md` e em
`docs/BACKLOG.md`. Backend local subido com `MONTADOR_PORT=18200`
(`/health` → `ok`, 49 componentes, 50 preços, 9 indisponíveis).

Seções: 1 Motor · 2 Fichas · 3 Site · 4 Documentação · ranking final por gravidade.

## 1. Motor (recomendação R$ 2.000–15.000, de 250 em 250)

Método: 53 orçamentos, um por vez (sequencial, sem paralelismo), cada resposta
validada por completo: todas as páginas de `configs` com
`config_page_size=100` conferidas contra `configs_pagination.total` (sem ids
duplicados nem faltantes), soma das peças usando o preço em destaque do
endpoint de catálogo, ordenação, `picks` e nota da montagem recalculada pela
fórmula de `docs/DESEMPENHO.md`/`picks.rs` a partir dos `performance_tier` de
`data/catalog.json` (a API não expõe tier nem nota — ver observação M2).

Resultados por critério (nenhum defeito confirmado):

| Critério | Resultado |
| --- | --- |
| Total = soma das peças e cabe no orçamento | OK nos 53 orçamentos. Em nenhum `configs` há `total_price_cents` ≠ soma dos preços em destaque, nem total > orçamento, nem `financial_status != within_budget`. |
| Opções da mais barata para a mais cara | OK. `configs` estritamente em ordem crescente de total (verificado página a página) e `picks` (cheapest ≤ balanced ≤ best) crescentes em todos os orçamentos com recomendação. |
| Nota da "melhor" nunca cai com mais dinheiro | OK. Nota recalculada: R$ 3.750→39, 4.000→51, 4.250→56, 6.000→75, 6.250→87, 6.500→92, 9.250→94, 9.750→95, 10.000→100 (máximo), estável até 15.000. O pick `best` também é sempre a maior nota entre todas as `configs` do orçamento e, em empate, a mais barata; `balanced` confere em conferência pontual (6.000, 9.750, 15.000) e `cheapest` é a primeira config. |
| Nenhuma peça esgotada, vencida ou incompatível recomendada | OK. Nenhuma peça de nenhum `configs`/`picks` está indisponível (`price_in_stock=false`), vencida (`stale`) ou com `spec_conflicts`; `compatibility=confirmed`, `psu_adequacy ∈ {adequate_by_model, confirmed}` e nenhum check `incompatible` nas recomendadas. Amostra de `review_candidates` também sem `incompatible`. |

- Sem recomendação de R$ 2.000 a 3.500 (200 com `configs: []`,
  `cheapest_available.total_price_cents = 351346` = R$ 3.513,46); primeira
  recomendação em R$ 3.750 (60 configs). Borda exata: orçamento R$ 3.513,45 →
  0 configs; R$ 3.513,46 → 1 config (só `cheapest`). Orçamento 0 → 200 sem
  configs; negativo → `422 VALIDATION_ERROR`.
- Determinismo: duas chamadas idênticas (R$ 5.000) devolveram picks e primeira
  página idênticos.
- Quantidades: R$ 4.000→208, 6.000→1.390, 10.000→4.115, 11.000+→4.176 configs
  (teto). Em todos os orçamentos `configs + review_candidates = 50.000`.

Observações (não são defeitos confirmados nos critérios acima):

- **M1 (já é o B1) — busca truncada sem aviso na resposta.** Passos: chamar
  `POST /api/v1/mount/recommend` com qualquer orçamento de R$ 2.000–15.000.
  Esperado: campo que avise truncamento (o contrato/BACKLOG B1 prevê
  `limit_reached`/`generated_total`). Obtido: resposta 200 sem esses campos
  (chaves: `picks, cheapest_available, configs, configs_pagination,
  review_candidates, review_candidates_pagination, explanation`) embora
  `configs+review = 50.000` = `DEFAULT_MAX_COMBOS` em 100% dos orçamentos.
  Arquivo provável: `backend/crates/core/src/mounting/generator.rs` (constante
  50_000) e o DTO de resposta em `backend/src/api/` (só há log de `limit` em
  `recommend.rs`). Severidade baixa: pelo B3 a busca percorre primeiro peças
  recomendáveis; o truncamento visível é sobre `review_candidates`.
- **M2 — API não expõe nota/tier nem preço dentro da montagem.** Passos:
  `GET /api/v1/catalog/components` ou um pick de `recommend`: nenhum componente
  traz `performance_tier`/`performance_basis`, e dentro de `configs`/`picks`
  todos os componentes vêm com `price_cents: null`, `price_id: null`,
  `prices: []` (preço só no endpoint de catálogo). Esperado (leitura do
  contrato, que mostra `"cpu": { "...": "Component" }`): dá para conferir a
  soma e a nota só com a resposta. Obtido: conferência externa exige cruzar
  com o catálogo. É intencional no código (`ComponentOut::without_prices`,
  `backend/src/api/dto.rs:131` — "sem preços por componente, como no contrato
  atual"), mas o contrato não diz isso: vira dúvida para consumidor novo da
  API. Severidade baixa (documentação de contrato), suspeita — não defeito de
  motor.
