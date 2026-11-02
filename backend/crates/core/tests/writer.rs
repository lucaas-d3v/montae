//! O escritor do catálogo reproduz o formato de `data/catalog.json`, para que exportar do banco gere o
//! mesmo arquivo versionado.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use montae_core::catalog::Catalog;
use montae_core::catalog::loader::load_catalog_or_unavailable;
use montae_core::catalog::writer::to_canonical_json;
use serde_json::json;

fn real_catalog_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../data/catalog.json")
}

static NEXT: AtomicU64 = AtomicU64::new(0);

fn load_text(text: &str) -> Catalog {
    let dir = std::env::temp_dir().join(format!(
        "montae-writer-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("catalog.json");
    std::fs::write(&path, text).unwrap();
    let catalog = load_catalog_or_unavailable(&path).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    catalog
}

fn assert_same_catalog(left: &Catalog, right: &Catalog) {
    assert_eq!(left.format_version, right.format_version);
    assert_eq!(left.updated_at, right.updated_at);
    assert_eq!(left.components, right.components);
    assert_eq!(left.prices, right.prices);
}

#[test]
fn the_real_catalog_is_written_back_byte_for_byte() {
    let text = std::fs::read_to_string(real_catalog_path()).unwrap();
    let catalog = load_catalog_or_unavailable(&real_catalog_path()).unwrap();
    assert_eq!(to_canonical_json(&catalog), text);
}

#[test]
fn every_optional_field_survives_writing_and_loading_again() {
    let source = json!({
        "format_version": 1,
        "updated_at": "2026-11-01T13:52:45+00:00",
        "components": [
            {
                "id": "gpu-a",
                "component_type": "gpu",
                "name": "GPU \"A\" — 8 GB\nlinha 2",
                "specs": {"z_ultimo": "1", "a_primeiro": "2", "vazio": ""},
                "spec_conflicts": ["título diverge", "ficha diverge"],
                "image_url": "/img/products/gpu-a.jpg",
                "image_source_url": "https://loja.example/gpu-a",
                "image_verified_at": "2026-10-27"
            },
            {"id": "cpu-b", "component_type": "cpu", "name": "CPU B", "platform": "amd_am5"}
        ],
        "prices": [
            {
                "component_id": "gpu-a",
                "store": "Loja",
                "price_cents": 123_456,
                "currency": "USD",
                "url": "https://loja.example/gpu-a",
                "affiliate_url": "https://afiliado.example/gpu-a",
                "in_stock": false,
                "shipping_available": true,
                "shipping_note": "frete grátis acima de R$ 100",
                "observed_at": "2026-10-31T23:59:59.123456-03:00",
                "origin": "manual",
                "source": "página do produto",
                "note": "nota"
            },
            {
                "component_id": "cpu-b",
                "store": "Outra loja",
                "price_cents": 1,
                "currency": "BRL",
                "observed_at": "2026-11-01T00:00:00Z",
                "source": "página"
            }
        ]
    });
    let original = load_text(&source.to_string());
    let written = to_canonical_json(&original);
    assert_same_catalog(&original, &load_text(&written));
    // Escrever de novo o que foi lido não muda nada.
    assert_eq!(to_canonical_json(&load_text(&written)), written);
}
