//! `POST /api/v1/mount/check`: avaliação das peças escolhidas à mão (B2).

mod common;

use axum::http::StatusCode;
use common::{
    Standard, get, post_json, post_raw, standard, with_socket, with_specs, without_risky_kits,
};
use montador_backend::api::build_app;
use montador_backend::catalog::Catalog;
use montador_backend::catalog::loader::load_catalog_or_unavailable;
use montador_backend::config::default_catalog_path;
use montador_backend::domain::enums::{CompatStatus, ComponentType, PsuAdequacy};
use montador_backend::domain::mount::{Buying, MountRequest};
use montador_backend::mounting::bench::{BenchError, assess, exact_build, options};
use montador_backend::mounting::generator::{materialize, search_at};
use serde_json::json;

const CHECK: &str = "/api/v1/mount/check";

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|&id| id.to_owned()).collect()
}

fn codes(catalog: &Catalog, list: &[&str]) -> Vec<(&'static str, &'static str)> {
    assess(catalog, &ids(list))
        .unwrap()
        .checks
        .iter()
        .map(|check| (check.rule, check.code))
        .collect()
}

/// A garantia central: montagem completa escolhida à mão recebe a mesma avaliação do motor.
#[test]
fn complete_builds_get_the_same_answer_as_the_engine() {
    let catalog = load_catalog_or_unavailable(&default_catalog_path()).unwrap();
    let now =
        montador_backend::domain::price::parse_utc_micros(catalog.updated_at.as_deref().unwrap())
            .unwrap();
    let request = MountRequest::new(500_000);
    let found = search_at(&catalog, &request, 50_000, now).unwrap();
    assert!(found.candidates.len() > 25_000);
    for candidate in found.candidates.iter().step_by(97) {
        let config = materialize(&catalog, candidate, &request, now);
        let mut chosen: Vec<String> = config
            .selected_components()
            .iter()
            .map(|component| component.id.clone())
            .collect();
        chosen.reverse();
        let bench = assess(&catalog, &chosen).unwrap();
        assert_eq!(bench.checks, config.checks, "{}", config.id);
        assert_eq!(bench.compatibility, Some(config.compatibility));
        assert_eq!(bench.gpu_length_unverified, config.gpu_length_unverified);
        assert_eq!(bench.psu_assessment.as_ref(), Some(&config.psu_assessment));
        assert!(bench.missing_component_types.is_empty());
        let mut exact = exact_build(&catalog, &chosen, &[], Buying::default(), now)
            .unwrap()
            .unwrap();
        // Sem orçamento, nada passa dele; o resto é igual ao do motor.
        exact.financial_status = config.financial_status;
        exact.recommendation_status = config.recommendation_status;
        assert_eq!(exact, config);
        assert_eq!(
            bench.spec_conflict_component_ids.is_empty(),
            config.spec_conflict_component_ids.is_empty()
        );
    }
}

#[test]
fn a_single_part_is_never_called_compatible() {
    let catalog = standard();
    let bench = assess(&catalog, &ids(&["cpu1"])).unwrap();
    assert_eq!(bench.compatibility, None);
    assert!(bench.checks.is_empty());
    assert_eq!(
        bench.missing_component_types,
        [
            ComponentType::Motherboard,
            ComponentType::Ram,
            ComponentType::Storage,
            ComponentType::Cooler,
            ComponentType::Case,
            ComponentType::Psu,
        ]
    );
}

#[test]
fn only_pairs_that_are_present_are_checked() {
    let catalog = standard();
    assert_eq!(
        codes(&catalog, &["mb1", "cpu1"]),
        [("cpu_motherboard", "cpu_supported")]
    );
    assert_eq!(codes(&catalog, &["cpu1", "ram1", "case1"]), []);
    assert_eq!(
        codes(&catalog, &["cooler1", "case1"]),
        [("cooler_case", "cooler_height_ok")]
    );
}

#[test]
fn incompatible_wins_over_unknown_and_confirmed() {
    let catalog = Standard {
        extra_components: vec![
            with_socket("cpu-am4", ComponentType::Cpu, "AM4", &[]),
            with_specs("case-sem", ComponentType::Case, &[]),
        ],
        ..Standard::default()
    }
    .build();
    let bench = assess(&catalog, &ids(&["cpu-am4", "mb1", "ram1", "case-sem"])).unwrap();
    let statuses: Vec<CompatStatus> = bench.checks.iter().map(|check| check.status).collect();
    assert_eq!(
        statuses,
        [
            CompatStatus::Incompatible,
            CompatStatus::Confirmed,
            CompatStatus::Unknown
        ]
    );
    assert_eq!(bench.compatibility, Some(CompatStatus::Incompatible));

    let unknown = assess(&catalog, &ids(&["cpu1", "mb1", "case-sem"])).unwrap();
    assert_eq!(unknown.compatibility, Some(CompatStatus::Unknown));
}

#[test]
fn gpu_is_missing_only_when_the_cpu_does_not_document_graphics() {
    let catalog = Standard {
        extra_components: vec![with_socket("cpu-sem-dado", ComponentType::Cpu, "AM5", &[])],
        ..Standard::default()
    }
    .build();
    let missing = |list: &[&str]| {
        assess(&catalog, &ids(list))
            .unwrap()
            .missing_component_types
    };
    assert!(!missing(&["cpu1"]).contains(&ComponentType::Gpu));
    assert!(missing(&["cpu-sem-dado"]).contains(&ComponentType::Gpu));
    // Sem processador não dá para saber.
    assert!(!missing(&["mb1"]).contains(&ComponentType::Gpu));
}

#[test]
fn psu_is_only_adequate_with_the_whole_build_but_insufficient_right_away() {
    let catalog = Standard {
        extra_components: vec![with_specs(
            "psu-fraca",
            ComponentType::Psu,
            &[("wattage", "100")],
        )],
        ..Standard::default()
    }
    .build();
    assert_eq!(
        assess(&catalog, &ids(&["cpu1", "psu1"]))
            .unwrap()
            .psu_assessment,
        None
    );
    let weak = assess(&catalog, &ids(&["cpu1", "psu-fraca"]))
        .unwrap()
        .psu_assessment
        .unwrap();
    assert_eq!(weak.adequacy, PsuAdequacy::Insufficient);
}

#[test]
fn invalid_lists_are_explained() {
    let catalog = Standard {
        extra_components: vec![
            with_specs("ram2", ComponentType::Ram, &[]),
            with_specs("cabo", ComponentType::Other, &[]),
        ],
        ..Standard::default()
    }
    .build();
    assert_eq!(
        assess(&catalog, &ids(&["nada"])),
        Err(BenchError::UnknownComponent("nada".to_owned()))
    );
    assert_eq!(
        assess(&catalog, &ids(&["ram1", "ram2"])),
        Err(BenchError::DuplicateType(ComponentType::Ram))
    );
    assert_eq!(
        assess(&catalog, &ids(&["cabo"])),
        Err(BenchError::UnsupportedType("cabo".to_owned()))
    );
}

/// O mesmo limite que tira pontos da placa na recomendação (`docs/DESEMPENHO.md`) avisa quem monta à mão.
#[test]
fn a_gpu_too_strong_for_the_cpu_is_flagged() {
    let catalog = load_catalog_or_unavailable(&default_catalog_path()).unwrap();
    let flagged = |list: &[&str]| assess(&catalog, &ids(list)).unwrap().gpu_outpaces_cpu;
    let (weak, usual) = ("cpu-amd-ryzen-3-3200g", "cpu-amd-ryzen-5-5500");
    let (rtx_5060, rtx_3060) = (
        "gpu-msi-rtx5060-ventus-2x-oc",
        "gpu-husky-alpha-rtx3060-12gb",
    );
    assert!(flagged(&[weak, rtx_5060]));
    assert!(!flagged(&[weak, rtx_3060]));
    assert!(!flagged(&[usual, rtx_5060]));
    assert!(!flagged(&[rtx_5060]));
}

#[tokio::test]
async fn endpoint_answers_in_the_documented_shape() {
    let app = build_app(standard());
    let reply = post_json(&app, CHECK, json!({"component_ids": ["cpu1", "mb1"]})).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(
        reply.json(),
        json!({
            "compatibility": "confirmed",
            "compatibility_checks": [{
                "rule": "cpu_motherboard",
                "status": "confirmed",
                "reason": "cpu is in the board support list",
                "code": "cpu_supported"
            }],
            "gpu_length_unverified": null,
            "gpu_outpaces_cpu": false,
            "config": null,
            "cpu_support": {
                "cpu_id": "cpu1",
                "status": "supported",
                "min_bios": null,
                "bios_unlisted": false,
                "source": "manufacturer",
                "source_url": "https://exemplo.com/lista-de-cpus",
                "checked_at": "2026-12-22"
            },
            "missing_component_types": ["ram", "storage", "cooler", "case", "psu"],
            "psu_assessment": null,
            "spec_conflict_component_ids": []
        })
    );
}

#[tokio::test]
async fn endpoint_refuses_invalid_requests_with_the_contract_error() {
    let app = build_app(standard());
    for body in [
        json!({}),
        json!([]),
        json!({"component_ids": []}),
        json!({"component_ids": "cpu1"}),
        json!({"component_ids": ["cpu1"], "extra": 1}),
        json!({"component_ids": ["nada"]}),
        json!({"component_ids": ["cpu1", "cpu1"]}),
        json!({"component_ids": vec!["cpu1"; 9]}),
    ] {
        let reply = post_json(&app, CHECK, body.clone()).await;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(reply.json()["error_code"], "VALIDATION_ERROR", "{body}");
        assert!(reply.json()["details"].is_string());
    }
    let malformed = post_raw(&app, CHECK, b"{".to_vec()).await;
    assert_eq!(malformed.status, StatusCode::UNPROCESSABLE_ENTITY);

    assert_eq!(
        get(&app, CHECK).await.status,
        StatusCode::METHOD_NOT_ALLOWED
    );
}

#[test]
fn the_boxed_cooler_fills_the_cooler_slot() {
    let (mut components, prices) = Standard::default().parts();
    components[0].included_cooler = Some(common::included_cooler(60));
    let catalog = common::make_catalog(components, prices);

    // Processador sozinho continua sem par nenhum para confirmar.
    let alone = assess(&catalog, &ids(&["cpu1"])).unwrap();
    assert_eq!(alone.compatibility, None);
    assert!(
        !alone
            .missing_component_types
            .contains(&ComponentType::Cooler)
    );

    assert_eq!(
        codes(&catalog, &["cpu1", "mb1", "case1"]),
        [
            ("cpu_motherboard", "cpu_supported"),
            ("cooler", "cooler_included"),
            ("case", "case_form_match"),
            ("cooler_case", "cooler_height_ok"),
        ]
    );

    // Completa sem comprar cooler, e o ventilador da caixa entra na conta da fonte.
    let without = assess(
        &catalog,
        &ids(&["cpu1", "mb1", "ram1", "st1", "case1", "psu1"]),
    )
    .unwrap();
    assert!(without.missing_component_types.is_empty());
    let assessment = without.psu_assessment.unwrap();
    let fan: Vec<_> = assessment
        .estimates
        .iter()
        .filter(|estimate| estimate.component_type == ComponentType::Cooler)
        .collect();
    assert_eq!(fan.len(), 1);
    assert_eq!((fan[0].component_id, fan[0].watts), ("cpu1", 5));

    // Um cooler escolhido à mão toma o lugar do que vem na caixa.
    let chosen = codes(&catalog, &["cpu1", "mb1", "cooler1"]);
    assert!(chosen.contains(&("cooler", "cooler_socket_match")));
}

/// Numa montagem recomendada, cada peça continua servindo quando é a própria candidata.
#[test]
fn every_part_of_a_recommended_build_fits_its_own_place() {
    let catalog =
        without_risky_kits(&load_catalog_or_unavailable(&default_catalog_path()).unwrap());
    let now =
        montador_backend::domain::price::parse_utc_micros(catalog.updated_at.as_deref().unwrap())
            .unwrap();
    let request = MountRequest::new(400_000);
    let found = search_at(&catalog, &request, 50_000, now).unwrap();
    for candidate in found.candidates.iter().take(4_000).step_by(211) {
        let config = materialize(&catalog, candidate, &request, now);
        let chosen: Vec<String> = config
            .selected_components()
            .iter()
            .map(|component| component.id.clone())
            .collect();
        for part in config.selected_components() {
            let list = options(&catalog, &chosen, part.component_type).unwrap();
            assert_eq!(
                list.len(),
                catalog.components_of_type(part.component_type).count()
            );
            let own = list
                .iter()
                .find(|option| option.component_id == part.id)
                .unwrap();
            assert!(own.problems.is_empty(), "{}: {own:?}", config.id);
            assert_ne!(own.fit, Some(CompatStatus::Incompatible));
            // O armazenamento é o único sem regra nenhuma.
            assert_eq!(
                own.fit.is_none(),
                matches!(part.component_type, ComponentType::Storage)
                    || (part.component_type == ComponentType::Gpu
                        && config.gpu_length_unverified.is_some()),
                "{}: {own:?}",
                part.id
            );
        }
    }
}

#[test]
fn options_only_blame_the_part_for_its_own_pairs() {
    let mut components = Standard::default().parts().0;
    components.push(with_socket("cpu-am4", ComponentType::Cpu, "AM4", &[]));
    components.push(with_specs(
        "case-baixo",
        ComponentType::Case,
        &[("form_factor", "ATX"), ("max_cooler_height_mm", "90")],
    ));
    components.push(with_specs(
        "psu-fraca",
        ComponentType::Psu,
        &[("wattage", "100")],
    ));
    let catalog = common::make_catalog(components, Vec::new());
    let fit = |chosen: &[&str], component_type, id: &str| {
        let list = options(&catalog, &ids(chosen), component_type).unwrap();
        let option = list
            .into_iter()
            .find(|option| option.component_id == id)
            .unwrap();
        (
            option.fit,
            option
                .problems
                .iter()
                .map(|check| check.code)
                .collect::<Vec<_>>(),
        )
    };
    use CompatStatus::{Confirmed, Incompatible};
    // Bancada vazia: nada para comparar.
    assert_eq!(fit(&[], ComponentType::Cpu, "cpu1"), (None, vec![]));
    assert_eq!(
        fit(&["mb1"], ComponentType::Cpu, "cpu1"),
        (Some(Confirmed), vec![])
    );
    assert_eq!(
        fit(&["mb1"], ComponentType::Cpu, "cpu-am4"),
        (Some(Incompatible), vec!["socket_mismatch"])
    );
    // Trocar a peça do mesmo tipo ignora a que está lá.
    assert_eq!(
        fit(&["cpu-am4", "mb1"], ComponentType::Cpu, "cpu1"),
        (Some(Confirmed), vec![])
    );
    // O cooler não cabe no gabinete, e isso não é problema do processador nem da memória.
    let tall = ["mb1", "cooler1", "case-baixo"];
    assert_eq!(
        fit(&tall, ComponentType::Cooler, "cooler1"),
        (Some(Incompatible), vec!["cooler_too_tall"])
    );
    assert_eq!(
        fit(&tall, ComponentType::Cpu, "cpu1"),
        (Some(Confirmed), vec![])
    );
    assert_eq!(
        fit(&tall, ComponentType::Ram, "ram1"),
        (Some(Confirmed), vec![])
    );
    // A fonte fraca já reprova com a montagem incompleta, e a boa só se confirma com ela completa.
    assert_eq!(
        fit(&["cpu1", "mb1"], ComponentType::Psu, "psu-fraca"),
        (Some(Incompatible), vec!["psu_wattage_insufficient"])
    );
    assert_eq!(
        fit(&["cpu1", "mb1"], ComponentType::Psu, "psu1"),
        (None, vec![])
    );
    let full = ["cpu1", "mb1", "ram1", "st1", "cooler1", "case1"];
    assert_eq!(
        fit(&full, ComponentType::Psu, "psu1"),
        (Some(Confirmed), vec![])
    );
}

#[tokio::test]
async fn options_endpoint_answers_and_refuses_in_the_contract_shape() {
    const OPTIONS: &str = "/api/v1/mount/options";
    let app = build_app(standard());
    let reply = post_json(
        &app,
        OPTIONS,
        json!({"component_ids": ["mb1"], "component_type": "cpu"}),
    )
    .await;
    assert_eq!(reply.status, 200);
    assert_eq!(
        reply.json(),
        json!({
            "component_type": "cpu",
            "options": [{
                "component_id": "cpu1",
                "fit": "confirmed",
                "missing_component_types": ["ram", "storage", "cooler", "case", "psu"],
                "problems": [],
            }],
        })
    );
    for body in [
        json!({"component_ids": ["mb1"]}),
        json!({"component_ids": ["mb1"], "component_type": "other"}),
        json!({"component_ids": ["mb1"], "component_type": "teclado"}),
        json!({"component_ids": ["fantasma"], "component_type": "cpu"}),
        json!({"component_ids": ["mb1", "mb1"], "component_type": "cpu"}),
        json!({"component_ids": ["mb1"], "component_type": "cpu", "extra": 1}),
    ] {
        let reply = post_json(&app, OPTIONS, body.clone()).await;
        assert_eq!(reply.status, 422, "{body}");
        common::assert_error_shape(&reply.json(), "VALIDATION_ERROR");
    }
    assert_eq!(get(&app, OPTIONS).await.status, 405);
}

#[test]
fn exact_build_only_exists_for_a_complete_and_possible_list() {
    let catalog = standard();
    let now = 0;
    let all = ids(&["cpu1", "mb1", "ram1", "st1", "cooler1", "case1", "psu1"]);
    let build = |list: &[String], owned: &[&str]| {
        exact_build(&catalog, list, &ids(owned), Buying::default(), now)
    };
    let config = build(&all, &[]).unwrap().unwrap();
    assert_eq!(config.selected_components().len(), all.len());
    // A peça que a pessoa já tem fica na montagem, mas fora do total.
    let owned = build(&all, &["cpu1"]).unwrap().unwrap();
    assert_eq!(owned.owned_component_ids, ["cpu1"]);
    assert!(owned.known_subtotal.amount_cents < config.known_subtotal.amount_cents);
    // Faltando uma peça, não há montagem para somar.
    assert_eq!(build(&all[1..], &[]).unwrap(), None);
    assert_eq!(
        build(&all[1..], &["cpu1"]).unwrap_err(),
        BenchError::OwnedNotChosen("cpu1".to_owned())
    );
    let catalog = Standard {
        extra_components: vec![with_socket(
            "cpu-am4",
            ComponentType::Cpu,
            "AM4",
            &[("integrated_graphics", "true")],
        )],
        ..Standard::default()
    }
    .build();
    let mut mismatched = all.clone();
    mismatched[0] = "cpu-am4".to_owned();
    let bench = assess(&catalog, &mismatched).unwrap();
    assert_eq!(bench.compatibility, Some(CompatStatus::Incompatible));
    assert!(bench.missing_component_types.is_empty());
    assert_eq!(
        exact_build(&catalog, &mismatched, &[], Buying::default(), now).unwrap(),
        None
    );
}

#[tokio::test]
async fn check_endpoint_returns_the_complete_build_with_the_owned_parts_free() {
    let app = build_app(standard());
    let parts = ["cpu1", "mb1", "ram1", "st1", "cooler1", "case1", "psu1"];
    let total = |body: serde_json::Value| {
        let app = app.clone();
        async move {
            let reply = post_json(&app, CHECK, body).await;
            assert_eq!(reply.status, 200);
            reply.json()["config"]["known_subtotal_cents"].clone()
        }
    };
    assert_eq!(total(json!({"component_ids": parts})).await, 280_000);
    assert_eq!(
        total(json!({"component_ids": parts, "owned_component_ids": ["cpu1"]})).await,
        180_000
    );
    assert_eq!(
        total(json!({"component_ids": ["cpu1", "mb1"]})).await,
        serde_json::Value::Null
    );
    // Sem loja informando PIX, pagar no PIX não muda nada.
    assert_eq!(
        total(json!({"component_ids": parts, "pay_with_pix": true})).await,
        280_000
    );
    let reply = post_json(
        &app,
        CHECK,
        json!({"component_ids": ["cpu1"], "owned_component_ids": ["mb1"]}),
    )
    .await;
    assert_eq!(reply.status, 422);
    common::assert_error_shape(&reply.json(), "VALIDATION_ERROR");
}
