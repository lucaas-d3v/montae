//! Regras de `POST /api/v1/mount/recommend` que dependem da resposta: motivos, explicação e paginação.

use std::collections::BTreeMap;

use axum::http::StatusCode;
use serde_json::value::RawValue;

use super::dto::{
    BuildConfigOut, MountRecommendResponse, NextUpgradeOut, PageInfoOut, PickOut, PixUpgradeOut,
    ReviewCandidateOut, ReviewReasonOut, WithoutRiskOut,
};
use super::errors::ApiError;
use super::validation::{PageNumber, Pagination, existing_parts_error};
use crate::catalog::Catalog;
use crate::domain::enums::{
    CompatStatus, Currency, FinancialStatus, PsuAdequacy, RecommendationStatus,
};
use crate::domain::mount::MountRequest;
use crate::domain::price::Money;
use crate::mounting::build::{BuildConfig, GenerationResult};
use crate::mounting::generator::{Candidate, DEFAULT_MAX_COMBOS, materialize, search_at};
use crate::mounting::picks;
use crate::py::datetime::{civil_from_days, now_utc_micros};

/// Brasília não tem horário de verão desde 2019: o fuso é UTC−3 fixo.
const BRASILIA_OFFSET_MICROS: i64 = 3 * 3_600_000_000;

/// `DD/MM` do instante no horário de Brasília (UTC−3).
pub fn format_day_month_br(utc_micros: i64) -> String {
    let days = (utc_micros - BRASILIA_OFFSET_MICROS).div_euclid(86_400_000_000);
    let (_year, month, day) = civil_from_days(days);
    format!("{day:02}/{month:02}")
}

/// `R$ 1.234,56` em BRL; `USD 12.34` nas demais moedas.
pub fn format_money(money: Money) -> String {
    if money.currency != Currency::Brl {
        #[allow(clippy::cast_precision_loss)]
        let amount = money.amount_cents as f64 / 100.0;
        return format!("{} {amount:.2}", money.currency.as_str());
    }
    let reais = (money.amount_cents / 100).to_string();
    let cents = money.amount_cents % 100;
    let mut grouped = String::with_capacity(reais.len() + reais.len() / 3);
    for (index, digit) in reais.chars().enumerate() {
        if index > 0 && (reais.len() - index).is_multiple_of(3) {
            grouped.push('.');
        }
        grouped.push(digit);
    }
    format!("R$ {grouped},{cents:02}")
}

/// Texto de `details` de `NO_CONFIG_MATCH`.
pub fn no_config_details(result: &GenerationResult<'_>, catalog: &Catalog) -> String {
    let count = |predicate: &dyn Fn(&BuildConfig<'_>) -> bool| {
        result.configs.iter().filter(|c| predicate(c)).count()
    };
    let total = result.configs.len();
    let recommended = count(&|c| c.recommendation_status == RecommendationStatus::Recommended);
    let compatibility_confirmed = count(&|c| c.compatibility == CompatStatus::Confirmed);
    let psu = |state: PsuAdequacy| count(&|c| c.psu_adequacy() == state);
    let financial = |state: FinancialStatus| count(&|c| c.financial_status == state);

    let mut rejections: BTreeMap<String, u64> = BTreeMap::new();
    for rejection in &result.rejected {
        let key = if rejection.detail.is_empty() {
            rejection.reason.to_owned()
        } else {
            format!("{}:{}", rejection.reason, rejection.detail)
        };
        *rejections.entry(key).or_default() += 1;
    }
    let rejection_text = if rejections.is_empty() {
        "nenhuma".to_owned()
    } else {
        rejections
            .iter()
            .map(|(reason, count)| format!("{reason}={count}"))
            .collect::<Vec<_>>()
            .join(", ")
    };

    let mut catalog_text = format!(
        "catálogo={}; componentes={}",
        catalog.state.as_str(),
        catalog.components.len()
    );
    if let Some(explanation) = catalog.explanation.as_deref().filter(|e| !e.is_empty()) {
        catalog_text.push_str(&format!("; explicação do catálogo: {explanation}"));
    }
    format!(
        "{catalog_text}; configurações geradas={total}; recomendadas={recommended}; \
         em revisão={review}; compatibilidade confirmada={compatibility_confirmed}; \
         compatibilidade desconhecida={compatibility_unknown}; \
         fonte adequada pelo modelo={adequate}; fonte confirmada={psu_confirmed}; \
         fonte desconhecida={psu_unknown}; fonte insuficiente={psu_insufficient}; \
         dentro do orçamento={within}; acima do orçamento={over}; \
         custo indeterminado={indeterminate}; limite_atingido={limit}; \
         rejeições: {rejection_text}",
        review = total - recommended,
        compatibility_unknown = total - compatibility_confirmed,
        adequate = psu(PsuAdequacy::AdequateByModel),
        psu_confirmed = psu(PsuAdequacy::Confirmed),
        psu_unknown = psu(PsuAdequacy::Unknown),
        psu_insufficient = psu(PsuAdequacy::Insufficient),
        within = financial(FinancialStatus::WithinBudget),
        over = financial(FinancialStatus::OverBudget),
        indeterminate = financial(FinancialStatus::Indeterminate),
        limit = result.limit_reached,
    )
}

fn owned(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|&id| id.to_owned()).collect()
}

/// Motivos específicos de uma configuração não entrar em `configs`.
pub fn review_reasons(config: &BuildConfig<'_>) -> Vec<ReviewReasonOut> {
    let mut reasons = Vec::new();
    let mut push = |code, message: String, rule, component_ids| {
        reasons.push(ReviewReasonOut {
            code,
            message,
            rule,
            component_ids,
        });
    };
    let assessment = &config.psu_assessment;

    if config.compatibility == CompatStatus::Unknown {
        let unknown: Vec<_> = config
            .checks
            .iter()
            .filter(|check| check.status == CompatStatus::Unknown)
            .collect();
        if unknown.is_empty() {
            push(
                "compatibility_unknown",
                "A compatibilidade dos componentes não pôde ser confirmada.".to_owned(),
                None,
                Vec::new(),
            );
        }
        for check in unknown {
            let component_ids = match check.rule {
                "ram" => config.ram.iter().map(|c| c.id.clone()).collect(),
                "cpu_motherboard" => vec![config.cpu.id.clone(), config.motherboard.id.clone()],
                "cooler_case" => vec![
                    config.cooler.unwrap_or(config.cpu).id.clone(),
                    config.case.id.clone(),
                ],
                _ => Vec::new(),
            };
            push(
                "compatibility_unknown",
                check.reason.to_owned(),
                Some(check.rule),
                component_ids,
            );
        }
    }

    match config.psu_adequacy() {
        PsuAdequacy::Unknown => {
            let (message, component_ids) = match assessment.code {
                "missing_power_data" => (
                    format!(
                        "Dados publicados de consumo ausentes para: {}; \
                         a adequação da fonte não pode ser confirmada.",
                        assessment.missing_component_ids.join(", ")
                    ),
                    owned(&assessment.missing_component_ids),
                ),
                "missing_psu_wattage" | "invalid_psu_wattage" => (
                    "A potência nominal da fonte não está disponível de forma utilizável."
                        .to_owned(),
                    vec![config.psu.id.clone()],
                ),
                _ => (
                    assessment.reason.clone(),
                    owned(&assessment.missing_component_ids),
                ),
            };
            push("psu_unknown", message, Some("psu"), component_ids);
        }
        PsuAdequacy::Insufficient => push(
            "psu_insufficient",
            assessment.reason.clone(),
            Some("psu"),
            vec![config.psu.id.clone()],
        ),
        PsuAdequacy::AdequateByModel | PsuAdequacy::Confirmed => {}
    }

    match config.financial_status {
        FinancialStatus::OverBudget => {
            let total = config
                .total
                .map_or_else(|| "desconhecido".to_owned(), format_money);
            push(
                "over_budget",
                format!(
                    "O total {total} excede o orçamento; subtotal conhecido: {}.",
                    format_money(config.known_subtotal)
                ),
                None,
                Vec::new(),
            );
        }
        FinancialStatus::Indeterminate => {
            let missing = if config.missing_price_component_ids.is_empty() {
                "componentes sem preço".to_owned()
            } else {
                config.missing_price_component_ids.join(", ")
            };
            push(
                "cost_indeterminate",
                format!(
                    "Faltam preços em {} para: {missing}. Subtotal conhecido: {}.",
                    config.currency.as_str(),
                    format_money(config.known_subtotal)
                ),
                None,
                owned(&config.missing_price_component_ids),
            );
        }
        FinancialStatus::WithinBudget => {}
    }

    if !config.stale_price_component_ids.is_empty() {
        push(
            "stale_price",
            format!(
                "Preços desatualizados para: {}.",
                config.stale_price_component_ids.join(", ")
            ),
            None,
            owned(&config.stale_price_component_ids),
        );
    }
    if !config.unavailable_component_ids.is_empty() {
        push(
            "unavailable_offer",
            format!(
                "Oferta indisponível na última observação para: {}.",
                config.unavailable_component_ids.join(", ")
            ),
            None,
            owned(&config.unavailable_component_ids),
        );
    }
    if !config.availability_unknown_component_ids.is_empty() {
        push(
            "availability_unknown",
            format!(
                "Disponibilidade não informada para: {}.",
                config.availability_unknown_component_ids.join(", ")
            ),
            None,
            owned(&config.availability_unknown_component_ids),
        );
    }
    if !config.incomparable_price_component_ids.is_empty() {
        push(
            "incomparable_price",
            format!(
                "Há preço apenas em outra moeda para: {}; nenhuma conversão foi feita.",
                config.incomparable_price_component_ids.join(", ")
            ),
            None,
            owned(&config.incomparable_price_component_ids),
        );
    }
    if !config.spec_conflict_component_ids.is_empty() {
        push(
            "spec_conflict",
            format!(
                "Há conflito de especificações registrado para: {}.",
                config.spec_conflict_component_ids.join(", ")
            ),
            None,
            owned(&config.spec_conflict_component_ids),
        );
    }
    if reasons.is_empty() {
        reasons.push(ReviewReasonOut {
            code: "not_recommended",
            message: "A configuração não atende aos critérios de recomendação.".to_owned(),
            rule: None,
            component_ids: Vec::new(),
        });
    }
    reasons
}

fn explanation(
    total: usize,
    reviewed: &[&Candidate<'_>],
    first_reasons: Vec<ReviewReasonOut>,
) -> Option<String> {
    let first = reviewed.first()?;
    let mut codes: BTreeMap<&str, u64> = BTreeMap::new();
    for candidate in reviewed {
        candidate.count_review_codes(&mut codes);
    }
    let reason_text = codes
        .iter()
        .map(|(code, count)| format!("{code}={count}"))
        .collect::<Vec<_>>()
        .join(", ");
    let first_reasons = first_reasons
        .into_iter()
        .map(|reason| reason.message)
        .collect::<Vec<_>>()
        .join("; ");
    Some(format!(
        "Nenhuma configuração atende simultaneamente a compatibilidade confirmada, \
         adequação da fonte suficiente (adequate_by_model ou confirmed), preço atual e orçamento. \
         Foram geradas {total} configurações e {} estão em review_candidates. \
         Motivos: {reason_text}. Primeiro candidato na ordem determinística: {}. {first_reasons}",
        reviewed.len(),
        first.id
    ))
}

fn paginate<'s, T>(items: &'s [T], page: &PageNumber, page_size: u64) -> (&'s [T], PageInfoOut) {
    let total = items.len() as u64;
    let total_pages = total.div_ceil(page_size);
    let page_value = page.as_u64();
    let start = page_value
        .and_then(|value| (value - 1).checked_mul(page_size))
        .map_or(items.len(), |value| {
            usize::try_from(value)
                .unwrap_or(usize::MAX)
                .min(items.len())
        });
    let end = usize::try_from(page_size)
        .ok()
        .and_then(|size| start.checked_add(size))
        .map_or(items.len(), |value| value.min(items.len()));
    let has_next = page_value.is_some_and(|value| value < total_pages);
    let info = PageInfoOut {
        page: RawValue::from_string(page.as_decimal().to_owned())
            .expect("um inteiro decimal é JSON válido"),
        page_size,
        total,
        total_pages,
        has_next,
        next_page: if has_next {
            page_value.map(|value| value + 1)
        } else {
            None
        },
    };
    (&items[start..end], info)
}

fn materialize_page<'a>(
    catalog: &'a Catalog,
    page: &[&Candidate<'a>],
    request: &MountRequest,
    now_utc_micros: i64,
) -> Vec<BuildConfig<'a>> {
    page.iter()
        .map(|candidate| materialize(catalog, candidate, request, now_utc_micros))
        .collect()
}

fn no_match(result: &GenerationResult<'_>, catalog: &Catalog, request: &MountRequest) -> ApiError {
    ApiError::new(
        StatusCode::UNPROCESSABLE_ENTITY,
        "NO_CONFIG_MATCH",
        if request.must_use_existing.is_empty() && request.owned_component_ids.is_empty() {
            "Não foi possível gerar nenhuma configuração com o catálogo atual."
        } else {
            "Nenhuma montagem compatível usa todas as peças escolhidas."
        },
        Some(no_config_details(result, catalog)),
    )
}

/// A montagem recomendável mais barata, sem limite de orçamento e mantendo as peças fixadas.
fn cheapest_available<'a>(
    catalog: &'a Catalog,
    request: &MountRequest,
    now_utc_micros: i64,
) -> Option<BuildConfig<'a>> {
    let unlimited = MountRequest {
        budget_cents: u128::MAX,
        ..request.clone()
    };
    let found = search_at(catalog, &unlimited, DEFAULT_MAX_COMBOS, now_utc_micros).ok()?;
    let recommended: Vec<&Candidate<'_>> = found
        .candidates
        .iter()
        .take_while(|candidate| {
            candidate.recommendation_status == RecommendationStatus::Recommended
        })
        .collect();
    picks::cheapest(&recommended)
        .map(|candidate| materialize(catalog, candidate, &unlimited, now_utc_micros))
}

/// Executa o motor e serializa a resposta. É trabalho de CPU: quem chama usa uma thread bloqueante.
pub fn recommend(
    catalog: &Catalog,
    request: &MountRequest,
    pagination: &Pagination,
) -> Result<Vec<u8>, ApiError> {
    recommend_at(catalog, request, pagination, now_utc_micros())
}

/// Refaz a busca com o preço no PIX: o desconto às vezes paga uma placa de vídeo melhor pelo mesmo
/// valor.
fn pix_upgrade<'a>(
    catalog: &'a Catalog,
    request: &MountRequest,
    card_best: Option<&Candidate<'_>>,
    now_utc_micros: i64,
) -> Option<(picks::PixGain, BuildConfig<'a>)> {
    if request.pay_with_pix {
        return None;
    }
    let in_pix = MountRequest {
        pay_with_pix: true,
        ..request.clone()
    };
    let found = search_at(catalog, &in_pix, DEFAULT_MAX_COMBOS, now_utc_micros).ok()?;
    let recommended: Vec<&Candidate<'_>> = found
        .candidates
        .iter()
        .filter(|candidate| candidate.recommendation_status == RecommendationStatus::Recommended)
        .collect();
    let best = picks::choose(&recommended, request.usage).last()?.candidate;
    let gain = picks::pix_gain(card_best, best, request.usage)?;
    Some((gain, materialize(catalog, best, &in_pix, now_utc_micros)))
}

/// `recommend` com o instante de referência da freshness explícito.
pub fn recommend_at(
    catalog: &Catalog,
    request: &MountRequest,
    pagination: &Pagination,
    now_utc_micros: i64,
) -> Result<Vec<u8>, ApiError> {
    let found =
        search_at(catalog, request, DEFAULT_MAX_COMBOS, now_utc_micros).map_err(|error| {
            existing_parts_error(
                &error,
                &request.must_use_existing,
                &request.owned_component_ids,
            )
        })?;
    if found.candidates.is_empty() {
        let result = GenerationResult {
            configs: Vec::new(),
            rejected: found.rejected,
            limit_reached: found.limit_reached,
        };
        return Err(no_match(&result, catalog, request));
    }

    let (recommended, reviewed): (Vec<&Candidate<'_>>, Vec<&Candidate<'_>>) =
        found.candidates.iter().partition(|candidate| {
            candidate.recommendation_status == RecommendationStatus::Recommended
        });
    let (recommended_page, configs_pagination) = paginate(
        &recommended,
        &pagination.config_page,
        pagination.config_page_size,
    );
    let (reviewed_page, review_candidates_pagination) = paginate(
        &reviewed,
        &pagination.review_page,
        pagination.review_page_size,
    );

    let recommended_configs = materialize_page(catalog, recommended_page, request, now_utc_micros);
    let reviewed_configs = materialize_page(catalog, reviewed_page, request, now_utc_micros);
    let explanation = if recommended.is_empty() {
        let first_reasons = reviewed
            .first()
            .map(|candidate| {
                review_reasons(&materialize(catalog, candidate, request, now_utc_micros))
            })
            .unwrap_or_default();
        explanation(found.candidates.len(), &reviewed, first_reasons)
    } else {
        None
    };

    let chosen = picks::choose(&recommended, request.usage);
    let upgrade = chosen
        .last()
        .and_then(|best| {
            picks::next_upgrade(
                best.candidate,
                &reviewed,
                request.budget_cents,
                request.usage,
            )
        })
        .map(|upgrade| {
            let config = materialize(catalog, upgrade.candidate, request, now_utc_micros);
            (upgrade, config)
        });
    let pix_upgrade = pix_upgrade(
        catalog,
        request,
        chosen.last().map(|best| best.candidate),
        now_utc_micros,
    );
    let left_out = picks::cheapest_left_out(&recommended, &chosen)
        .map(|candidate| materialize(catalog, candidate, request, now_utc_micros));
    let picked: Vec<_> = chosen
        .into_iter()
        .map(|pick| {
            let config = materialize(catalog, pick.candidate, request, now_utc_micros);
            let safer = picks::without_risk(pick.candidate, &found.candidates, request.usage);
            (pick.kind, config, safer)
        })
        .collect();
    let cheapest = if recommended.is_empty() {
        cheapest_available(catalog, request, now_utc_micros)
    } else {
        None
    };

    let response = MountRecommendResponse {
        picks: picked
            .iter()
            .map(|(kind, config, safer)| PickOut {
                kind: *kind,
                config: BuildConfigOut::from(config),
                without_risk: safer.and_then(|candidate| {
                    Some(WithoutRiskOut {
                        component_ids: candidate.id.split('|').collect(),
                        total_price_cents: candidate.total_cents?,
                    })
                }),
            })
            .collect(),
        cheapest_available: cheapest.as_ref().map(BuildConfigOut::from),
        cheapest_within_budget: left_out.as_ref().map(BuildConfigOut::from),
        next_upgrade: upgrade.as_ref().map(|(upgrade, config)| NextUpgradeOut {
            config: BuildConfigOut::from(config),
            over_budget_cents: upgrade.over_budget_cents,
            improved: &upgrade.improved,
        }),
        pix_upgrade: pix_upgrade.as_ref().map(|(gain, config)| PixUpgradeOut {
            config: BuildConfigOut::from(config),
            improved: &gain.improved,
            reduced: &gain.reduced,
        }),
        configs: recommended_configs
            .iter()
            .map(BuildConfigOut::from)
            .collect(),
        configs_pagination,
        review_candidates: reviewed_configs
            .iter()
            .map(|config| ReviewCandidateOut {
                config: BuildConfigOut::from(config),
                review_reasons: review_reasons(config),
            })
            .collect(),
        review_candidates_pagination,
        limit_reached: found.limit_reached,
        explanation,
    };
    Ok(serde_json::to_vec(&response).expect("a resposta é sempre serializável"))
}
