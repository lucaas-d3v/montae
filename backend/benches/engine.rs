//! Benchmark do motor de recomendação, sem a camada HTTP e sem dependências externas.
//!
//!     cargo bench --manifest-path backend/Cargo.toml --bench engine
//!
//! Mede cada fase separadamente, em tempo e em alocações, com o catálogo real e um instante fixo,
//! para que o resultado não mude quando os preços envelhecem.
//!
//! Antes e depois da correção de B3 (busca independente da ordem do JSON), com o catálogo de
//! 2026-12-20, `BENCH_RUNS=30`, mesma máquina, p50:
//!
//! | Medida                     | Antes                         | Depois                         |
//! | -------------------------- | ----------------------------- | ------------------------------ |
//! | `recommend` R$ 1.000       | 12,0 ms; 27.120 geradas       | 23,8 ms; 50.000 (limite)       |
//! | `recommend` R$ 3.000       | 11,8 ms; 231 recomendadas     | 24,2 ms; 0 recomendadas        |
//! | `recommend` R$ 5.000       | 11,9 ms; 7.440 recomendadas   | 21,8 ms; 1.278 recomendadas    |
//! | `recommend` R$ 10.000      | 11,8 ms; 7.680 recomendadas   | 22,5 ms; 3.960 recomendadas    |
//! | `search_at` R$ 3.000       | 8,4 ms (0,31 µs/combinação)   | 18,0 ms (0,36 µs/combinação)   |
//!
//! Antes, só a primeira GPU do arquivo entrava na busca, e peças indisponíveis quando observadas
//! eram recomendadas; o produto tinha 27.120 combinações. Depois, todas as GPUs entram (107.760
//! combinações sem limite), a poda por orçamento e as passadas gastam o limite primeiro no que
//! pode ser recomendado, e as recomendadas são as mesmas de uma busca sem limite. O tempo dobra
//! porque a busca passa a usar o limite inteiro; o custo por combinação fica quase igual.

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

use montador_backend::api::recommend::{recommend_at, review_reasons};
use montador_backend::api::validation::validate_recommend;
use montador_backend::catalog::loader::load_catalog_or_unavailable;
use montador_backend::compatibility::power::evaluate_psu_adequacy;
use montador_backend::compatibility::rules::{check_case, check_cooler, check_ram};
use montador_backend::config::default_catalog_path;
use montador_backend::domain::enums::{ComponentType, RecommendationStatus};
use montador_backend::domain::mount::MountRequest;
use montador_backend::domain::price::parse_utc_micros;
use montador_backend::mounting::generator::search_at;
use montador_backend::mounting::generator::{DEFAULT_MAX_COMBOS, generate_at};
use montador_backend::mounting::ranking::rank_configs;

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);

// SAFETY: delega ao alocador do sistema; só acrescenta contadores.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        BYTES.fetch_add(layout.size() as u64, Relaxed);
        let live = LIVE.fetch_add(layout.size() as u64, Relaxed) + layout.size() as u64;
        PEAK.fetch_max(live, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size() as u64, Relaxed);
        unsafe { System.dealloc(pointer, layout) }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        BYTES.fetch_add(new_size as u64, Relaxed);
        let live = LIVE.fetch_add(new_size as u64, Relaxed) + new_size as u64;
        LIVE.fetch_sub(layout.size() as u64, Relaxed);
        PEAK.fetch_max(live, Relaxed);
        unsafe { System.realloc(pointer, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn report(name: &str, mut samples: Vec<f64>, allocs: u64, bytes: u64) {
    samples.sort_by(f64::total_cmp);
    let at = |p: f64| samples[((samples.len() - 1) as f64 * p).round() as usize];
    println!(
        "{name:<34} min {:>9.3}  p50 {:>9.3}  p95 {:>9.3}  p99 {:>9.3} ms | {:>9} allocs {:>8.1} MB",
        samples[0],
        at(0.5),
        at(0.95),
        at(0.99),
        allocs,
        bytes as f64 / 1e6
    );
}

/// Executa `f` `runs` vezes e relata tempo e alocações por execução.
fn phase<R>(name: &str, runs: usize, mut f: impl FnMut() -> R) {
    let mut samples = Vec::with_capacity(runs);
    let (mut allocs, mut bytes) = (0, 0);
    for _ in 0..runs {
        let (a0, b0) = (ALLOCS.load(Relaxed), BYTES.load(Relaxed));
        let started = Instant::now();
        let result = f();
        samples.push(started.elapsed().as_secs_f64() * 1e3);
        allocs = ALLOCS.load(Relaxed) - a0;
        bytes = BYTES.load(Relaxed) - b0;
        black_box(result);
    }
    report(name, samples, allocs, bytes);
}

fn main() {
    let catalog = load_catalog_or_unavailable(&default_catalog_path()).expect("catálogo");
    let now = parse_utc_micros(catalog.updated_at.as_deref().expect("updated_at")).expect("data");
    let runs: usize = std::env::var("BENCH_RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(30);
    let headers = {
        let mut map = axum::http::HeaderMap::new();
        map.insert("content-type", "application/json".parse().expect("header"));
        map
    };
    let body = br#"{"budget_cents":300000,"currency":"BRL"}"#;

    println!("-- resultado por orçamento (busca com o limite padrão)");
    for budget in [100_000_u128, 300_000, 500_000, 1_000_000] {
        let found = search_at(
            &catalog,
            &MountRequest::new(budget),
            DEFAULT_MAX_COMBOS,
            now,
        )
        .expect("ok");
        let recommended = found
            .candidates
            .iter()
            .filter(|candidate| {
                candidate.recommendation_status == RecommendationStatus::Recommended
            })
            .count();
        let cpus: std::collections::BTreeSet<&str> = found
            .candidates
            .iter()
            .map(|candidate| candidate.selection.cpu.id.as_str())
            .collect();
        println!(
            "   R$ {:>6}: geradas={} recomendadas={} CPUs={} limite={}",
            budget / 100,
            found.candidates.len(),
            recommended,
            cpus.len(),
            found.limit_reached
        );
    }

    println!("-- fim a fim, sem HTTP");
    for (label, budget_body) in [
        ("recommend R$3000 (com recomendadas)", &body[..]),
        (
            "recommend R$1000 (com explicação)",
            &br#"{"budget_cents":100000}"#[..],
        ),
        ("recommend R$5000", &br#"{"budget_cents":500000}"#[..]),
        ("recommend R$10000", &br#"{"budget_cents":1000000}"#[..]),
    ] {
        let (request, pagination) = validate_recommend("", &headers, budget_body).expect("válido");
        phase(label, runs, || {
            recommend_at(&catalog, &request, &pagination, now).expect("ok")
        });
    }

    println!("-- fases");
    phase("validação da requisição", 2000, || {
        validate_recommend("", &headers, body)
    });
    let request = MountRequest::new(300_000);
    phase("search_at (busca + ranking)", runs, || {
        search_at(&catalog, &request, DEFAULT_MAX_COMBOS, now).expect("ok")
    });
    phase("generate_at (materializa tudo)", (runs / 3).max(3), || {
        generate_at(&catalog, &request, DEFAULT_MAX_COMBOS, now).expect("ok")
    });
    let result = generate_at(&catalog, &request, DEFAULT_MAX_COMBOS, now).expect("ok");
    println!(
        "   configs={} rejeições={} limite={}",
        result.configs.len(),
        result.rejected.len(),
        result.limit_reached
    );
    let found = search_at(&catalog, &request, DEFAULT_MAX_COMBOS, now).expect("ok");
    println!(
        "   tamanho de Candidate: {} bytes",
        std::mem::size_of_val(&found.candidates[0])
    );
    let mut shuffled = found.candidates.clone();
    shuffled.reverse();
    let mut sort_samples = Vec::new();
    for _ in 0..(runs / 3).max(3) {
        let mut copy = shuffled.clone();
        let started = Instant::now();
        copy.sort_unstable_by(|a, b| a.key.cmp(&b.key).then_with(|| a.id.cmp(&b.id)));
        sort_samples.push(started.elapsed().as_secs_f64() * 1e3);
    }
    report("ordenação dos candidatos", sort_samples, 0, 0);
    let mut reversed = result.configs.clone();
    reversed.reverse();
    phase("clone de 50 mil configs", (runs / 3).max(3), || {
        result.configs.clone()
    });
    phase("ranking (de lista invertida)", (runs / 3).max(3), || {
        let mut copy = reversed.clone();
        let started = Instant::now();
        rank_configs(&mut copy);
        let elapsed = started.elapsed();
        std::mem::forget(copy); // o drop é medido à parte
        elapsed
    });
    phase("review_reasons de todas", (runs / 3).max(3), || {
        result
            .configs
            .iter()
            .map(|config| review_reasons(config).len())
            .sum::<usize>()
    });
    let mut pending: Vec<_> = (0..(runs / 3).max(3))
        .map(|_| result.configs.clone())
        .collect();
    phase("drop de 50 mil configs", pending.len(), || {
        drop(pending.pop())
    });

    let cpu = catalog
        .components_of_type(ComponentType::Cpu)
        .next()
        .expect("cpu");
    let board = catalog
        .components_of_type(ComponentType::Motherboard)
        .next()
        .expect("mb");
    let ram = catalog
        .components_of_type(ComponentType::Ram)
        .next()
        .expect("ram");
    let storage = catalog
        .components_of_type(ComponentType::Storage)
        .next()
        .expect("ssd");
    let gpu = catalog
        .components_of_type(ComponentType::Gpu)
        .next()
        .expect("gpu");
    let cooler = catalog
        .components_of_type(ComponentType::Cooler)
        .next()
        .expect("cooler");
    let case = catalog
        .components_of_type(ComponentType::Case)
        .next()
        .expect("case");
    let psu = catalog
        .components_of_type(ComponentType::Psu)
        .next()
        .expect("psu");
    println!("-- regras, 50 mil chamadas");
    phase("check_ram", 5, || {
        (0..50_000)
            .map(|_| black_box(check_ram(Some(board), &[ram])).code.len())
            .sum::<usize>()
    });
    phase("check_cooler", 5, || {
        (0..50_000)
            .map(|_| black_box(check_cooler(Some(cpu), Some(cooler))).code.len())
            .sum::<usize>()
    });
    phase("check_case", 5, || {
        (0..50_000)
            .map(|_| black_box(check_case(Some(board), Some(case))).code.len())
            .sum::<usize>()
    });
    let powered = [cpu, board, ram, storage, gpu, cooler, case];
    phase("evaluate_psu_adequacy", 5, || {
        (0..50_000)
            .map(|_| {
                black_box(evaluate_psu_adequacy(Some(psu), &powered))
                    .code
                    .len()
            })
            .sum::<usize>()
    });
    println!(
        "pico de memória viva: {:.1} MB",
        PEAK.load(Relaxed) as f64 / 1e6
    );
}
