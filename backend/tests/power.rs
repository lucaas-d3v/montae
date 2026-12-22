//! Porte de `test_power.py`, do antigo backend Python.

mod common;

use std::collections::BTreeMap;

use common::{make_component, with_specs};
use montador_backend::compatibility::power::{
    evaluate_psu_adequacy, evaluate_psu_adequacy_with_margin,
};
use montador_backend::domain::enums::{ComponentType, PowerValueBasis, PsuAdequacy};

use ComponentType::{Cpu, Gpu, Motherboard, Psu, Ram, Storage};

#[test]
fn published_cpu_and_gpu_plus_allowances_are_adequate_by_model() {
    let psu = with_specs("psu1", Psu, &[("wattage", "500")]);
    let parts = [
        with_specs("cpu1", Cpu, &[("tdp_watts", "105")]),
        make_component("mb1", Motherboard),
        make_component("ram1", Ram),
        make_component("st1", Storage),
        with_specs("gpu1", Gpu, &[("power_draw_watts", "150")]),
    ];
    let refs: Vec<_> = parts.iter().collect();

    let assessment = evaluate_psu_adequacy(Some(&psu), &refs);

    assert_eq!(assessment.adequacy, PsuAdequacy::AdequateByModel);
    assert_eq!(assessment.code, "psu_wattage_sufficient");
    assert_eq!(assessment.published_watts, 255);
    assert_eq!(assessment.allowance_watts, 40);
    assert_eq!(assessment.subtotal_watts, 295);
    assert_eq!(assessment.safety_margin_watts, 89);
    assert_eq!(assessment.required_watts, 384);
    assert!(assessment.power_data_complete);
    assert!(assessment.missing_component_ids.is_empty());
    let allowances: BTreeMap<&str, u64> = assessment
        .estimates
        .iter()
        .filter(|e| e.basis == PowerValueBasis::ModelEstimate)
        .map(|e| (e.component_id, e.watts))
        .collect();
    assert_eq!(
        allowances,
        BTreeMap::from([("mb1", 30), ("ram1", 5), ("st1", 5)])
    );
    assert!(
        assessment
            .estimates
            .iter()
            .any(|e| e.basis == PowerValueBasis::Published)
    );
}

#[test]
fn missing_cpu_power_keeps_psu_unknown_even_with_a_large_psu() {
    let psu = with_specs("psu1", Psu, &[("wattage", "650")]);
    let parts = [
        make_component("cpu1", Cpu),
        make_component("mb1", Motherboard),
        make_component("ram1", Ram),
        make_component("st1", Storage),
    ];
    let refs: Vec<_> = parts.iter().collect();

    let assessment = evaluate_psu_adequacy(Some(&psu), &refs);

    assert_eq!(assessment.adequacy, PsuAdequacy::Unknown);
    assert_eq!(assessment.code, "missing_power_data");
    assert!(!assessment.power_data_complete);
    assert_eq!(assessment.missing_component_ids, ["cpu1"]);
    assert!(assessment.reason.contains("cpu1"));
}

#[test]
fn known_lower_bound_can_reject_an_incomplete_assessment() {
    let psu = with_specs("psu1", Psu, &[("wattage", "40")]);
    let parts = [
        make_component("cpu1", Cpu),
        make_component("mb1", Motherboard),
        make_component("ram1", Ram),
        make_component("st1", Storage),
        make_component("gpu1", Gpu),
    ];
    let refs: Vec<_> = parts.iter().collect();

    let assessment = evaluate_psu_adequacy(Some(&psu), &refs);

    assert_eq!(assessment.adequacy, PsuAdequacy::Insufficient);
    assert_eq!(assessment.code, "psu_wattage_insufficient");
    assert_eq!(assessment.missing_component_ids, ["cpu1", "gpu1"]);
    assert!(assessment.reason.contains("lower-bound"));
}

#[test]
fn missing_motherboard_ram_and_storage_power_uses_documented_allowances() {
    let psu = with_specs("psu1", Psu, &[("wattage", "500")]);
    let parts = [
        with_specs("cpu1", Cpu, &[("tdp_watts", "85")]),
        make_component("mb1", Motherboard),
        make_component("ram1", Ram),
        make_component("st1", Storage),
    ];
    let refs: Vec<_> = parts.iter().collect();

    let assessment = evaluate_psu_adequacy(Some(&psu), &refs);

    assert_eq!(assessment.adequacy, PsuAdequacy::AdequateByModel);
    assert!(assessment.power_data_complete);
    assert_eq!(assessment.subtotal_watts, 125);
    assert_eq!(assessment.safety_margin_percent, 30);
    assert_eq!(assessment.required_watts, 163);
}

#[test]
fn explicit_component_power_overrides_the_category_allowance() {
    let psu = with_specs("psu1", Psu, &[("wattage", "500")]);
    let parts = [
        with_specs("cpu1", Cpu, &[("tdp_watts", "100")]),
        with_specs("mb1", Motherboard, &[("power_draw_watts", "12")]),
        with_specs("ram1", Ram, &[("consumption_watts", "3")]),
        with_specs("st1", Storage, &[("power_draw_watts", "4")]),
    ];
    let refs: Vec<_> = parts.iter().collect();

    let assessment = evaluate_psu_adequacy(Some(&psu), &refs);

    assert_eq!(assessment.published_watts, 119);
    assert_eq!(assessment.allowance_watts, 0);
    assert_eq!(assessment.subtotal_watts, 119);
    assert!(
        assessment
            .estimates
            .iter()
            .all(|e| e.basis == PowerValueBasis::Published)
    );
    assert_eq!(assessment.adequacy, PsuAdequacy::AdequateByModel);
}

fn zero_rest(cpu_tdp: &str) -> Vec<montador_backend::domain::component::Component> {
    vec![
        with_specs("cpu1", Cpu, &[("tdp_watts", cpu_tdp)]),
        with_specs("mb1", Motherboard, &[("power_draw_watts", "0")]),
        with_specs("ram1", Ram, &[("power_draw_watts", "0")]),
        with_specs("st1", Storage, &[("power_draw_watts", "0")]),
    ]
}

#[test]
fn published_values_without_allowances_are_not_confirmed() {
    let psu = with_specs("psu1", Psu, &[("wattage", "500")]);
    let parts = zero_rest("100");
    let refs: Vec<_> = parts.iter().collect();

    let assessment = evaluate_psu_adequacy(Some(&psu), &refs);

    assert_eq!(assessment.allowance_watts, 0);
    assert!(assessment.power_data_complete);
    assert_eq!(assessment.adequacy, PsuAdequacy::AdequateByModel);
}

#[test]
fn safety_margin_boundary_is_exact() {
    for (watts, expected) in [
        ("130", PsuAdequacy::AdequateByModel),
        ("129", PsuAdequacy::Insufficient),
    ] {
        let psu = with_specs("psu1", Psu, &[("wattage", watts)]);
        let parts = zero_rest("100");
        let refs: Vec<_> = parts.iter().collect();
        let assessment = evaluate_psu_adequacy(Some(&psu), &refs);
        assert_eq!(assessment.subtotal_watts, 100);
        assert_eq!(assessment.required_watts, 130);
        assert_eq!(assessment.adequacy, expected);
    }
}

#[test]
fn missing_psu_wattage_is_unknown() {
    let psu = make_component("psu1", Psu);
    let cpu = with_specs("cpu1", Cpu, &[("tdp_watts", "85")]);
    let assessment = evaluate_psu_adequacy(Some(&psu), &[&cpu]);
    assert_eq!(assessment.adequacy, PsuAdequacy::Unknown);
    assert_eq!(assessment.code, "missing_psu_wattage");
    assert_eq!(assessment.psu_watts, None);
}

#[test]
fn invalid_psu_wattage_is_unknown() {
    let psu = with_specs("psu1", Psu, &[("wattage", "lots")]);
    let cpu = with_specs("cpu1", Cpu, &[("tdp_watts", "85")]);
    let assessment = evaluate_psu_adequacy(Some(&psu), &[&cpu]);
    assert_eq!(assessment.adequacy, PsuAdequacy::Unknown);
    assert_eq!(assessment.code, "invalid_psu_wattage");
}

#[test]
fn missing_or_wrong_psu_type_is_unknown() {
    let cpu = with_specs("cpu1", Cpu, &[("tdp_watts", "85")]);
    let not_a_psu = with_specs("cpu2", Cpu, &[("wattage", "500")]);
    assert_eq!(evaluate_psu_adequacy(None, &[&cpu]).code, "missing_psu");
    assert_eq!(
        evaluate_psu_adequacy(Some(&not_a_psu), &[&cpu]).code,
        "unexpected_component_type"
    );
}

#[test]
fn invalid_safety_margin_is_rejected() {
    let psu = with_specs("psu1", Psu, &[("wattage", "500")]);
    assert!(evaluate_psu_adequacy_with_margin(Some(&psu), &[], 1001).is_err());
    assert!(evaluate_psu_adequacy_with_margin(Some(&psu), &[], 1000).is_ok());
}

#[test]
fn sufficient_estimate_results_in_adequate_by_model() {
    let psu = with_specs("psu1", Psu, &[("wattage", "600")]);
    let parts = [
        with_specs("cpu1", Cpu, &[("tdp_watts", "95")]),
        make_component("mb1", Motherboard),
        make_component("ram1", Ram),
        make_component("st1", Storage),
    ];
    let refs: Vec<_> = parts.iter().collect();
    let assessment = evaluate_psu_adequacy(Some(&psu), &refs);
    assert_eq!(assessment.adequacy, PsuAdequacy::AdequateByModel);
    assert!(assessment.power_data_complete);
}

#[test]
fn missing_essential_data_remains_unknown() {
    let psu = with_specs("psu1", Psu, &[("wattage", "650")]);
    let parts = [
        make_component("cpu1", Cpu),
        make_component("mb1", Motherboard),
    ];
    let refs: Vec<_> = parts.iter().collect();
    let assessment = evaluate_psu_adequacy(Some(&psu), &refs);
    assert_eq!(assessment.adequacy, PsuAdequacy::Unknown);
    assert!(!assessment.power_data_complete);
}

#[test]
fn insufficient_psu_does_not_allow_recommendation_path() {
    let psu = with_specs("psu1", Psu, &[("wattage", "40")]);
    let cpu = with_specs("cpu1", Cpu, &[("tdp_watts", "200")]);
    assert_eq!(
        evaluate_psu_adequacy(Some(&psu), &[&cpu]).adequacy,
        PsuAdequacy::Insufficient
    );
}

#[test]
fn huge_published_values_do_not_overflow() {
    let psu = with_specs("psu1", Psu, &[("wattage", "18446744073709551615")]);
    let parts = [
        with_specs("cpu1", Cpu, &[("tdp_watts", "18446744073709551615")]),
        with_specs("gpu1", Gpu, &[("tdp_watts", "18446744073709551615")]),
    ];
    let refs: Vec<_> = parts.iter().collect();
    assert_eq!(
        evaluate_psu_adequacy(Some(&psu), &refs).adequacy,
        PsuAdequacy::Insufficient
    );
}

#[test]
fn the_graphics_card_maker_recommendation_is_a_floor() {
    let parts = [
        with_specs("cpu1", Cpu, &[("tdp_watts", "65")]),
        make_component("mb1", Motherboard),
        with_specs(
            "gpu1",
            Gpu,
            &[
                ("power_draw_watts", "115"),
                ("recommended_psu_watts", "550"),
            ],
        ),
    ];
    let refs: Vec<_> = parts.iter().collect();
    let assess = |watts: &str| {
        let psu = with_specs("psu1", Psu, &[("wattage", watts)]);
        let result = evaluate_psu_adequacy(Some(&psu), &refs);
        assert_eq!(result.required_watts, 273);
        assert_eq!(result.gpu_recommended_psu_watts, Some(550));
        (result.adequacy, result.code)
    };
    // A soma do consumo caberia em 400 W, mas a NVIDIA pede 550 W.
    assert_eq!(
        assess("400"),
        (PsuAdequacy::Insufficient, "psu_below_gpu_recommendation")
    );
    assert_eq!(
        assess("550"),
        (PsuAdequacy::AdequateByModel, "psu_wattage_sufficient")
    );
    // Abaixo da própria estimativa, é ela que explica.
    assert_eq!(
        assess("200"),
        (PsuAdequacy::Insufficient, "psu_wattage_insufficient")
    );
}
