use std::collections::BTreeSet;

use crate::domain::compat::CompatResult;
use crate::domain::component::{Component, IncludedCooler};
use crate::domain::enums::{CompatStatus, ComponentType, CpuSupportStatus, Platform};
use crate::py::text::{casefold, split_whitespace, strip};

pub use crate::py::text::parse_non_negative_int;

const ECC_REGISTERED_VALUES: &[&str] = &["registered", "reg_ecc", "ecc_registered", "rdimm"];
const ECC_REGISTERED_SUPPORT_VALUES: &[&str] = &[
    "registered",
    "registered_and_unbuffered",
    "reg_ecc",
    "ecc_registered",
];

const fn unknown(reason: &'static str, code: &'static str) -> CompatResult {
    CompatResult::new(CompatStatus::Unknown, reason, code)
}

const fn incompatible(reason: &'static str, code: &'static str) -> CompatResult {
    CompatResult::new(CompatStatus::Incompatible, reason, code)
}

const fn confirmed(reason: &'static str, code: &'static str) -> CompatResult {
    CompatResult::new(CompatStatus::Confirmed, reason, code)
}

pub fn get_spec<'a>(component: &'a Component, keys: &[&str]) -> Option<&'a str> {
    keys.iter().find_map(|key| component.specs.get(key))
}

fn normalized(value: Option<&str>) -> Option<String> {
    let result = casefold(strip(value?)).replace(['-', ' '], "_");
    match result.as_str() {
        "" | "unknown" | "unverified" | "not_documented" => None,
        _ => Some(result),
    }
}

pub fn check_cpu_motherboard(
    cpu: Option<&Component>,
    motherboard: Option<&Component>,
) -> CompatResult {
    let (Some(cpu), Some(motherboard)) = (cpu, motherboard) else {
        return unknown("missing component for socket check", "missing_component");
    };
    if cpu.component_type != ComponentType::Cpu
        || motherboard.component_type != ComponentType::Motherboard
    {
        return unknown(
            "unexpected component types for cpu/motherboard check",
            "unexpected_component_type",
        );
    }
    let same_socket = match (&cpu.socket, &motherboard.socket) {
        (Some(cpu_socket), Some(board_socket)) if cpu_socket != board_socket => {
            return incompatible("socket mismatch", "socket_mismatch");
        }
        (Some(_), Some(_)) => true,
        _ => false,
    };
    // A plataforma só é alternativa ao soquete quando os dois lados a conhecem.
    let same_platform = !same_socket
        && cpu.platform != Platform::Unknown
        && motherboard.platform != Platform::Unknown;
    if same_platform && cpu.platform != motherboard.platform {
        return incompatible("platform mismatch", "platform_mismatch");
    }
    // Encaixar não é funcionar: quem confirma é a lista de processadores da placa.
    match motherboard.cpu_support_for(cpu) {
        Some(entry) => match entry.status {
            CpuSupportStatus::Supported if entry.min_bios.is_some() => confirmed(
                "cpu is supported from a minimum bios version",
                "cpu_supported_min_bios",
            ),
            CpuSupportStatus::Supported if entry.bios_unlisted => confirmed(
                "cpu is supported, but the board publishes no bios version",
                "cpu_supported_bios_unlisted",
            ),
            CpuSupportStatus::Supported => {
                confirmed("cpu is in the board support list", "cpu_supported")
            }
            CpuSupportStatus::BetaBiosOnly => {
                unknown("cpu is supported only by a beta bios", "cpu_beta_bios_only")
            }
            CpuSupportStatus::NotListed => {
                incompatible("cpu is not in the board support list", "cpu_not_listed")
            }
        },
        None if same_socket || same_platform => unknown(
            "socket matches, but there is no cpu support data for this board",
            "missing_cpu_support_data",
        ),
        None => unknown(
            "insufficient data for socket/platform",
            "missing_socket_data",
        ),
    }
}

pub fn check_ram(motherboard: Option<&Component>, ram_list: &[&Component]) -> CompatResult {
    let Some(motherboard) = motherboard else {
        return unknown("missing motherboard", "missing_motherboard");
    };
    let rams: Vec<&Component> = ram_list
        .iter()
        .copied()
        .filter(|component| component.component_type == ComponentType::Ram)
        .collect();
    if rams.is_empty() {
        return unknown("no ram provided", "missing_ram");
    }
    let Some(board_type) = get_spec(motherboard, &["ram_type", "memory_type"]) else {
        return unknown(
            "insufficient data for memory compatibility",
            "missing_memory_type",
        );
    };
    let board_type = casefold(board_type);
    for ram in &rams {
        let Some(ram_type) = get_spec(ram, &["ram_type", "memory_type", "type"]) else {
            return unknown("insufficient data for ram type", "missing_ram_type");
        };
        if board_type != casefold(ram_type) {
            return incompatible("memory type mismatch", "memory_type_mismatch");
        }
    }

    let slots =
        get_spec(motherboard, &["ram_slots", "memory_slots"]).and_then(parse_non_negative_int);
    let modules: u64 = rams
        .iter()
        .map(|ram| {
            get_spec(ram, &["modules"])
                .and_then(parse_non_negative_int)
                .unwrap_or(1)
        })
        .sum();
    if slots.is_some_and(|slots| modules > slots) {
        return incompatible("exceeds memory slots", "memory_slots_exceeded");
    }
    if slots.is_none() && modules > 1 {
        return unknown("insufficient data for memory slots", "missing_memory_slots");
    }

    // ECC registrada (RDIMM) não é intercambiável com UDIMM comum: só é compatível quando a placa
    // documenta suporte explícito; caso contrário, o resultado fica desconhecido.
    for ram in &rams {
        let ecc_type = normalized(get_spec(ram, &["ecc_type", "ecc"]));
        if !ecc_type
            .as_deref()
            .is_some_and(|value| ECC_REGISTERED_VALUES.contains(&value))
        {
            continue;
        }
        let Some(support) = normalized(get_spec(motherboard, &["ecc_support"])) else {
            return unknown("insufficient data for ecc support", "missing_ecc_support");
        };
        if !ECC_REGISTERED_SUPPORT_VALUES.contains(&support.as_str()) {
            return incompatible(
                "registered ecc is not supported by motherboard",
                "ecc_not_supported",
            );
        }
    }
    confirmed("ram type/slots compatible", "ram_compatible")
}

/// Normaliza uma lista de sockets em tokens comparáveis, como `"LGA2066 / 2011-V3 / AM4"`. Só os
/// tokens documentados valem: um valor ausente nunca é curinga.
fn socket_tokens(value: Option<&str>) -> BTreeSet<String> {
    let Some(value) = value else {
        return BTreeSet::new();
    };
    value
        .split([';', '|', '/', ','])
        .filter_map(|part| {
            let token = casefold(strip(part));
            if token.is_empty() {
                return None;
            }
            let token = token
                .replace("intel", "")
                .replace("amd", "")
                .replace("socket", "")
                .replace("cpu", "")
                .replace("lga", "")
                .replace("fc", "")
                .replace("2011-v3", "20113")
                .replace("2011v3", "20113");
            let token: String = token.chars().filter(|c| c.is_alphanumeric()).collect();
            (!token.is_empty()).then_some(token)
        })
        .collect()
}

fn cooler_sockets(cooler: &Component) -> BTreeSet<String> {
    let mut tokens = socket_tokens(cooler.socket.as_deref());
    for key in ["socket", "cpu_socket", "supported_sockets", "sockets"] {
        tokens.extend(socket_tokens(cooler.specs.get(key)));
    }
    tokens
}

fn published_tdp(component: &Component, keys: &[&str]) -> Option<u64> {
    keys.iter()
        .find_map(|key| component.specs.get(key).and_then(parse_non_negative_int))
}

pub fn check_cooler(cpu: Option<&Component>, cooler: Option<&Component>) -> CompatResult {
    let (Some(cpu), Some(cooler)) = (cpu, cooler) else {
        return unknown("missing component for cooler check", "missing_component");
    };
    if cpu.component_type != ComponentType::Cpu || cooler.component_type != ComponentType::Cooler {
        return unknown(
            "unexpected component types for cooler check",
            "unexpected_component_type",
        );
    }
    let cpu_sockets = socket_tokens(cpu.socket.as_deref());
    let supported = cooler_sockets(cooler);
    if cpu_sockets.is_empty() || supported.is_empty() {
        return unknown(
            "insufficient data for cooler socket compatibility",
            "missing_cooler_socket_data",
        );
    }
    if cpu_sockets.is_disjoint(&supported) {
        return incompatible("cooler socket mismatch", "cooler_socket_mismatch");
    }
    let cpu_tdp = published_tdp(cpu, &["tdp_watts", "power_draw_watts", "consumption_watts"]);
    let cooler_tdp = published_tdp(
        cooler,
        &[
            "tdp_watts",
            "max_tdp_watts",
            "cooling_capacity_watts",
            "supported_tdp_watts",
        ],
    );
    if let (Some(cpu_tdp), Some(cooler_tdp)) = (cpu_tdp, cooler_tdp)
        && cooler_tdp < cpu_tdp
    {
        return incompatible(
            "cooler thermal capacity is below the cpu tdp",
            "cooler_tdp_insufficient",
        );
    }
    confirmed("cooler socket compatible", "cooler_socket_match")
}

fn form_factor_rank(token: &str) -> Option<u8> {
    let canonical = match token {
        "matx" | "microatx" | "uatx" => "micro_atx",
        "itx" => "mini_itx",
        "miniatx" => "mini_atx",
        "flexatx" => "flex_atx",
        other => other,
    };
    match canonical {
        "atx" => Some(3),
        "micro_atx" => Some(2),
        "mini_itx" | "mini_atx" | "flex_atx" => Some(1),
        _ => None,
    }
}

fn form_factor_ranks(value: Option<&str>) -> Vec<u8> {
    let Some(value) = value else {
        return Vec::new();
    };
    let separated = value.replace([',', '/', ';', '|'], " ");
    split_whitespace(&separated)
        .filter_map(|part| normalized(Some(part)))
        .filter_map(|token| form_factor_rank(&token))
        .collect()
}

pub fn check_case(motherboard: Option<&Component>, case: Option<&Component>) -> CompatResult {
    let (Some(motherboard), Some(case)) = (motherboard, case) else {
        return unknown("missing component for case check", "missing_component");
    };
    if motherboard.component_type != ComponentType::Motherboard
        || case.component_type != ComponentType::Case
    {
        return unknown(
            "unexpected component types for case check",
            "unexpected_component_type",
        );
    }
    let board_ranks = form_factor_ranks(get_spec(
        motherboard,
        &["form_factor", "formfactor", "motherboard_form_factor"],
    ));
    let case_ranks = form_factor_ranks(get_spec(
        case,
        &[
            "form_factor",
            "formfactor",
            "supported_form_factors",
            "motherboard_form_factors",
        ],
    ));
    let Some(largest_supported) = case_ranks.iter().copied().max() else {
        return unknown(
            "insufficient data for case compatibility",
            "missing_case_form_factor_data",
        );
    };
    if board_ranks.is_empty() {
        return unknown(
            "insufficient data for case compatibility",
            "missing_case_form_factor_data",
        );
    }
    // Um gabinete ATX aceita placas menores; o inverso nunca é presumido.
    if board_ranks.iter().any(|&rank| rank <= largest_supported) {
        confirmed("case form factor compatible", "case_form_match")
    } else {
        incompatible("case form factor incompatible", "case_form_mismatch")
    }
}

/// O cooler precisa caber na largura do gabinete. Sem uma das medidas, o resultado é desconhecido.
pub fn check_cooler_case(cooler: Option<&Component>, case: Option<&Component>) -> CompatResult {
    let (Some(cooler), Some(case)) = (cooler, case) else {
        return unknown(
            "missing component for cooler height check",
            "missing_component",
        );
    };
    if cooler.component_type != ComponentType::Cooler || case.component_type != ComponentType::Case
    {
        return unknown(
            "unexpected component types for cooler height check",
            "unexpected_component_type",
        );
    }
    let height = get_spec(cooler, &["height_mm"]).and_then(parse_non_negative_int);
    cooler_height_fits(height, case)
}

/// O cooler que vem na caixa do processador serve nele por definição.
pub fn check_included_cooler() -> CompatResult {
    confirmed("cooler included with the cpu", "cooler_included")
}

/// [`check_cooler_case`] para o cooler que vem na caixa do processador.
pub fn check_included_cooler_case(cooler: &IncludedCooler, case: &Component) -> CompatResult {
    cooler_height_fits(Some(u64::from(cooler.height_mm)), case)
}

fn cooler_height_fits(height: Option<u64>, case: &Component) -> CompatResult {
    let limit = get_spec(case, &["max_cooler_height_mm"]).and_then(parse_non_negative_int);
    match (height, limit) {
        (Some(height), Some(limit)) if height <= limit => {
            confirmed("cooler fits the case height", "cooler_height_ok")
        }
        (Some(_), Some(_)) => {
            incompatible("cooler is taller than the case allows", "cooler_too_tall")
        }
        _ => unknown(
            "insufficient data for cooler height",
            "missing_cooler_height_data",
        ),
    }
}

/// O que se sabe do comprimento da placa de vídeo no gabinete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuCaseFit {
    /// As duas medidas existem: vale como verificação de compatibilidade.
    Checked(CompatResult),
    /// Falta uma medida. Não rebaixa a montagem, porque muitas lojas não publicam o comprimento, mas a
    /// interface precisa avisar, com o limite do gabinete quando ele existe.
    Unverified { max_length_mm: Option<u64> },
}

pub fn gpu_case_fit(gpu: &Component, case: &Component) -> GpuCaseFit {
    let length = get_spec(gpu, &["length_mm"]).and_then(parse_non_negative_int);
    let limit = get_spec(case, &["max_gpu_length_mm"]).and_then(parse_non_negative_int);
    match (length, limit) {
        (Some(length), Some(limit)) if length <= limit => {
            GpuCaseFit::Checked(confirmed("gpu fits the case length", "gpu_length_ok"))
        }
        (Some(_), Some(_)) => GpuCaseFit::Checked(incompatible(
            "gpu is longer than the case allows",
            "gpu_too_long",
        )),
        _ => GpuCaseFit::Unverified {
            max_length_mm: limit,
        },
    }
}

pub fn check_gpu(gpu: Option<&Component>) -> CompatResult {
    let Some(gpu) = gpu else {
        return unknown("missing gpu", "missing_gpu");
    };
    if gpu.component_type != ComponentType::Gpu {
        return unknown(
            "unexpected component type for gpu check",
            "unexpected_component_type",
        );
    }
    let Some(interface) = get_spec(
        gpu,
        &[
            "interface",
            "bus",
            "bus_interface",
            "pcie_interface",
            "pcie_version",
        ],
    ) else {
        return unknown(
            "insufficient data for gpu interface",
            "missing_gpu_interface",
        );
    };
    let interface = normalized(Some(interface)).unwrap_or_default();
    if interface.contains("pcie") || interface.contains("pci_express") {
        confirmed("gpu uses a pci express interface", "gpu_interface_ok")
    } else {
        incompatible(
            "gpu interface is not pci express",
            "unsupported_gpu_interface",
        )
    }
}

/// Só flags explícitas do catálogo valem. Nome e marketing não substituem uma especificação.
pub fn cpu_has_integrated_graphics(cpu: &Component) -> (Option<bool>, &'static str) {
    let Some(value) = get_spec(cpu, &["integrated_graphics", "igpu", "graphics", "video"]) else {
        return (None, "unknown");
    };
    match normalized(Some(value)).as_deref() {
        Some("yes" | "true" | "1" | "present" | "available" | "supported") => (Some(true), "spec"),
        Some("no" | "false" | "0" | "absent" | "none" | "not_available" | "n/a" | "na") => {
            (Some(false), "spec")
        }
        _ => (None, "unknown"),
    }
}
