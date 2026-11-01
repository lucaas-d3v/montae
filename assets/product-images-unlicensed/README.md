# Fotos de produto sem autorização de redistribuição comprovada

Estas fotos vieram de páginas de lojas (KaBuM!, Amazon Brasil e outras). `IMAGENS_ORIGENS.md` registra a
origem de cada uma e que a permissão de redistribuição **não foi evidenciada**.

Por isso elas saíram de `frontend/public/` e não entram no build do frontend. A interface usa os SVGs de
fallback por categoria em `frontend/public/img/products/`, e os metadados de origem do catálogo
(`image_url`, `image_source_url`, `image_verified_at`) continuam intactos.

Para reativar uma foto, comprove a autorização, registre em `IMAGENS_ORIGENS.md`, mova o arquivo de volta
para `frontend/public/img/products/` e ajuste `frontend/src/features/catalog/ComponentImage.tsx`.
Pendência B6 em `docs/BACKLOG.md`.
