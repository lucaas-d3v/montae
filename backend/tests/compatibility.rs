//! Porte de `test_compatibility.py`, do antigo backend Python.

mod common;

use common::{make_component, support, with_socket, with_specs};
use montador_backend::compatibility::rules::{
    GpuCaseFit, check_case, check_cooler, check_cooler_case, check_cpu_motherboard, check_gpu,
    check_ram, cpu_has_integrated_graphics, gpu_case_fit, parse_non_negative_int,
};
use montador_backend::domain::component::Component;
use montador_backend::domain::enums::{CompatStatus, ComponentType, CpuSupportStatus, Platform};

use ComponentType::{Case, Cooler, Cpu, Gpu, Motherboard, Ram, Storage};

fn on_platform(
    id: &str,
    component_type: ComponentType,
    socket: &str,
    platform: Platform,
) -> Component {
    Component {
        platform,
        ..with_socket(id, component_type, socket, &[])
    }
}

fn platform_only(id: &str, component_type: ComponentType, platform: Platform) -> Component {
    Component {
        platform,
        ..make_component(id, component_type)
    }
}

#[test]
fn cpu_motherboard_same_socket_without_support_data_is_unknown() {
    let cpu = on_platform("cpu1", Cpu, "AM5", Platform::AmdAm5);
    let board = on_platform("mb1", Motherboard, "AM5", Platform::AmdAm5);
    let result = check_cpu_motherboard(Some(&cpu), Some(&board));
    assert_eq!(result.status, CompatStatus::Unknown);
    assert_eq!(result.code, "missing_cpu_support_data");

    // Uma lista que só fala de outro processador também não confirma este.
    let other = Component {
        cpu_support: vec![support("cpu2", CpuSupportStatus::Supported, None)],
        ..board
    };
    let result = check_cpu_motherboard(Some(&cpu), Some(&other));
    assert_eq!(result.code, "missing_cpu_support_data");
}

/// A placa aceita o processador, mas ninguém publica a BIOS: confirma, com um código próprio para o aviso.
#[test]
fn a_supported_cpu_without_a_published_bios_has_its_own_code() {
    let cpu = on_platform("cpu1", Cpu, "AM4", Platform::AmdAm4);
    let mut board = on_platform("mb1", Motherboard, "AM4", Platform::AmdAm4);
    board.cpu_support = vec![support("cpu1", CpuSupportStatus::Supported, None)];
    board.cpu_support[0].bios_unlisted = true;
    let result = check_cpu_motherboard(Some(&cpu), Some(&board));
    assert_eq!(result.status, CompatStatus::Confirmed);
    assert_eq!(result.code, "cpu_supported_bios_unlisted");
}

#[test]
fn cpu_motherboard_follows_the_board_support_list() {
    let cpu = on_platform("cpu1", Cpu, "AM4", Platform::AmdAm4);
    for (status, min_bios, expected, code) in [
        (
            CpuSupportStatus::Supported,
            None,
            CompatStatus::Confirmed,
            "cpu_supported",
        ),
        (
            CpuSupportStatus::Supported,
            Some("F10"),
            CompatStatus::Confirmed,
            "cpu_supported_min_bios",
        ),
        (
            CpuSupportStatus::BetaBiosOnly,
            None,
            CompatStatus::Unknown,
            "cpu_beta_bios_only",
        ),
        (
            CpuSupportStatus::NotListed,
            None,
            CompatStatus::Incompatible,
            "cpu_not_listed",
        ),
    ] {
        let board = Component {
            cpu_support: vec![support("cpu1", status, min_bios)],
            ..on_platform("mb1", Motherboard, "AM4", Platform::AmdAm4)
        };
        let result = check_cpu_motherboard(Some(&cpu), Some(&board));
        assert_eq!((result.status, result.code), (expected, code));
    }
}

#[test]
fn a_support_entry_never_overrides_a_different_socket() {
    let cpu = on_platform("cpu1", Cpu, "AM4", Platform::AmdAm4);
    let board = Component {
        cpu_support: vec![support("cpu1", CpuSupportStatus::Supported, None)],
        ..on_platform("mb1", Motherboard, "AM5", Platform::AmdAm5)
    };
    assert_eq!(
        check_cpu_motherboard(Some(&cpu), Some(&board)).code,
        "socket_mismatch"
    );
}

#[test]
fn cooler_height_is_compared_with_the_case_limit() {
    let cooler = |height| with_specs("cooler1", Cooler, &[("height_mm", height)]);
    let case = with_specs("case1", Case, &[("max_cooler_height_mm", "140")]);
    let check = |cooler: &Component, case: &Component| {
        let result = check_cooler_case(Some(cooler), Some(case));
        (result.status, result.code)
    };
    let fits = (CompatStatus::Confirmed, "cooler_height_ok");
    assert_eq!(check(&cooler("45"), &case), fits);
    assert_eq!(check(&cooler("140"), &case), fits);
    assert_eq!(
        check(&cooler("141"), &case),
        (CompatStatus::Incompatible, "cooler_too_tall")
    );
    let missing = (CompatStatus::Unknown, "missing_cooler_height_data");
    assert_eq!(check(&make_component("cooler1", Cooler), &case), missing);
    assert_eq!(
        check(&cooler("45"), &make_component("case1", Case)),
        missing
    );
}

#[test]
fn cpu_motherboard_socket_mismatch_is_incompatible() {
    let cpu = on_platform("cpu1", Cpu, "AM4", Platform::AmdAm4);
    let board = on_platform("mb1", Motherboard, "AM5", Platform::AmdAm5);
    let result = check_cpu_motherboard(Some(&cpu), Some(&board));
    assert_eq!(result.status, CompatStatus::Incompatible);
    assert_eq!(result.reason, "socket mismatch");
}

#[test]
fn cpu_motherboard_socket_comparison_is_case_sensitive_like_legacy() {
    let cpu = with_socket("cpu1", Cpu, "am5", &[]);
    let board = with_socket("mb1", Motherboard, "AM5", &[]);
    assert_eq!(
        check_cpu_motherboard(Some(&cpu), Some(&board)).status,
        CompatStatus::Incompatible
    );
}

#[test]
fn cpu_motherboard_platform_fallback_match() {
    let cpu = platform_only("cpu1", Cpu, Platform::IntelLga1700);
    let board = Component {
        cpu_support: vec![support("cpu1", CpuSupportStatus::Supported, None)],
        ..platform_only("mb1", Motherboard, Platform::IntelLga1700)
    };
    let result = check_cpu_motherboard(Some(&cpu), Some(&board));
    assert_eq!(result.status, CompatStatus::Confirmed);
    assert_eq!(result.code, "cpu_supported");
}

#[test]
fn cpu_motherboard_platform_fallback_mismatch() {
    let cpu = platform_only("cpu1", Cpu, Platform::AmdAm4);
    let board = platform_only("mb1", Motherboard, Platform::AmdAm5);
    let result = check_cpu_motherboard(Some(&cpu), Some(&board));
    assert_eq!(result.status, CompatStatus::Incompatible);
    assert_eq!(result.reason, "platform mismatch");
}

#[test]
fn cpu_motherboard_without_socket_or_platform_is_unknown() {
    let cpu = make_component("cpu1", Cpu);
    let board = make_component("mb1", Motherboard);
    let result = check_cpu_motherboard(Some(&cpu), Some(&board));
    assert_eq!(result.status, CompatStatus::Unknown);
    assert_eq!(result.reason, "insufficient data for socket/platform");
}

#[test]
fn cpu_motherboard_missing_component_is_unknown() {
    let cpu = with_socket("cpu1", Cpu, "AM5", &[]);
    assert_eq!(
        check_cpu_motherboard(Some(&cpu), None).status,
        CompatStatus::Unknown
    );
    assert_eq!(
        check_cpu_motherboard(None, Some(&cpu)).status,
        CompatStatus::Unknown
    );
}

#[test]
fn cpu_motherboard_wrong_types_are_unknown() {
    let cpu = with_socket("cpu1", Cpu, "AM5", &[]);
    let ram = with_socket("ram1", Ram, "AM5", &[]);
    let result = check_cpu_motherboard(Some(&cpu), Some(&ram));
    assert_eq!(result.status, CompatStatus::Unknown);
    assert_eq!(
        result.reason,
        "unexpected component types for cpu/motherboard check"
    );
}

#[test]
fn ram_type_match_is_case_insensitive() {
    let board = with_specs("mb1", Motherboard, &[("ram_type", "DDR5")]);
    let ram = with_specs("ram1", Ram, &[("ram_type", "ddr5")]);
    let result = check_ram(Some(&board), &[&ram]);
    assert_eq!(result.status, CompatStatus::Confirmed);
    assert_eq!(result.reason, "ram type/slots compatible");
}

#[test]
fn ram_type_mismatch_is_incompatible() {
    let board = with_specs("mb1", Motherboard, &[("ram_type", "DDR5")]);
    let ram = with_specs("ram1", Ram, &[("ram_type", "DDR4")]);
    let result = check_ram(Some(&board), &[&ram]);
    assert_eq!(result.status, CompatStatus::Incompatible);
    assert_eq!(result.reason, "memory type mismatch");
}

#[test]
fn ram_type_alias_memory_type_is_supported() {
    let board = with_specs("mb1", Motherboard, &[("memory_type", "DDR4")]);
    let ram = with_specs("ram1", Ram, &[("type", "DDR4")]);
    assert_eq!(
        check_ram(Some(&board), &[&ram]).status,
        CompatStatus::Confirmed
    );
}

#[test]
fn ram_without_type_is_unknown() {
    let board = with_specs("mb1", Motherboard, &[("ram_type", "DDR5")]);
    let ram = make_component("ram1", Ram);
    let result = check_ram(Some(&board), &[&ram]);
    assert_eq!(result.status, CompatStatus::Unknown);
    assert_eq!(result.reason, "insufficient data for ram type");
}

#[test]
fn motherboard_without_ram_type_is_unknown() {
    let board = make_component("mb1", Motherboard);
    let ram = with_specs("ram1", Ram, &[("ram_type", "DDR5")]);
    let result = check_ram(Some(&board), &[&ram]);
    assert_eq!(result.status, CompatStatus::Unknown);
    assert_eq!(result.reason, "insufficient data for memory compatibility");
}

#[test]
fn ram_slots_are_checked() {
    let board = with_specs(
        "mb1",
        Motherboard,
        &[("ram_type", "DDR5"), ("ram_slots", "1")],
    );
    let ram1 = with_specs("ram1", Ram, &[("ram_type", "DDR5")]);
    let ram2 = with_specs("ram2", Ram, &[("ram_type", "DDR5")]);
    let result = check_ram(Some(&board), &[&ram1, &ram2]);
    assert_eq!(result.status, CompatStatus::Incompatible);
    assert_eq!(result.reason, "exceeds memory slots");
}

#[test]
fn more_than_one_stick_is_not_confirmed_when_the_slots_are_unreadable() {
    let board = with_specs(
        "mb1",
        Motherboard,
        &[("ram_type", "DDR5"), ("ram_slots", "many")],
    );
    let rams: Vec<Component> = (0..5)
        .map(|index| with_specs(&format!("ram{index}"), Ram, &[("ram_type", "DDR5")]))
        .collect();
    let refs: Vec<&Component> = rams.iter().collect();
    assert_eq!(check_ram(Some(&board), &refs).status, CompatStatus::Unknown);
    assert_eq!(
        check_ram(Some(&board), &refs[..1]).status,
        CompatStatus::Confirmed
    );
}

#[test]
fn ram_check_without_ram_or_motherboard_is_unknown() {
    let board = make_component("mb1", Motherboard);
    let ram = with_specs("ram1", Ram, &[("ram_type", "DDR5")]);
    assert_eq!(check_ram(None, &[&ram]).status, CompatStatus::Unknown);
    assert_eq!(check_ram(Some(&board), &[]).status, CompatStatus::Unknown);
}

#[test]
fn ram_check_ignores_non_ram_components() {
    let board = with_specs("mb1", Motherboard, &[("ram_type", "DDR5")]);
    let storage = make_component("st1", Storage);
    let result = check_ram(Some(&board), &[&storage]);
    assert_eq!(result.status, CompatStatus::Unknown);
    assert_eq!(result.reason, "no ram provided");
}

#[test]
fn parse_non_negative_int_cases() {
    assert_eq!(parse_non_negative_int("650"), Some(650));
    assert_eq!(parse_non_negative_int("0"), Some(0));
    assert_eq!(parse_non_negative_int("-1"), None);
    assert_eq!(parse_non_negative_int("abc"), None);
}

#[test]
fn registered_ecc_is_confirmed_only_when_motherboard_documents_support() {
    let board = with_specs(
        "mb1",
        Motherboard,
        &[
            ("ram_type", "DDR4"),
            ("ecc_support", "registered_and_unbuffered"),
        ],
    );
    let ram = with_specs(
        "ram1",
        Ram,
        &[("ram_type", "DDR4"), ("ecc_type", "registered")],
    );
    let result = check_ram(Some(&board), &[&ram]);
    assert_eq!(result.status, CompatStatus::Confirmed);
    assert_eq!(result.code, "ram_compatible");
}

#[test]
fn registered_ecc_without_documented_support_is_unknown() {
    let board = with_specs(
        "mb1",
        Motherboard,
        &[("ram_type", "DDR4"), ("ram_slots", "4")],
    );
    let ram = with_specs(
        "ram1",
        Ram,
        &[("ram_type", "DDR4"), ("ecc_type", "registered")],
    );
    let result = check_ram(Some(&board), &[&ram]);
    assert_eq!(result.status, CompatStatus::Unknown);
    assert_eq!(result.reason, "insufficient data for ecc support");
    assert_eq!(result.code, "missing_ecc_support");
}

#[test]
fn registered_ecc_with_explicitly_unsupported_board_is_incompatible() {
    let board = with_specs(
        "mb1",
        Motherboard,
        &[("ram_type", "DDR4"), ("ecc_support", "unbuffered")],
    );
    let ram = with_specs(
        "ram1",
        Ram,
        &[("ram_type", "DDR4"), ("ecc_type", "registered")],
    );
    let result = check_ram(Some(&board), &[&ram]);
    assert_eq!(result.status, CompatStatus::Incompatible);
    assert_eq!(
        result.reason,
        "registered ecc is not supported by motherboard"
    );
}

#[test]
fn non_ecc_ram_does_not_require_ecc_support() {
    let board = with_specs("mb1", Motherboard, &[("ram_type", "DDR4")]);
    let ram = with_specs(
        "ram1",
        Ram,
        &[("ram_type", "DDR4"), ("ecc_type", "non_ecc")],
    );
    assert_eq!(
        check_ram(Some(&board), &[&ram]).status,
        CompatStatus::Confirmed
    );
}

#[test]
fn missing_power_specs_do_not_erase_component_compatibility() {
    let cpu = on_platform("cpu1", Cpu, "LGA2011-3", Platform::IntelXeonLga2011_3);
    let board = Component {
        platform: Platform::IntelX99,
        cpu_support: vec![support("cpu1", CpuSupportStatus::Supported, None)],
        ..with_socket(
            "mb1",
            Motherboard,
            "LGA2011-3",
            &[("ram_type", "DDR4"), ("ram_slots", "2")],
        )
    };
    let ram = with_specs("ram1", Ram, &[("ram_type", "DDR4")]);
    assert_eq!(
        check_cpu_motherboard(Some(&cpu), Some(&board)).status,
        CompatStatus::Confirmed
    );
    assert_eq!(
        check_ram(Some(&board), &[&ram]).status,
        CompatStatus::Confirmed
    );
}

#[test]
fn cooler_socket_list_with_lga2011_v3_matches_xeon_socket() {
    let cpu = with_socket("cpu1", Cpu, "LGA2011-3", &[("tdp_watts", "105")]);
    let cooler = with_specs(
        "cooler1",
        Cooler,
        &[
            ("socket", "Intel 2066 / 2011-V3 / LGA 1200; AMD AM4"),
            ("cooling_capacity_watts", "180"),
        ],
    );
    let result = check_cooler(Some(&cpu), Some(&cooler));
    assert_eq!(result.status, CompatStatus::Confirmed);
    assert_eq!(result.code, "cooler_socket_match");
}

#[test]
fn cooler_socket_mismatch_is_incompatible() {
    let cpu = with_socket("cpu1", Cpu, "AM5", &[]);
    let cooler = with_socket("cooler1", Cooler, "LGA2011-3", &[]);
    let result = check_cooler(Some(&cpu), Some(&cooler));
    assert_eq!(result.status, CompatStatus::Incompatible);
    assert_eq!(result.code, "cooler_socket_mismatch");
}

#[test]
fn cooler_without_documented_socket_is_unknown() {
    let cpu = with_socket("cpu1", Cpu, "AM5", &[]);
    let cooler = make_component("cooler1", Cooler);
    let result = check_cooler(Some(&cpu), Some(&cooler));
    assert_eq!(result.status, CompatStatus::Unknown);
    assert_eq!(result.code, "missing_cooler_socket_data");
}

#[test]
fn cooler_thermal_capacity_below_cpu_tdp_is_incompatible() {
    let cpu = with_socket("cpu1", Cpu, "AM5", &[("tdp_watts", "120")]);
    let cooler = with_socket(
        "cooler1",
        Cooler,
        "AM5",
        &[("cooling_capacity_watts", "90")],
    );
    let result = check_cooler(Some(&cpu), Some(&cooler));
    assert_eq!(result.status, CompatStatus::Incompatible);
    assert_eq!(result.code, "cooler_tdp_insufficient");
}

#[test]
fn missing_cooler_capacity_does_not_downgrade_a_documented_socket_match() {
    let cpu = with_socket("cpu1", Cpu, "AM5", &[("tdp_watts", "120")]);
    let cooler = with_socket("cooler1", Cooler, "AM5", &[]);
    assert_eq!(
        check_cooler(Some(&cpu), Some(&cooler)).status,
        CompatStatus::Confirmed
    );
}

#[test]
fn case_accepting_atx_also_accepts_micro_atx_board() {
    let board = with_specs("mb1", Motherboard, &[("form_factor", "Micro-ATX")]);
    let case = with_specs("case1", Case, &[("form_factor", "ATX, Micro-ATX")]);
    let result = check_case(Some(&board), Some(&case));
    assert_eq!(result.status, CompatStatus::Confirmed);
    assert_eq!(result.code, "case_form_match");
}

#[test]
fn small_case_does_not_accept_larger_board() {
    let board = with_specs("mb1", Motherboard, &[("form_factor", "ATX")]);
    let case = with_specs("case1", Case, &[("form_factor", "Mini-ITX")]);
    let result = check_case(Some(&board), Some(&case));
    assert_eq!(result.status, CompatStatus::Incompatible);
    assert_eq!(result.code, "case_form_mismatch");
}

#[test]
fn case_without_documented_form_factor_is_unknown() {
    let board = with_specs("mb1", Motherboard, &[("form_factor", "ATX")]);
    let case = make_component("case1", Case);
    let result = check_case(Some(&board), Some(&case));
    assert_eq!(result.status, CompatStatus::Unknown);
    assert_eq!(result.code, "missing_case_form_factor_data");
}

#[test]
fn gpu_with_pci_express_interface_is_confirmed() {
    let gpu = with_specs("gpu1", Gpu, &[("interface", "PCIe 3.0 x16")]);
    let result = check_gpu(Some(&gpu));
    assert_eq!(result.status, CompatStatus::Confirmed);
    assert_eq!(result.code, "gpu_interface_ok");
}

#[test]
fn gpu_without_documented_interface_is_unknown() {
    let gpu = make_component("gpu1", Gpu);
    let result = check_gpu(Some(&gpu));
    assert_eq!(result.status, CompatStatus::Unknown);
    assert_eq!(result.code, "missing_gpu_interface");
}

#[test]
fn gpu_with_non_pci_express_interface_is_incompatible() {
    let gpu = with_specs("gpu1", Gpu, &[("interface", "AGP 8x")]);
    let result = check_gpu(Some(&gpu));
    assert_eq!(result.status, CompatStatus::Incompatible);
    assert_eq!(result.code, "unsupported_gpu_interface");
}

#[test]
fn integrated_graphics_uses_explicit_spec() {
    for (value, expected) in [
        ("yes", true),
        ("true", true),
        ("no", false),
        ("false", false),
        ("n/a", false),
    ] {
        let cpu = with_specs("cpu1", Cpu, &[("integrated_graphics", value)]);
        assert_eq!(cpu_has_integrated_graphics(&cpu), (Some(expected), "spec"));
    }
}

#[test]
fn integrated_graphics_is_unknown_without_explicit_spec() {
    let cpu = Component::new("cpu1", Cpu, "CPU with Radeon Graphics");
    assert_eq!(cpu_has_integrated_graphics(&cpu), (None, "unknown"));
}

#[test]
fn a_card_longer_than_the_case_is_rejected_and_a_missing_length_is_only_flagged() {
    let gpu = |specs: &[(&str, &str)]| with_specs("gpu", ComponentType::Gpu, specs);
    let case = |specs: &[(&str, &str)]| with_specs("case", ComponentType::Case, specs);
    let limit = case(&[("max_gpu_length_mm", "260")]);
    let code = |gpu: &Component| match gpu_case_fit(gpu, &limit) {
        GpuCaseFit::Checked(check) => (check.code, check.status),
        GpuCaseFit::Unverified { .. } => panic!("as duas medidas existem"),
    };
    assert_eq!(
        code(&gpu(&[("length_mm", "260")])),
        ("gpu_length_ok", CompatStatus::Confirmed)
    );
    assert_eq!(
        code(&gpu(&[("length_mm", "261")])),
        ("gpu_too_long", CompatStatus::Incompatible)
    );
    for (card, chassis, expected) in [
        (gpu(&[]), &limit, Some(260)),
        (gpu(&[("length_mm", "26 cm")]), &limit, Some(260)),
        (gpu(&[("length_mm", "220")]), &case(&[]), None),
    ] {
        assert_eq!(
            gpu_case_fit(&card, chassis),
            GpuCaseFit::Unverified {
                max_length_mm: expected
            }
        );
    }
}
