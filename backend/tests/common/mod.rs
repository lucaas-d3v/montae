//! Construtores de dados sintéticos para os testes.
#![allow(dead_code)]

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Request, StatusCode};
use montador_backend::catalog::{Catalog, CatalogParts};
use montador_backend::domain::component::{Component, CpuSupport, IncludedCooler, Specs};
use montador_backend::domain::enums::{
    ComponentType, CpuSupportStatus, Currency, Platform, SupportSource,
};
use montador_backend::domain::price::PriceRecord;
use tower::ServiceExt;

pub const DEFAULT_PRICES: [(&str, u64); 8] = [
    ("cpu1", 100_000),
    ("mb1", 80_000),
    ("ram1", 30_000),
    ("st1", 20_000),
    ("psu1", 25_000),
    ("cooler1", 10_000),
    ("case1", 15_000),
    ("gpu1", 15_000),
];

pub fn specs(entries: &[(&str, &str)]) -> Specs {
    entries.iter().map(|&(k, v)| (k, v)).collect()
}

pub fn make_component(id: &str, component_type: ComponentType) -> Component {
    Component::new(id, component_type, id)
}

pub fn with_specs(id: &str, component_type: ComponentType, entries: &[(&str, &str)]) -> Component {
    Component {
        specs: specs(entries),
        ..make_component(id, component_type)
    }
}

pub fn with_socket(
    id: &str,
    component_type: ComponentType,
    socket: &str,
    entries: &[(&str, &str)],
) -> Component {
    Component {
        socket: Some(socket.to_owned()),
        ..with_specs(id, component_type, entries)
    }
}

pub fn make_price(id: &str, cents: u64) -> PriceRecord {
    make_price_in(id, cents, Currency::Brl)
}

pub fn make_price_in(id: &str, cents: u64, currency: Currency) -> PriceRecord {
    let mut price = PriceRecord::new(
        id,
        "loja-teste",
        cents,
        currency,
        "2024-01-01T00:00:00Z",
        "teste",
    );
    price.in_stock = Some(true);
    price
}

pub fn support(cpu_id: &str, status: CpuSupportStatus, min_bios: Option<&str>) -> CpuSupport {
    CpuSupport {
        cpu_id: cpu_id.to_owned(),
        status,
        min_bios: min_bios.map(str::to_owned),
        bios_unlisted: false,
        source: SupportSource::Manufacturer,
        source_url: "https://exemplo.com/lista-de-cpus".to_owned(),
        checked_at: "2026-12-22".to_owned(),
    }
}

pub fn included_cooler(height_mm: u32) -> IncludedCooler {
    IncludedCooler {
        name: "Cooler da caixa".to_owned(),
        height_mm,
        source_url: "https://exemplo.com/processador".to_owned(),
        height_source_url: "https://exemplo.com/cooler".to_owned(),
        checked_at: "2026-12-22".to_owned(),
    }
}

/// Completa os dados que o motor exige e que não são o assunto da maioria dos testes: a lista de
/// processadores de cada placa sem lista e as medidas de cooler e gabinete sem medida.
pub fn complete_fit_data(components: &mut [Component]) {
    let cpus: Vec<Component> = components
        .iter()
        .filter(|c| c.component_type == ComponentType::Cpu)
        .cloned()
        .collect();
    let with_default = |component: &mut Component, key: &str, value: &str| {
        if component.specs.get(key).is_none() {
            component.specs = component
                .specs
                .iter()
                .chain([(key, value)])
                .map(|(k, v)| (k.to_owned(), v.to_owned()))
                .collect();
        }
    };
    for component in components {
        match component.component_type {
            ComponentType::Motherboard if component.cpu_support.is_empty() => {
                component.cpu_support = cpus
                    .iter()
                    .filter(|cpu| {
                        (cpu.socket.is_some() && component.socket.is_some())
                            || (cpu.platform != Platform::Unknown
                                && component.platform != Platform::Unknown)
                    })
                    .map(|cpu| support(&cpu.id, CpuSupportStatus::Supported, None))
                    .collect();
            }
            ComponentType::Cooler => with_default(component, "height_mm", "100"),
            ComponentType::Case => with_default(component, "max_cooler_height_mm", "160"),
            _ => {}
        }
    }
}

/// A janela larga mantém atuais os preços sintéticos de 2024.
pub fn make_catalog(mut components: Vec<Component>, prices: Vec<PriceRecord>) -> Catalog {
    complete_fit_data(&mut components);
    Catalog::new(CatalogParts {
        components,
        prices,
        fresh_price_days: 36_500,
        max_price_age_days: 36_500,
        ..CatalogParts::default()
    })
    .expect("catálogo de teste válido")
}

pub struct Standard {
    pub cpu_socket: Option<&'static str>,
    pub mb_socket: Option<&'static str>,
    pub cpu_platform: Platform,
    pub mb_platform: Platform,
    pub cpu_specs: Option<Vec<(&'static str, &'static str)>>,
    pub mb_specs: Option<Vec<(&'static str, &'static str)>>,
    pub ram_specs: Option<Vec<(&'static str, &'static str)>>,
    pub storage_specs: Option<Vec<(&'static str, &'static str)>>,
    pub psu_specs: Option<Vec<(&'static str, &'static str)>>,
    pub cooler_specs: Option<Vec<(&'static str, &'static str)>>,
    pub case_specs: Option<Vec<(&'static str, &'static str)>>,
    pub gpu_specs: Option<Vec<(&'static str, &'static str)>>,
    pub include_gpu: bool,
    pub prices: Option<Vec<(&'static str, u64)>>,
    pub price_currency: Currency,
    pub extra_components: Vec<Component>,
    pub extra_prices: Vec<PriceRecord>,
}

impl Default for Standard {
    fn default() -> Self {
        Self {
            cpu_socket: Some("AM5"),
            mb_socket: Some("AM5"),
            cpu_platform: Platform::AmdAm5,
            mb_platform: Platform::AmdAm5,
            cpu_specs: None,
            mb_specs: None,
            ram_specs: None,
            storage_specs: None,
            psu_specs: None,
            cooler_specs: None,
            case_specs: None,
            gpu_specs: None,
            include_gpu: false,
            prices: None,
            price_currency: Currency::Brl,
            extra_components: Vec::new(),
            extra_prices: Vec::new(),
        }
    }
}

impl Standard {
    /// Por padrão, uma montagem confirmada e totalmente especificada, cuja CPU documenta iGPU.
    pub fn build(self) -> Catalog {
        let (components, prices) = self.parts();
        make_catalog(components, prices)
    }

    pub fn parts(self) -> (Vec<Component>, Vec<PriceRecord>) {
        let cpu_specs = self
            .cpu_specs
            .unwrap_or_else(|| vec![("power_draw_watts", "120"), ("integrated_graphics", "yes")]);
        let mut mb_specs = self.mb_specs.unwrap_or_else(|| {
            vec![
                ("ram_type", "DDR5"),
                ("ram_slots", "4"),
                ("power_draw_watts", "50"),
                ("form_factor", "ATX"),
            ]
        });
        if !mb_specs
            .iter()
            .any(|(k, _)| *k == "form_factor" || *k == "formfactor")
        {
            mb_specs.push(("form_factor", "ATX"));
        }
        let ram_specs = self
            .ram_specs
            .unwrap_or_else(|| vec![("ram_type", "DDR5"), ("power_draw_watts", "10")]);
        let storage_specs = self
            .storage_specs
            .unwrap_or_else(|| vec![("power_draw_watts", "10")]);
        let psu_specs = self.psu_specs.unwrap_or_else(|| vec![("wattage", "650")]);
        let cooler_specs = self.cooler_specs.unwrap_or_else(|| {
            let mut defaults = vec![("cooling_capacity_watts", "150")];
            if let Some(socket) = self.cpu_socket {
                defaults.push(("socket", socket));
            }
            defaults
        });
        let cooler_socket = cooler_specs
            .iter()
            .find(|(k, _)| *k == "socket")
            .map(|(_, v)| (*v).to_owned());
        let case_specs = self
            .case_specs
            .unwrap_or_else(|| vec![("form_factor", "ATX")]);
        let gpu_specs = self
            .gpu_specs
            .unwrap_or_else(|| vec![("interface", "PCIe 3.0 x16"), ("power_draw_watts", "50")]);
        let price_map: Vec<(&str, u64)> = self.prices.unwrap_or_else(|| DEFAULT_PRICES.to_vec());

        let mut components = vec![
            Component {
                socket: self.cpu_socket.map(str::to_owned),
                platform: self.cpu_platform,
                ..with_specs("cpu1", ComponentType::Cpu, &cpu_specs)
            },
            Component {
                socket: self.mb_socket.map(str::to_owned),
                platform: self.mb_platform,
                ..with_specs("mb1", ComponentType::Motherboard, &mb_specs)
            },
            with_specs("ram1", ComponentType::Ram, &ram_specs),
            with_specs("st1", ComponentType::Storage, &storage_specs),
            with_specs("psu1", ComponentType::Psu, &psu_specs),
            Component {
                socket: cooler_socket,
                ..with_specs("cooler1", ComponentType::Cooler, &cooler_specs)
            },
            with_specs("case1", ComponentType::Case, &case_specs),
        ];
        if self.include_gpu {
            components.push(with_specs("gpu1", ComponentType::Gpu, &gpu_specs));
        }
        components.extend(self.extra_components);

        let mut prices: Vec<PriceRecord> = price_map
            .iter()
            .filter(|(id, _)| components.iter().any(|c| c.id == *id))
            .map(|&(id, cents)| make_price_in(id, cents, self.price_currency))
            .collect();
        prices.extend(self.extra_prices);
        complete_fit_data(&mut components);
        (components, prices)
    }
}

pub fn standard() -> Catalog {
    Standard::default().build()
}

pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&self.body).expect("corpo JSON")
    }
}

pub async fn send(app: &Router, request: Request<Body>) -> Reply {
    let response = app.clone().oneshot(request).await.expect("infalível");
    let (parts, body) = response.into_parts();
    Reply {
        status: parts.status,
        headers: parts.headers,
        body: to_bytes(body, usize::MAX).await.expect("corpo").to_vec(),
    }
}

pub async fn get(app: &Router, path: &str) -> Reply {
    send(
        app,
        Request::get(path).body(Body::empty()).expect("requisição"),
    )
    .await
}

pub async fn post_json(app: &Router, path: &str, body: serde_json::Value) -> Reply {
    post_raw(app, path, body.to_string().into_bytes()).await
}

pub async fn post_raw(app: &Router, path: &str, body: Vec<u8>) -> Reply {
    send(
        app,
        Request::post(path)
            .header("content-type", "application/json")
            .body(Body::from(body))
            .expect("requisição"),
    )
    .await
}

pub const RECOMMEND: &str = "/api/v1/mount/recommend";

pub fn assert_error_shape(body: &serde_json::Value, error_code: &str) {
    let object = body.as_object().expect("objeto de erro");
    assert_eq!(object.len(), 3);
    assert_eq!(object["error_code"], error_code);
    assert!(!object["message"].as_str().expect("message").is_empty());
    assert!(object["details"].is_null() || object["details"].is_string());
}

/// O catálogo sem os kits que pedem aviso: o que sobra é o que o motor confirma por inteiro.
#[allow(dead_code)]
pub fn without_risky_kits(catalog: &Catalog) -> Catalog {
    let risky = |id: &str| {
        catalog
            .kits
            .iter()
            .any(|kit| kit.id == id && !kit.risks.is_empty())
    };
    let mut kits = catalog.kits.clone();
    kits.retain(|kit| !risky(&kit.id));
    let mut prices = catalog.prices.clone();
    prices.retain(|price| !risky(&price.component_id));
    Catalog::new(CatalogParts {
        components: catalog.components.clone(),
        kits,
        prices,
        format_version: catalog.format_version,
        updated_at: catalog.updated_at.clone(),
        state: catalog.state,
        explanation: catalog.explanation.clone(),
        fresh_price_days: catalog.fresh_price_days,
        max_price_age_days: catalog.max_price_age_days,
    })
    .unwrap()
}

/// Catálogo congelado, que o robô de preços não muda (`frontend/scripts/capture-guides.sh --congelar`). O publicado é
/// conferido em `tests/real_catalog.rs`: um preço novo não pode derrubar um teste de regra.
pub fn frozen_catalog_path() -> std::path::PathBuf {
    std::path::PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../frontend/test-data/catalog.json"
    ))
}
