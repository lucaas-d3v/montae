//! Ida e volta `catalog.json → banco → catalog.json` (M2): a semântica se preserva, importar de novo não
//! muda nada, e o que sai do arquivo nunca é apagado do banco por engano.

use std::path::{Path, PathBuf};

use montae_core::catalog::loader::load_catalog_or_unavailable;
use montae_core::catalog::writer::to_canonical_json;
use montae_core::catalog::{Catalog, CatalogParts};
use montae_core::domain::component::Component;
use montae_core::domain::enums::{ComponentType, Currency, OfferOrigin, Platform};
use montae_core::domain::price::PriceRecord;
use montae_db::MIGRATOR;
use montae_db::export::export_catalog;
use montae_db::import::{ImportReport, import_catalog};
use sqlx::PgPool;

fn real_catalog_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data/catalog.json")
}

fn real_catalog() -> Catalog {
    load_catalog_or_unavailable(&real_catalog_path()).unwrap()
}

fn rebuild(catalog: &Catalog, components: Vec<Component>, prices: Vec<PriceRecord>) -> Catalog {
    Catalog::new(CatalogParts {
        components,
        prices,
        format_version: catalog.format_version,
        updated_at: catalog.updated_at.clone(),
        ..CatalogParts::default()
    })
    .unwrap()
}

/// Todos os campos públicos do preço, com o instante no lugar do texto da data: o banco guarda o instante e
/// devolve a data em UTC.
fn price_semantics(price: &PriceRecord) -> impl PartialEq + std::fmt::Debug + use<> {
    (
        (
            price.component_id.clone(),
            price.store.clone(),
            price.price_cents,
            price.currency,
            price.url.clone(),
            price.affiliate_url.clone(),
        ),
        (
            price.in_stock,
            price.shipping_available,
            price.shipping_note.clone(),
            price.observed_utc_micros(),
            price.origin,
            price.source.clone(),
            price.note.clone(),
        ),
    )
}

fn assert_same_semantics(left: &Catalog, right: &Catalog) {
    assert_eq!(left.state, right.state);
    assert_eq!(left.format_version, right.format_version);
    let instant = |catalog: &Catalog| -> Option<i64> {
        montae_core::domain::price::parse_utc_micros(catalog.updated_at.as_deref().unwrap())
    };
    assert_eq!(instant(left), instant(right));
    assert_eq!(left.components, right.components);
    let semantics = |catalog: &Catalog| {
        catalog
            .prices
            .iter()
            .map(price_semantics)
            .collect::<Vec<_>>()
    };
    assert_eq!(semantics(left), semantics(right));
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn the_real_catalog_comes_back_byte_for_byte(pool: PgPool) {
    let text = std::fs::read_to_string(real_catalog_path()).unwrap();
    let report = import_catalog(&pool, &real_catalog()).await.unwrap();
    assert_eq!(report.components_inserted, 163);
    assert_eq!(report.offers_inserted, 37);
    assert_eq!(report.stores_created, 2);
    let exported = export_catalog(&pool).await.unwrap();
    assert_eq!(to_canonical_json(&exported), text);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn importing_twice_changes_nothing(pool: PgPool) {
    let catalog = real_catalog();
    import_catalog(&pool, &catalog).await.unwrap();
    let before = table_digest(&pool).await;
    let report = import_catalog(&pool, &catalog).await.unwrap();
    assert_eq!(
        report,
        ImportReport {
            components_unchanged: 163,
            offers_unchanged: 37,
            ..ImportReport::default()
        }
    );
    assert_eq!(table_digest(&pool).await, before);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn reordering_the_file_reorders_the_catalog(pool: PgPool) {
    let catalog = real_catalog();
    import_catalog(&pool, &catalog).await.unwrap();
    let mut components = catalog.components.clone();
    components.reverse();
    let mut prices = catalog.prices.clone();
    prices.reverse();
    let reversed = rebuild(&catalog, components, prices);

    let report = import_catalog(&pool, &reversed).await.unwrap();
    assert_eq!(
        report.components_inserted + report.components_discontinued,
        0
    );
    let exported = export_catalog(&pool).await.unwrap();
    assert_eq!(to_canonical_json(&exported), to_canonical_json(&reversed));
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn a_component_left_out_is_discontinued_never_deleted(pool: PgPool) {
    let catalog = real_catalog();
    import_catalog(&pool, &catalog).await.unwrap();
    let gone = "cpu-intel-xeon-e5-2650-v4";
    let components: Vec<Component> = catalog
        .components
        .iter()
        .filter(|component| component.id != gone)
        .cloned()
        .collect();
    let prices: Vec<PriceRecord> = catalog
        .prices
        .iter()
        .filter(|price| price.component_id != gone)
        .cloned()
        .collect();
    let smaller = rebuild(&catalog, components, prices);

    let report = import_catalog(&pool, &smaller).await.unwrap();
    assert_eq!(report.components_discontinued, 1);
    assert_eq!(report.offers_removed, 1);
    let (status, position): (String, Option<i32>) =
        sqlx::query_as("SELECT status, catalog_position FROM components WHERE id = $1")
            .bind(gone)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!((status.as_str(), position), ("discontinued", None));
    assert_same_semantics(&export_catalog(&pool).await.unwrap(), &smaller);

    // Voltar ao arquivo reativa o mesmo componente e a mesma oferta.
    let report = import_catalog(&pool, &catalog).await.unwrap();
    assert_eq!(report.components_updated, 163);
    assert_eq!(report.offers_restored, 1);
    assert_same_semantics(&export_catalog(&pool).await.unwrap(), &catalog);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn an_offer_that_leaves_the_file_is_removed_and_keeps_its_history(pool: PgPool) {
    let catalog = real_catalog();
    import_catalog(&pool, &catalog).await.unwrap();
    let first = &catalog.prices[0];
    let history_before: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM price_points p JOIN offers o ON o.id = p.offer_id \
                            WHERE o.component_id = $1",
    )
    .bind(&first.component_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(history_before, 1);

    let without = rebuild(
        &catalog,
        catalog.components.clone(),
        catalog.prices[1..].to_vec(),
    );
    let report = import_catalog(&pool, &without).await.unwrap();
    assert_eq!(report.offers_removed, 1);
    // A oferta continua no banco, fora do catálogo publicado, com o histórico e um evento de saída.
    let (removed_at, position): (Option<time::OffsetDateTime>, Option<i32>) =
        sqlx::query_as("SELECT removed_at, catalog_position FROM offers WHERE component_id = $1")
            .bind(&first.component_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(removed_at.is_some());
    assert_eq!(position, None);
    let kinds: Vec<String> = sqlx::query_scalar(
        "SELECT e.kind FROM offer_events e JOIN offers o ON o.id = e.offer_id WHERE o.component_id = $1",
    )
    .bind(&first.component_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(kinds, ["removed"]);
    assert_same_semantics(&export_catalog(&pool).await.unwrap(), &without);

    // Voltar ao arquivo traz a mesma oferta de volta, sem apagar nada.
    let report = import_catalog(&pool, &catalog).await.unwrap();
    assert_eq!(report.offers_restored, 1);
    assert_eq!(
        to_canonical_json(&export_catalog(&pool).await.unwrap()),
        to_canonical_json(&catalog)
    );
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn only_a_loaded_catalog_is_imported(pool: PgPool) {
    import_catalog(&pool, &real_catalog()).await.unwrap();
    let before = table_digest(&pool).await;
    for empty in [Catalog::empty(None), Catalog::unavailable("sem arquivo")] {
        let error = import_catalog(&pool, &empty).await.unwrap_err();
        assert!(error.to_string().contains("catálogo"), "{error}");
    }
    assert_eq!(table_digest(&pool).await, before);
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn changing_only_the_specs_counts_as_an_update(pool: PgPool) {
    let catalog = real_catalog();
    import_catalog(&pool, &catalog).await.unwrap();
    let mut components = catalog.components.clone();
    let mut specs: Vec<(String, String)> = components[0]
        .specs
        .iter()
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect();
    specs.reverse();
    components[0].specs = specs.into_iter().collect();
    let changed = rebuild(&catalog, components, catalog.prices.clone());

    let report = import_catalog(&pool, &changed).await.unwrap();
    assert_eq!(report.components_updated, 1);
    assert_eq!(report.components_unchanged, 162);
    assert_eq!(
        export_catalog(&pool).await.unwrap().components,
        changed.components
    );
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn migrations_rerun_on_a_populated_database_keep_the_data(pool: PgPool) {
    let text = std::fs::read_to_string(real_catalog_path()).unwrap();
    import_catalog(&pool, &real_catalog()).await.unwrap();
    MIGRATOR.run(&pool).await.unwrap();
    assert_eq!(
        to_canonical_json(&export_catalog(&pool).await.unwrap()),
        text
    );
}

#[sqlx::test(migrator = "MIGRATOR")]
async fn generated_catalogs_keep_their_meaning(pool: PgPool) {
    for seed in 1..=40 {
        let catalog = generated_catalog(seed);
        import_catalog(&pool, &catalog).await.unwrap();
        let exported = export_catalog(&pool).await.unwrap();
        assert_same_semantics(&exported, &catalog);
        // O que o banco devolve já está em UTC: escrever, importar e exportar de novo é estável.
        import_catalog(&pool, &exported).await.unwrap();
        assert_eq!(
            to_canonical_json(&export_catalog(&pool).await.unwrap()),
            to_canonical_json(&exported),
            "semente {seed}"
        );
    }
}

/// Resumo do conteúdo de cada tabela do catálogo, incluindo os carimbos de atualização.
async fn table_digest(pool: &PgPool) -> Vec<String> {
    let mut digest = Vec::new();
    for table in [
        "catalog_info",
        "components",
        "component_specs",
        "component_spec_conflicts",
        "stores",
        "offers",
        "offer_events",
        "price_points",
    ] {
        // Nomes de tabela fixos, desta lista: nada vem de fora do teste.
        let rows: Option<String> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT string_agg(t::text, '\n' ORDER BY t::text) FROM {table} t"
        )))
        .fetch_one(pool)
        .await
        .unwrap();
        digest.push(format!("{table}: {}", rows.unwrap_or_default()));
    }
    digest
}

// ---- Catálogos gerados: campos opcionais, fusos, frações de segundo e várias ofertas por componente.

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }

    fn pick<'a>(&mut self, options: &[&'a str]) -> &'a str {
        options[self.below(options.len() as u64) as usize]
    }
}

fn maybe(rng: &mut Rng, value: &str) -> Option<String> {
    rng.chance(60).then(|| value.to_owned())
}

fn generated_catalog(seed: u64) -> Catalog {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let types = [
        ComponentType::Cpu,
        ComponentType::Motherboard,
        ComponentType::Ram,
        ComponentType::Storage,
        ComponentType::Gpu,
        ComponentType::Psu,
        ComponentType::Cooler,
        ComponentType::Case,
    ];
    let stores = ["KaBuM!", "Amazon Brasil", "Loja \"Teste\" Ç"];
    let offsets = ["Z", "+00:00", "-03:00", "+05:30"];
    let mut components = Vec::new();
    let mut prices = Vec::new();
    for index in 0..1 + rng.below(12) {
        let id = format!("peça-{seed}-{index}");
        let mut component = Component::new(
            &id,
            types[rng.below(8) as usize],
            format!("Peça {index} — “ótima”"),
        );
        component.brand = maybe(&mut rng, "Marca");
        component.platform = if rng.chance(50) {
            Platform::AmdAm5
        } else {
            Platform::Unknown
        };
        component.socket = maybe(&mut rng, "AM5");
        component.notes = maybe(&mut rng, "nota\ncom quebra de linha");
        component.image_url = maybe(&mut rng, "/img/products/x.jpg");
        component.image_source_url = maybe(&mut rng, "https://loja.example/x");
        component.image_verified_at = maybe(&mut rng, "2026-10-27");
        let keys = ["z", "a", "m", "tdp_watts", "vazio"];
        let spec_count = rng.below(keys.len() as u64 + 1) as usize;
        component.specs = keys[..spec_count]
            .iter()
            .map(|key| (*key, if *key == "vazio" { "" } else { "valor" }))
            .collect();
        if rng.chance(20) {
            component.spec_conflicts =
                vec!["título diverge".to_owned(), "ficha diverge".to_owned()];
        }
        components.push(component);
        for store in stores {
            if !rng.chance(40) {
                continue;
            }
            let observed = format!(
                "2026-10-{:02}T{:02}:{:02}:{:02}{}{}",
                1 + rng.below(28),
                rng.below(24),
                rng.below(60),
                rng.below(60),
                if rng.chance(30) {
                    format!(".{:06}", rng.below(1_000_000))
                } else {
                    String::new()
                },
                rng.pick(&offsets)
            );
            let currency = if rng.chance(80) {
                Currency::Brl
            } else {
                Currency::Usd
            };
            let mut price = PriceRecord::new(
                &id,
                store,
                1 + rng.below(1_000_000),
                currency,
                observed,
                "página do produto",
            );
            price.url = rng
                .chance(85)
                .then(|| format!("https://loja.example/{seed}/{index}/{}", store.len()));
            price.affiliate_url = rng
                .chance(20)
                .then(|| format!("https://afiliado.example/{seed}/{index}"));
            price.in_stock = match rng.below(3) {
                0 => None,
                1 => Some(false),
                _ => Some(true),
            };
            price.shipping_available = match rng.below(3) {
                0 => None,
                1 => Some(false),
                _ => Some(true),
            };
            price.shipping_note = maybe(&mut rng, "frete calculado pela loja");
            price.origin = rng.chance(70).then_some(OfferOrigin::Manual);
            price.note = maybe(&mut rng, "vendedor no marketplace: X.");
            prices.push(price);
        }
    }
    Catalog::new(CatalogParts {
        components,
        prices,
        format_version: Some(1),
        // A data do catálogo é a verificação mais recente e não volta no tempo: cresce com a semente.
        updated_at: Some(format!(
            "2026-11-01T{:02}:{:02}:00-03:00",
            seed / 60,
            seed % 60
        )),
        ..CatalogParts::default()
    })
    .unwrap()
}
