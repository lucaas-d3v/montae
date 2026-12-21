//! Porte de `tests/integration/test_api.py`, mais os comportamentos de transporte do contrato.

mod common;

use std::pin::Pin;
use std::task::{Context, Poll};

use axum::Router;
use axum::body::{Body, Bytes, HttpBody};
use axum::http::{Method, Request, StatusCode, header};
use axum::routing::get as get_route;
use common::{
    RECOMMEND, Reply, Standard, assert_error_shape, get, make_catalog, make_component,
    make_price_in, post_json, post_raw, send, standard, with_specs,
};
use montador_backend::api::app::{MAX_BODY_BYTES, apply_layers};
use montador_backend::api::cors::AllowedOrigins;
use montador_backend::api::{build_app, build_app_with_origins};
use montador_backend::catalog::{Catalog, CatalogParts};
use montador_backend::domain::component::Component;
use montador_backend::domain::enums::{ComponentType, Currency, Platform};
use serde_json::{Value, json};

fn client() -> Router {
    build_app(standard())
}

fn default_client() -> Router {
    build_app(Catalog::empty(None))
}

async fn recommend(app: &Router, budget: u64) -> Reply {
    post_json(
        app,
        RECOMMEND,
        json!({"budget_cents": budget, "currency": "BRL"}),
    )
    .await
}

fn str_set(value: &Value) -> Vec<&str> {
    let mut items: Vec<&str> = value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    items.sort_unstable();
    items
}

const ALL_IDS_SORTED: [&str; 7] = ["case1", "cooler1", "cpu1", "mb1", "psu1", "ram1", "st1"];

#[tokio::test]
async fn health_endpoint() {
    let response = get(&client(), "/health").await;
    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.headers[header::CONTENT_TYPE], "application/json");
    assert_eq!(response.json(), json!({"status": "ok"}));
}

#[tokio::test]
async fn default_catalog_endpoint_is_empty() {
    let response = get(&default_client(), "/api/v1/catalog/components").await;
    assert_eq!(response.status, StatusCode::OK);
    let body = response.json();
    assert_eq!(body["components"], json!([]));
    assert_eq!(body["catalog"]["state"], "empty");
    assert_eq!(body["catalog"]["component_count"], 0);
    assert_eq!(body["catalog"]["price_count"], 0);
    assert!(body["explanation"].is_string());
}

#[tokio::test]
async fn catalog_endpoint_serializes_injected_components() {
    let component = Component {
        brand: Some("Fabricante".to_owned()),
        notes: Some("nota".to_owned()),
        socket: Some("AM5".to_owned()),
        platform: Platform::AmdAm5,
        ..with_specs("cpu1", ComponentType::Cpu, &[("tdp_watts", "120")])
    };
    let app = build_app(
        Catalog::new(CatalogParts {
            components: vec![component],
            ..CatalogParts::default()
        })
        .unwrap(),
    );
    let body = get(&app, "/api/v1/catalog/components").await.json();
    let first = &body["components"][0];
    assert_eq!(first["id"], "cpu1");
    assert_eq!(first["component_type"], "cpu");
    assert_eq!(first["brand"], "Fabricante");
    assert_eq!(first["platform"], "amd_am5");
    assert_eq!(first["socket"], "AM5");
    assert_eq!(first["specs"], json!({"tdp_watts": "120"}));
    assert_eq!(first["notes"], "nota");
    assert_eq!(first["spec_conflicts"], json!([]));
    assert!(first["image_url"].is_null());
    assert!(first["image_source_url"].is_null());
    assert!(first["image_verified_at"].is_null());
    assert_eq!(body["catalog"]["state"], "loaded");
    assert_eq!(body["catalog"]["component_count"], 1);
    assert_eq!(body["catalog"]["price_count"], 0);
    assert!(body["explanation"].is_null());
}

#[tokio::test]
async fn catalog_endpoint_exposes_prices_and_prefers_brl() {
    let mut brl = make_price_in("cpu1", 200, Currency::Brl);
    brl.url = Some("https://example.test/a".to_owned());
    brl.note = Some("nota".to_owned());
    let app = build_app(make_catalog(
        vec![
            make_component("cpu1", ComponentType::Cpu),
            make_component("ram1", ComponentType::Ram),
        ],
        vec![
            make_price_in("cpu1", 100, Currency::Usd),
            brl,
            make_price_in("ram1", 300, Currency::Eur),
        ],
    ));
    let body = get(&app, "/api/v1/catalog/components").await.json();
    let cpu = &body["components"][0];
    assert_eq!(cpu["price_cents"], 200);
    assert_eq!(cpu["price_currency"], "BRL");
    assert_eq!(cpu["price_url"], "https://example.test/a");
    assert_eq!(cpu["price_note"], "nota");
    assert_eq!(cpu["prices"].as_array().unwrap().len(), 2);
    let ram = &body["components"][1];
    assert_eq!(ram["price_cents"], 300);
    assert_eq!(ram["price_currency"], "EUR");
}

#[tokio::test]
async fn recommend_returns_ranked_eligible_config() {
    let response = recommend(&client(), 300_000).await;
    assert_eq!(response.status, StatusCode::OK);
    let body = response.json();
    assert!(body["explanation"].is_null());
    assert_eq!(body["review_candidates"], json!([]));
    assert_eq!(body["generated_total"], 1);
    assert_eq!(body["limit_reached"], false);
    let configs = body["configs"].as_array().unwrap();
    assert_eq!(configs.len(), 1);
    let config = &configs[0];
    assert_eq!(config["id"], "cpu1|mb1|ram1|st1|cooler1|case1|psu1");
    assert_eq!(config["total_price_cents"], 280_000);
    assert_eq!(config["currency"], "BRL");
    assert_eq!(config["compatibility"], "confirmed");
    assert_eq!(config["compatibility_notes"], json!([]));
    assert_eq!(config["psu_adequacy"], "adequate_by_model");
    assert_eq!(config["psu_assessment"]["adequacy"], "adequate_by_model");
    assert_eq!(config["psu_assessment"]["method"], "psu-v1");
    assert_eq!(config["recommendation_status"], "recommended");
    assert_eq!(config["financial_status"], "within_budget");
    assert_eq!(config["known_subtotal_cents"], 280_000);
    for field in [
        "missing_price_component_ids",
        "stale_price_component_ids",
        "power_missing_component_ids",
        "incomparable_price_component_ids",
        "spec_conflict_component_ids",
        "out_of_stock_component_ids",
    ] {
        assert_eq!(config[field], json!([]), "{field}");
    }
    let rules: Vec<&str> = config["compatibility_checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|check| check["rule"].as_str().unwrap())
        .collect();
    assert_eq!(rules, ["cpu_motherboard", "ram", "cooler", "case"]);
    assert!(config["gpu"].is_null());
    assert_eq!(config["cpu"]["id"], "cpu1");
    assert_eq!(config["ram"][0]["id"], "ram1");
    assert_eq!(config["psu"]["id"], "psu1");
    assert_eq!(
        body["configs_pagination"],
        json!({"page": 1, "page_size": 20, "total": 1, "total_pages": 1, "has_next": false, "next_page": null})
    );
    assert_eq!(body["review_candidates_pagination"]["total"], 0);
}

#[tokio::test]
async fn build_components_do_not_carry_individual_prices() {
    let body = recommend(&client(), 300_000).await.json();
    let cpu = &body["configs"][0]["cpu"];
    assert!(cpu["price_cents"].is_null());
    assert_eq!(cpu["prices"], json!([]));
}

#[tokio::test]
async fn recommend_serializes_complete_gpu_cooler_and_case_build() {
    let app = build_app(
        Standard {
            cpu_specs: Some(vec![
                ("power_draw_watts", "105"),
                ("integrated_graphics", "no"),
            ]),
            include_gpu: true,
            prices: Some(vec![
                ("cpu1", 100_000),
                ("mb1", 80_000),
                ("ram1", 30_000),
                ("st1", 20_000),
                ("psu1", 25_000),
                ("cooler1", 10_000),
                ("case1", 15_000),
                ("gpu1", 50_000),
            ]),
            ..Standard::default()
        }
        .build(),
    );
    let body = recommend(&app, 400_000).await.json();
    let config = &body["configs"][0];
    assert_eq!(config["id"], "cpu1|mb1|ram1|st1|gpu1|cooler1|case1|psu1");
    assert_eq!(config["recommendation_status"], "recommended");
    assert_eq!(config["total_price_cents"], 330_000);
    assert_eq!(config["gpu"]["id"], "gpu1");
    assert_eq!(config["cooler"]["id"], "cooler1");
    assert_eq!(config["case"]["id"], "case1");
    let rules: Vec<&str> = config["compatibility_checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|check| check["rule"].as_str().unwrap())
        .collect();
    assert_eq!(rules, ["cpu_motherboard", "ram", "cooler", "case", "gpu"]);
}

#[tokio::test]
async fn recommend_inclusive_budget_boundary() {
    let body = recommend(&client(), 280_000).await.json();
    assert_eq!(body["configs"][0]["financial_status"], "within_budget");
}

#[tokio::test]
async fn recommend_over_budget_returns_review_candidate() {
    let response = recommend(&client(), 279_999).await;
    assert_eq!(response.status, StatusCode::OK);
    let body = response.json();
    assert_eq!(body["configs"], json!([]));
    let candidate = &body["review_candidates"][0];
    assert_eq!(candidate["financial_status"], "over_budget");
    assert_eq!(candidate["total_price_cents"], 280_000);
    assert_eq!(candidate["recommendation_status"], "review");
    assert_eq!(candidate["psu_adequacy"], "adequate_by_model");
    assert_eq!(candidate["review_reasons"][0]["code"], "over_budget");
    assert_eq!(
        candidate["review_reasons"][0]["message"],
        "O total R$ 2.800,00 excede o orçamento; subtotal conhecido: R$ 2.800,00."
    );
    assert_eq!(body["review_candidates_pagination"]["total"], 1);
    let explanation = body["explanation"].as_str().unwrap();
    assert!(explanation.contains("over_budget=1"));
    assert!(!explanation.contains("279999"));
}

#[tokio::test]
async fn recommend_missing_prices_reports_indeterminate_cost() {
    let app = build_app(
        Standard {
            prices: Some(vec![]),
            ..Standard::default()
        }
        .build(),
    );
    let body = recommend(&app, 300_000).await.json();
    assert_eq!(body["configs"], json!([]));
    let candidate = &body["review_candidates"][0];
    assert_eq!(candidate["financial_status"], "indeterminate");
    assert!(candidate["total_price_cents"].is_null());
    assert_eq!(candidate["known_subtotal_cents"], 0);
    assert_eq!(
        str_set(&candidate["missing_price_component_ids"]),
        ALL_IDS_SORTED
    );
    assert_eq!(candidate["review_reasons"][0]["code"], "cost_indeterminate");
    let explanation = body["explanation"].as_str().unwrap();
    assert!(explanation.contains("cost_indeterminate=1"));
    assert!(!explanation.to_lowercase().contains("custo indeterminado"));
}

#[tokio::test]
async fn recommend_unknown_compatibility_is_not_a_recommendation() {
    let app = build_app(
        Standard {
            cpu_socket: None,
            mb_socket: None,
            cpu_platform: Platform::Unknown,
            mb_platform: Platform::Unknown,
            ..Standard::default()
        }
        .build(),
    );
    let body = recommend(&app, 300_000).await.json();
    assert_eq!(body["configs"], json!([]));
    let candidate = &body["review_candidates"][0];
    assert_eq!(candidate["compatibility"], "unknown");
    let reason = candidate["review_reasons"]
        .as_array()
        .unwrap()
        .iter()
        .find(|reason| reason["rule"] == "cpu_motherboard")
        .unwrap();
    assert_eq!(reason["code"], "compatibility_unknown");
    assert_eq!(reason["component_ids"], json!(["cpu1", "mb1"]));
    assert!(
        body["explanation"]
            .as_str()
            .unwrap()
            .contains("compatibility_unknown")
    );
}

#[tokio::test]
async fn recommend_invalid_input_returns_validation_error() {
    let app = client();
    for payload in [
        json!({}),
        json!({"budget_cents": -1}),
        json!({"budget_cents": 1000, "currency": "GBP"}),
        json!({"budget_cents": 1000, "unexpected": true}),
        json!({"budget_cents": "abc"}),
        json!({"budget_cents": "123"}),
        json!({"budget_cents": true}),
        json!({"budget_cents": 1000, "prefer_lower_price": "true"}),
        json!({"budget_cents": 1000, "must_use_existing": [""]}),
    ] {
        let response = post_json(&app, RECOMMEND, payload.clone()).await;
        assert_eq!(
            response.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{payload}"
        );
        let body = response.json();
        assert_error_shape(&body, "VALIDATION_ERROR");
        assert!(!body["details"].as_str().unwrap().is_empty());
    }
}

#[tokio::test]
async fn recommend_malformed_json_returns_validation_error() {
    let response = post_raw(&client(), RECOMMEND, b"{".to_vec()).await;
    assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_error_shape(&response.json(), "VALIDATION_ERROR");
}

async fn recommend_with(app: &axum::Router, ids: &[&str]) -> common::Reply {
    post_json(
        app,
        RECOMMEND,
        json!({"budget_cents": 300_000, "must_use_existing": ids}),
    )
    .await
}

#[tokio::test]
async fn recommend_with_all_parts_pinned_returns_that_build() {
    let ids = ["cpu1", "mb1", "ram1", "st1", "cooler1", "case1", "psu1"];
    let response = recommend_with(&client(), &ids).await;
    assert_eq!(response.status, StatusCode::OK);
    let body = response.json();
    assert_eq!(body["generated_total"], 1);
    assert_eq!(body["configs"][0]["cpu"]["id"], "cpu1");
    assert_eq!(body["configs"][0]["total_price_cents"], 280_000);
}

#[tokio::test]
async fn recommend_with_incompatible_pinned_part_is_no_match() {
    let app = build_app(
        Standard {
            extra_components: vec![common::with_socket(
                "mb-am4",
                montador_backend::domain::enums::ComponentType::Motherboard,
                "AM4",
                &[("ram_type", "DDR5"), ("form_factor", "ATX")],
            )],
            ..Standard::default()
        }
        .build(),
    );
    let response = recommend_with(&app, &["cpu1", "mb-am4"]).await;
    assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
    let body = response.json();
    assert_error_shape(&body, "NO_CONFIG_MATCH");
    assert!(
        body["message"]
            .as_str()
            .unwrap()
            .contains("peças escolhidas")
    );
    assert!(body["details"].as_str().unwrap().contains("incompatible"));
}

#[tokio::test]
async fn recommend_with_unpriced_pinned_part_is_review_without_total() {
    let app = build_app(
        Standard {
            extra_components: vec![common::with_specs(
                "st-sem-preco",
                montador_backend::domain::enums::ComponentType::Storage,
                &[("power_draw_watts", "10")],
            )],
            ..Standard::default()
        }
        .build(),
    );
    let body = recommend_with(&app, &["st-sem-preco"]).await.json();
    assert_eq!(body["configs"], json!([]));
    let config = &body["review_candidates"][0];
    assert_eq!(config["storage"][0]["id"], "st-sem-preco");
    assert_eq!(config["total_price_cents"], Value::Null);
}

#[tokio::test]
async fn recommend_with_invalid_pins_is_a_validation_error_at_the_item() {
    for (ids, index, text) in [
        (vec!["cpu1", "nao-existe"], 1, "não encontrada"),
        (vec!["cpu1", "cpu1"], 1, "repetida"),
    ] {
        let response = recommend_with(&client(), &ids).await;
        assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
        let body = response.json();
        assert_error_shape(&body, "VALIDATION_ERROR");
        let details: Value = serde_json::from_str(body["details"].as_str().unwrap()).unwrap();
        assert_eq!(
            details[0]["loc"],
            json!(["body", "must_use_existing", index])
        );
        assert!(details[0]["msg"].as_str().unwrap().contains(text));
    }
}

#[tokio::test]
async fn recommend_empty_must_use_existing_list_is_accepted() {
    let response = post_json(
        &client(),
        RECOMMEND,
        json!({"budget_cents": 300_000, "must_use_existing": []}),
    )
    .await;
    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.json()["configs"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn compare_remains_not_implemented() {
    let response = post_json(
        &client(),
        "/api/v1/mount/compare",
        json!({"config_ids": ["a", "b"]}),
    )
    .await;
    assert_eq!(response.status, StatusCode::NOT_IMPLEMENTED);
    let body = response.json();
    assert_error_shape(&body, "NOT_IMPLEMENTED");
    assert!(body["details"].as_str().unwrap().contains("persistência"));
}

#[tokio::test]
async fn compare_is_also_not_implemented_without_body() {
    let response = post_raw(&client(), "/api/v1/mount/compare", Vec::new()).await;
    assert_eq!(response.status, StatusCode::NOT_IMPLEMENTED);
    assert_eq!(response.json()["error_code"], "NOT_IMPLEMENTED");
}

#[tokio::test]
async fn unknown_route_returns_contract_error() {
    let response = get(&default_client(), "/naoexiste").await;
    assert_eq!(response.status, StatusCode::NOT_FOUND);
    let body = response.json();
    assert_error_shape(&body, "NOT_FOUND");
    assert!(body["details"].is_null());
}

async fn with_method(app: &Router, method: Method, path: &str) -> Reply {
    send(
        app,
        Request::builder()
            .method(method)
            .uri(path)
            .body(Body::empty())
            .unwrap(),
    )
    .await
}

#[tokio::test]
async fn method_not_allowed_returns_contract_error_and_allow_header() {
    let response = with_method(&default_client(), Method::DELETE, "/health").await;
    assert_eq!(response.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_error_shape(&response.json(), "METHOD_NOT_ALLOWED");
    assert_eq!(response.headers[header::ALLOW], "GET");
}

#[tokio::test]
async fn catalog_rejects_wrong_method() {
    let response = post_raw(&default_client(), "/api/v1/catalog/components", Vec::new()).await;
    assert_eq!(response.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_error_shape(&response.json(), "METHOD_NOT_ALLOWED");
}

#[tokio::test]
async fn openapi_and_interactive_docs_are_available() {
    let app = default_client();
    let openapi = get(&app, "/openapi.json").await;
    assert_eq!(openapi.status, StatusCode::OK);
    let paths = &openapi.json()["paths"];
    for path in [
        "/health",
        "/api/v1/catalog/components",
        "/api/v1/mount/recommend",
        "/api/v1/mount/compare",
        "/r/{price_id}",
    ] {
        assert!(paths.get(path).is_some(), "{path}");
    }
    for path in ["/docs", "/redoc", "/docs/oauth2-redirect"] {
        let page = get(&app, path).await;
        assert_eq!(page.status, StatusCode::OK);
        assert!(
            page.headers[header::CONTENT_TYPE]
                .to_str()
                .unwrap()
                .contains("text/html")
        );
    }
}

#[tokio::test]
async fn openapi_matches_the_routes_actually_served() {
    let app = default_client();
    let spec = get(&app, "/openapi.json").await.json();
    let paths = spec["paths"].as_object().unwrap();
    let mut documented: Vec<(String, String)> = paths
        .iter()
        .flat_map(|(path, item)| {
            item.as_object()
                .unwrap()
                .keys()
                .map(move |method| (method.to_uppercase(), path.clone()))
        })
        .collect();
    documented.sort();
    assert_eq!(
        documented,
        [
            ("GET", "/api/v1/catalog/components"),
            ("GET", "/health"),
            ("GET", "/r/{price_id}"),
            ("POST", "/api/v1/mount/compare"),
            ("POST", "/api/v1/mount/recommend"),
        ]
        .map(|(method, path)| (method.to_owned(), path.to_owned()))
    );
    // O catálogo padrão é vazio; a rota de saída precisa de um preço com link para responder.
    let mut price = common::make_price("cpu1", 100_000);
    price.url = Some("https://www.loja.test/cpu1".to_owned());
    let priced = build_app(common::make_catalog(
        vec![common::make_component("cpu1", ComponentType::Cpu)],
        vec![price],
    ));
    for (method, path) in &documented {
        let method = Method::from_bytes(method.as_bytes()).unwrap();
        let path = path.replace("{price_id}", "cpu1-loja-teste");
        let target = if path.starts_with("/r/") {
            &priced
        } else {
            &app
        };
        let reply = with_method(target, method, &path).await;
        assert_ne!(reply.status, StatusCode::NOT_FOUND, "{path}");
        assert_ne!(reply.status, StatusCode::METHOD_NOT_ALLOWED, "{path}");
    }
    let parameters: Vec<&str> = paths["/api/v1/mount/recommend"]["post"]["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|parameter| parameter["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        parameters,
        [
            "config_page",
            "config_page_size",
            "review_page",
            "review_page_size"
        ]
    );
    let schema = &spec["components"]["schemas"]["MountRecommendRequest"];
    assert_eq!(schema["additionalProperties"], false);
    let mut fields: Vec<&str> = schema["properties"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    fields.sort_unstable();
    assert_eq!(
        fields,
        [
            "budget_cents",
            "currency",
            "must_use_existing",
            "prefer_lower_price"
        ]
    );
}

#[tokio::test]
async fn catalog_with_foreign_currency_price_still_returns_components() {
    let app = build_app(
        Standard {
            extra_prices: vec![make_price_in("psu1", 1, Currency::Usd)],
            ..Standard::default()
        }
        .build(),
    );
    let body = get(&app, "/api/v1/catalog/components").await.json();
    let ids: Vec<&str> = body["components"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        ["cpu1", "mb1", "ram1", "st1", "psu1", "cooler1", "case1"]
    );
}

#[tokio::test]
async fn recommend_stale_prices_are_review_candidates_not_recommendations() {
    let (components, prices) = Standard::default().parts();
    let app = build_app(
        Catalog::new(CatalogParts {
            components,
            prices,
            updated_at: Some("2024-03-01T00:00:00Z".to_owned()),
            max_price_age_days: 30,
            ..CatalogParts::default()
        })
        .unwrap(),
    );
    let body = recommend(&app, 300_000).await.json();
    assert_eq!(body["configs"], json!([]));
    let candidate = &body["review_candidates"][0];
    assert_eq!(candidate["financial_status"], "within_budget");
    assert_eq!(candidate["compatibility"], "confirmed");
    assert_eq!(
        str_set(&candidate["stale_price_component_ids"]),
        ALL_IDS_SORTED
    );
    assert_eq!(candidate["review_reasons"][0]["code"], "stale_price");
    assert!(
        body["explanation"]
            .as_str()
            .unwrap()
            .contains("stale_price=1")
    );
}

#[tokio::test]
async fn recommend_out_of_stock_price_is_a_review_candidate_not_a_recommendation() {
    let (components, mut prices) = Standard::default().parts();
    for price in &mut prices {
        if price.component_id == "ram1" {
            price.in_stock = Some(false);
        }
    }
    let app = build_app(common::make_catalog(components, prices));
    let body = recommend(&app, 300_000).await.json();
    assert_eq!(body["configs"], json!([]));
    assert_eq!(body["generated_total"], 1);
    let candidate = &body["review_candidates"][0];
    assert_eq!(candidate["financial_status"], "within_budget");
    assert_eq!(candidate["out_of_stock_component_ids"], json!(["ram1"]));
    assert_eq!(candidate["review_reasons"][0]["code"], "out_of_stock");
    assert_eq!(
        candidate["review_reasons"][0]["component_ids"],
        json!(["ram1"])
    );
    assert!(
        body["explanation"]
            .as_str()
            .unwrap()
            .contains("out_of_stock=1")
    );
}

#[tokio::test]
async fn recommend_spec_conflict_is_review_candidate_not_recommendation() {
    let (mut components, prices) = Standard::default().parts();
    components[1].spec_conflicts = vec!["Especificações divergem entre as fontes.".to_owned()];
    let app = build_app(make_catalog(components, prices));
    let body = recommend(&app, 300_000).await.json();
    assert_eq!(body["configs"], json!([]));
    let candidate = &body["review_candidates"][0];
    assert_eq!(candidate["compatibility"], "confirmed");
    assert_eq!(candidate["psu_adequacy"], "adequate_by_model");
    assert_eq!(candidate["financial_status"], "within_budget");
    assert_eq!(candidate["spec_conflict_component_ids"], json!(["mb1"]));
    assert_eq!(candidate["review_reasons"].as_array().unwrap().len(), 1);
    assert_eq!(candidate["review_reasons"][0]["code"], "spec_conflict");
    assert_eq!(
        candidate["review_reasons"][0]["component_ids"],
        json!(["mb1"])
    );
    assert!(
        body["explanation"]
            .as_str()
            .unwrap()
            .contains("spec_conflict=1")
    );
}

#[tokio::test]
async fn recommend_foreign_currency_price_is_incomparable_not_converted() {
    let (components, prices) = Standard::default().parts();
    let mut prices: Vec<_> = prices
        .into_iter()
        .filter(|p| p.component_id != "psu1")
        .collect();
    prices.push(make_price_in("psu1", 10_000, Currency::Usd));
    let app = build_app(make_catalog(components, prices));
    let body = recommend(&app, 300_000).await.json();
    assert_eq!(body["configs"], json!([]));
    let candidate = &body["review_candidates"][0];
    assert_eq!(candidate["compatibility"], "confirmed");
    assert_eq!(candidate["financial_status"], "indeterminate");
    assert!(candidate["total_price_cents"].is_null());
    assert_eq!(candidate["missing_price_component_ids"], json!(["psu1"]));
    assert_eq!(
        candidate["incomparable_price_component_ids"],
        json!(["psu1"])
    );
    let reasons = candidate["review_reasons"].as_array().unwrap();
    assert_eq!(reasons[0]["code"], "cost_indeterminate");
    assert_eq!(reasons[1]["code"], "incomparable_price");
    assert_eq!(reasons[1]["component_ids"], json!(["psu1"]));
    assert!(
        reasons[1]["message"]
            .as_str()
            .unwrap()
            .contains("nenhuma conversão foi feita")
    );
    let explanation = body["explanation"].as_str().unwrap();
    assert!(explanation.contains("cost_indeterminate=1"));
    assert!(explanation.contains("incomparable_price=1"));
}

#[tokio::test]
async fn recommend_non_brl_money_format() {
    let app = build_app(
        Standard {
            price_currency: Currency::Usd,
            ..Standard::default()
        }
        .build(),
    );
    let body = post_json(
        &app,
        RECOMMEND,
        json!({"budget_cents": 1, "currency": "USD"}),
    )
    .await
    .json();
    assert_eq!(
        body["review_candidates"][0]["review_reasons"][0]["message"],
        "O total USD 2800.00 excede o orçamento; subtotal conhecido: USD 2800.00."
    );
}

#[tokio::test]
async fn recommend_missing_power_data_names_the_components() {
    let app = build_app(
        Standard {
            cpu_specs: Some(vec![("integrated_graphics", "yes")]),
            mb_specs: Some(vec![("ram_type", "DDR5"), ("ram_slots", "4")]),
            ram_specs: Some(vec![("ram_type", "DDR5")]),
            storage_specs: Some(vec![]),
            psu_specs: Some(vec![("wattage", "650")]),
            ..Standard::default()
        }
        .build(),
    );
    let body = recommend(&app, 300_000).await.json();
    assert_eq!(body["configs"], json!([]));
    let candidate = &body["review_candidates"][0];
    assert_eq!(candidate["compatibility"], "confirmed");
    assert_eq!(candidate["psu_adequacy"], "unknown");
    assert_eq!(candidate["power_missing_component_ids"], json!(["cpu1"]));
    let reason = candidate["review_reasons"]
        .as_array()
        .unwrap()
        .iter()
        .find(|reason| reason["code"] == "psu_unknown")
        .unwrap();
    assert_eq!(reason["component_ids"], json!(["cpu1"]));
    assert!(
        reason["message"]
            .as_str()
            .unwrap()
            .contains("Dados publicados de consumo ausentes")
    );
}

#[tokio::test]
async fn recommend_unusable_psu_wattage_names_the_psu() {
    let app = build_app(
        Standard {
            psu_specs: Some(vec![("wattage", "muito")]),
            ..Standard::default()
        }
        .build(),
    );
    let body = recommend(&app, 300_000).await.json();
    let reason = &body["review_candidates"][0]["review_reasons"][0];
    assert_eq!(reason["code"], "psu_unknown");
    assert_eq!(reason["rule"], "psu");
    assert_eq!(reason["component_ids"], json!(["psu1"]));
}

#[tokio::test]
async fn recommend_empty_catalog_returns_422_with_catalog_explanation() {
    let response = recommend(&default_client(), 300_000).await;
    assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
    let body = response.json();
    assert_error_shape(&body, "NO_CONFIG_MATCH");
    let details = body["details"].as_str().unwrap();
    assert!(details.contains("catálogo=empty"));
    assert!(details.contains("Nenhum componente foi carregado"));
    for state in [
        "fonte adequada pelo modelo=0",
        "fonte confirmada=0",
        "fonte desconhecida=0",
        "fonte insuficiente=0",
    ] {
        assert!(details.contains(state), "{state}");
    }
}

#[tokio::test]
async fn catalog_endpoint_reports_unavailable_state_without_crashing() {
    let app = build_app(Catalog::unavailable(
        "Arquivo de catálogo ausente para o teste.",
    ));
    let body = get(&app, "/api/v1/catalog/components").await.json();
    assert_eq!(body["components"], json!([]));
    assert_eq!(body["catalog"]["state"], "unavailable");
    assert_eq!(body["catalog"]["component_count"], 0);
    assert_eq!(
        body["explanation"],
        "Arquivo de catálogo ausente para o teste."
    );
}

#[tokio::test]
async fn recommend_without_required_component_returns_422() {
    let (components, prices) = Standard::default().parts();
    let components: Vec<_> = components
        .into_iter()
        .filter(|c| c.component_type != ComponentType::Psu)
        .collect();
    let prices = prices
        .into_iter()
        .filter(|p| p.component_id != "psu1")
        .collect();
    let response = recommend(&build_app(make_catalog(components, prices)), 300_000).await;
    assert_eq!(response.status, StatusCode::UNPROCESSABLE_ENTITY);
    let body = response.json();
    assert_error_shape(&body, "NO_CONFIG_MATCH");
    assert!(
        body["details"]
            .as_str()
            .unwrap()
            .contains("rejeições: missing_required:psu=1")
    );
}

// ---- comportamentos de transporte

#[tokio::test]
async fn pagination_is_independent_and_echoes_huge_pages() {
    let app = client();
    let body = post_json(
        &app,
        &format!(
            "{RECOMMEND}?config_page=99999999999999999999999&review_page=2&review_page_size=5"
        ),
        json!({"budget_cents": 300_000}),
    )
    .await;
    let text = String::from_utf8(body.body.clone()).unwrap();
    assert!(text.contains(r#""configs":[],"configs_pagination":{"page":99999999999999999999999,"page_size":20,"total":1,"total_pages":1,"has_next":false,"next_page":null}"#));
    assert_eq!(body.json()["review_candidates_pagination"]["page_size"], 5);
}

#[tokio::test]
async fn trailing_slash_redirects_with_query_and_absolute_location() {
    let response = send(
        &client(),
        Request::get("/health/?a=1")
            .header(header::HOST, "x:1")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(response.status, StatusCode::TEMPORARY_REDIRECT);
    assert_eq!(response.headers[header::LOCATION], "http://x:1/health?a=1");
    assert!(response.body.is_empty());
}

#[tokio::test]
async fn path_is_percent_decoded_before_routing() {
    assert_eq!(get(&client(), "/he%61lth").await.status, StatusCode::OK);
}

#[tokio::test]
async fn head_is_only_allowed_on_documentation_routes() {
    let app = client();
    let health = with_method(&app, Method::HEAD, "/health").await;
    assert_eq!(health.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(
        with_method(&app, Method::HEAD, "/docs").await.status,
        StatusCode::OK
    );
}

#[tokio::test]
async fn cors_mirrors_allowed_origins_only() {
    let app = client();
    let allowed = send(
        &app,
        Request::get("/health")
            .header(header::ORIGIN, "http://localhost:5173")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(
        allowed.headers[header::ACCESS_CONTROL_ALLOW_ORIGIN],
        "http://localhost:5173"
    );
    assert_eq!(
        allowed.headers[header::ACCESS_CONTROL_ALLOW_CREDENTIALS],
        "true"
    );
    assert_eq!(allowed.headers[header::VARY], "Origin");

    let denied = send(
        &app,
        Request::get("/health")
            .header(header::ORIGIN, "http://evil.test")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert!(
        !denied
            .headers
            .contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN)
    );

    let without_origin = get(&app, "/health").await;
    assert!(
        !without_origin
            .headers
            .contains_key(header::ACCESS_CONTROL_ALLOW_CREDENTIALS)
    );
    assert_eq!(without_origin.headers[header::VARY], "Origin");
}

fn preflight(origin: &str, method: &str) -> Request<Body> {
    Request::builder()
        .method(Method::OPTIONS)
        .uri(RECOMMEND)
        .header(header::ORIGIN, origin)
        .header(header::ACCESS_CONTROL_REQUEST_METHOD, method)
        .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "content-type")
        .body(Body::empty())
        .unwrap()
}

#[tokio::test]
async fn cors_preflight_accepts_and_refuses() {
    let app = client();
    let accepted = send(&app, preflight("http://127.0.0.1:5173", "POST")).await;
    assert_eq!(accepted.status, StatusCode::OK);
    assert_eq!(accepted.body, b"OK");
    assert_eq!(
        accepted.headers[header::ACCESS_CONTROL_ALLOW_ORIGIN],
        "http://127.0.0.1:5173"
    );
    assert_eq!(
        accepted.headers[header::ACCESS_CONTROL_ALLOW_HEADERS],
        "content-type"
    );
    assert_eq!(accepted.headers[header::ACCESS_CONTROL_MAX_AGE], "600");

    let refused = send(&app, preflight("http://evil.test", "TRACE")).await;
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
    assert_eq!(refused.body, b"Disallowed CORS origin, method");
    assert!(
        !refused
            .headers
            .contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN)
    );
}

#[tokio::test]
async fn cors_accepts_configured_origins_and_keeps_local_ones() {
    let origins = AllowedOrigins::parse("https://frontend.test").unwrap();
    let app = build_app_with_origins(standard(), origins);

    let accepted = send(&app, preflight("https://frontend.test", "POST")).await;
    assert_eq!(accepted.status, StatusCode::OK);
    assert_eq!(
        accepted.headers[header::ACCESS_CONTROL_ALLOW_ORIGIN],
        "https://frontend.test"
    );

    let simple = send(
        &app,
        Request::get("/health")
            .header(header::ORIGIN, "https://frontend.test")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(
        simple.headers[header::ACCESS_CONTROL_ALLOW_ORIGIN],
        "https://frontend.test"
    );

    let local = send(&app, preflight("http://localhost:5173", "POST")).await;
    assert_eq!(local.status, StatusCode::OK);

    let other = send(&app, preflight("https://outro.test", "POST")).await;
    assert_eq!(other.status, StatusCode::BAD_REQUEST);
    assert!(
        !other
            .headers
            .contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN)
    );
}

#[tokio::test]
async fn oversized_body_is_refused_with_contract_error() {
    let response = post_raw(&client(), RECOMMEND, vec![b' '; MAX_BODY_BYTES + 1]).await;
    assert_eq!(response.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_error_shape(&response.json(), "PAYLOAD_TOO_LARGE");
}

/// Corpo que nunca termina de chegar.
struct StalledBody;

impl HttpBody for StalledBody {
    type Data = Bytes;
    type Error = std::convert::Infallible;

    fn poll_frame(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<http_body::Frame<Bytes>, Self::Error>>> {
        Poll::Pending
    }
}

#[tokio::test(start_paused = true)]
async fn stalled_body_times_out_with_contract_error() {
    let request = Request::post(RECOMMEND)
        .header("content-type", "application/json")
        .body(Body::new(StalledBody))
        .unwrap();
    let response = send(&client(), request).await;
    assert_eq!(response.status, StatusCode::REQUEST_TIMEOUT);
    assert_error_shape(&response.json(), "HTTP_408");
}

#[tokio::test]
async fn panic_becomes_plain_500_without_cors_and_server_keeps_serving() {
    async fn boom() -> &'static str {
        panic!("falha proposital do teste")
    }
    let app = apply_layers(
        Router::new()
            .route("/boom", get_route(boom))
            .route("/ok", get_route(|| async { "ok" })),
    );
    let response = send(
        &app,
        Request::get("/boom")
            .header(header::ORIGIN, "http://localhost:5173")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(response.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(response.body, b"Internal Server Error");
    assert!(!response.body.windows(5).any(|w| w == b"falha"));
    assert!(
        !response
            .headers
            .contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN)
    );
    assert_eq!(get(&app, "/ok").await.status, StatusCode::OK);
}

#[tokio::test]
async fn deep_json_does_not_overflow_the_stack() {
    let app = client();
    for depth in [999, 1_000, 1_001, 200_000] {
        let body = format!(
            r#"{{"budget_cents":1,"x":{}{}}}"#,
            "[".repeat(depth),
            "]".repeat(depth)
        );
        let response = post_raw(&app, RECOMMEND, body.into_bytes()).await;
        assert!(
            matches!(
                response.status,
                StatusCode::UNPROCESSABLE_ENTITY | StatusCode::BAD_REQUEST
            ),
            "{depth}"
        );
    }
}

#[tokio::test]
async fn concurrent_requests_get_consistent_answers() {
    let app = client();
    let tasks: Vec<_> = (0..32)
        .map(|index| {
            let app = app.clone();
            tokio::spawn(async move {
                let budget = if index % 2 == 0 { 300_000 } else { 1 };
                (index, recommend(&app, budget).await.json())
            })
        })
        .collect();
    for task in tasks {
        let (index, body) = task.await.unwrap();
        let expected = usize::from(index % 2 == 0);
        assert_eq!(body["configs"].as_array().unwrap().len(), expected);
    }
}
