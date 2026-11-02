-- Esquema inicial do catálogo do Montaê (M2; RF-72).
--
-- Dinheiro em centavos inteiros (BIGINT), tempo em TIMESTAMPTZ e estados em TEXT com CHECK, mais fáceis de
-- evoluir que ENUM. NULL significa desconhecido, nunca zero nem "presumido" (PT-05).
--
-- Até M3, a API continua lendo data/catalog.json; estas tabelas recebem o catálogo por `montae-db
-- import-catalog`. As tabelas de histórico e de fila só ganham escrita nas fases seguintes (M4 a M6).

-- Metadados do catálogo publicado: uma linha só.
CREATE TABLE catalog_info (
    singleton BOOLEAN PRIMARY KEY DEFAULT TRUE CONSTRAINT catalog_info_single_row CHECK (singleton),
    format_version INTEGER NOT NULL CONSTRAINT catalog_info_format_known CHECK (format_version = 1),
    updated_at TIMESTAMPTZ NOT NULL
);

-- Componentes. Um componente que sai do catálogo vira `discontinued` e continua consultável (RF-22);
-- nunca é apagado pela importação. A posição reproduz a ordem do arquivo, da qual o motor ainda depende.
CREATE TABLE components (
    id TEXT PRIMARY KEY CONSTRAINT components_id_present CHECK (btrim(id) <> ''),
    status TEXT NOT NULL DEFAULT 'active'
        CONSTRAINT components_status_known CHECK (status IN ('active', 'discontinued')),
    catalog_position INTEGER CONSTRAINT components_position_valid CHECK (catalog_position >= 0),
    component_type TEXT NOT NULL CONSTRAINT components_type_known CHECK (
        component_type IN ('cpu', 'motherboard', 'ram', 'storage', 'gpu', 'psu', 'cooler', 'case', 'other')
    ),
    name TEXT NOT NULL CONSTRAINT components_name_present CHECK (btrim(name) <> ''),
    brand TEXT CONSTRAINT components_brand_present CHECK (btrim(brand) <> ''),
    platform TEXT NOT NULL CONSTRAINT components_platform_known CHECK (
        platform IN ('amd_am4', 'amd_am5', 'intel_lga1700', 'intel_lga1851', 'intel_x99', 'intel_xeon_lga2011_3', 'unknown')
    ),
    socket TEXT CONSTRAINT components_socket_present CHECK (btrim(socket) <> ''),
    notes TEXT CONSTRAINT components_notes_present CHECK (btrim(notes) <> ''),
    image_url TEXT CONSTRAINT components_image_url_present CHECK (btrim(image_url) <> ''),
    image_source_url TEXT CONSTRAINT components_image_source_http CHECK (image_source_url ~ '^https?://[^/]'),
    image_verified_at DATE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    discontinued_at TIMESTAMPTZ,
    CONSTRAINT components_position_when_active CHECK ((status = 'active') = (catalog_position IS NOT NULL)),
    CONSTRAINT components_discontinued_at_when_discontinued CHECK (
        (status = 'discontinued') = (discontinued_at IS NOT NULL)
    ),
    -- Adiado até o fim da transação: reordenar o catálogo troca posições entre linhas.
    CONSTRAINT components_position_unique UNIQUE (catalog_position) DEFERRABLE INITIALLY DEFERRED
);

-- Especificações em linhas, na ordem do arquivo: a ordem aparece nas respostas da API e JSONB não a
-- preserva. Uma linha por campo também comporta a proveniência por campo prevista para M11 (C-07).
CREATE TABLE component_specs (
    component_id TEXT NOT NULL REFERENCES components (id) ON DELETE CASCADE,
    position INTEGER NOT NULL CONSTRAINT component_specs_position_valid CHECK (position >= 0),
    key TEXT NOT NULL CONSTRAINT component_specs_key_present CHECK (btrim(key) <> ''),
    value TEXT NOT NULL,
    PRIMARY KEY (component_id, key),
    CONSTRAINT component_specs_position_unique UNIQUE (component_id, position) DEFERRABLE INITIALLY DEFERRED
);

CREATE TABLE component_spec_conflicts (
    component_id TEXT NOT NULL REFERENCES components (id) ON DELETE CASCADE,
    position INTEGER NOT NULL CONSTRAINT component_spec_conflicts_position_valid CHECK (position >= 0),
    description TEXT NOT NULL CONSTRAINT component_spec_conflicts_present CHECK (btrim(description) <> ''),
    PRIMARY KEY (component_id, position)
);

-- Lojas. As colunas de fila guardam o estado do worker entre reinicializações (PT-02); nenhuma rotina as usa
-- antes de M4.
CREATE TABLE stores (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name TEXT NOT NULL UNIQUE CONSTRAINT stores_name_present CHECK (btrim(name) <> ''),
    status TEXT NOT NULL DEFAULT 'active'
        CONSTRAINT stores_status_known CHECK (status IN ('active', 'degraded', 'suspended', 'recovering')),
    consecutive_failures INTEGER NOT NULL DEFAULT 0
        CONSTRAINT stores_failures_valid CHECK (consecutive_failures >= 0),
    next_attempt_at TIMESTAMPTZ,
    lease_token UUID,
    lease_until TIMESTAMPTZ,
    last_success_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT stores_lease_complete CHECK ((lease_token IS NULL) = (lease_until IS NULL))
);

-- Uma tentativa de coleta por loja (RF-79). Sem escrita antes de M4.
CREATE TABLE store_attempts (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    store_id BIGINT NOT NULL REFERENCES stores (id),
    started_at TIMESTAMPTZ NOT NULL,
    finished_at TIMESTAMPTZ,
    outcome TEXT NOT NULL DEFAULT 'running' CONSTRAINT store_attempts_outcome_known CHECK (
        outcome IN ('running', 'success', 'failure', 'timeout', 'interrupted')
    ),
    offers_read INTEGER CONSTRAINT store_attempts_read_valid CHECK (offers_read >= 0),
    offers_updated INTEGER CONSTRAINT store_attempts_updated_valid CHECK (offers_updated >= 0),
    error_kind TEXT,
    error_detail TEXT,
    CONSTRAINT store_attempts_finished_after_start CHECK (finished_at >= started_at),
    CONSTRAINT store_attempts_finished_when_done CHECK ((outcome = 'running') = (finished_at IS NULL))
);
CREATE INDEX store_attempts_store_started ON store_attempts (store_id, started_at DESC);

-- Estado atual de cada oferta. `in_stock`, `shipping_available` e `origin` nulos são desconhecidos (RF-03,
-- RF-33). Uma oferta é identificada por componente, loja e URL.
CREATE TABLE offers (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    catalog_position INTEGER NOT NULL CONSTRAINT offers_position_valid CHECK (catalog_position >= 0),
    component_id TEXT NOT NULL REFERENCES components (id),
    store_id BIGINT NOT NULL REFERENCES stores (id),
    price_cents BIGINT NOT NULL CONSTRAINT offers_price_positive CHECK (price_cents > 0),
    currency TEXT NOT NULL CONSTRAINT offers_currency_known CHECK (currency IN ('BRL', 'USD', 'EUR')),
    url TEXT CONSTRAINT offers_url_http CHECK (url ~ '^https?://[^/]'),
    affiliate_url TEXT CONSTRAINT offers_affiliate_url_http CHECK (affiliate_url ~ '^https?://[^/]'),
    in_stock BOOLEAN,
    shipping_available BOOLEAN,
    shipping_note TEXT CONSTRAINT offers_shipping_note_present CHECK (btrim(shipping_note) <> ''),
    observed_at TIMESTAMPTZ NOT NULL,
    -- Só a coleta manual existe hoje (exceção de C-02); fontes oficiais entram com a primeira integração.
    origin TEXT CONSTRAINT offers_origin_known CHECK (origin IN ('manual')),
    source TEXT NOT NULL CONSTRAINT offers_source_present CHECK (btrim(source) <> ''),
    note TEXT CONSTRAINT offers_note_present CHECK (btrim(note) <> ''),
    CONSTRAINT offers_affiliate_distinct CHECK (affiliate_url IS NULL OR affiliate_url IS DISTINCT FROM url),
    CONSTRAINT offers_identity UNIQUE NULLS NOT DISTINCT (component_id, store_id, url),
    CONSTRAINT offers_position_unique UNIQUE (catalog_position) DEFERRABLE INITIALLY DEFERRED
);
CREATE INDEX offers_component ON offers (component_id);

-- Histórico, só acrescentado e nunca apagado em cascata (RF-21). Quem grava é M6: eventos de preço e de
-- disponibilidade (RF-29, RF-30) e o primeiro e o último preço de cada dia civil de São Paulo (RF-27, RF-28).
CREATE TABLE offer_events (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    offer_id BIGINT NOT NULL REFERENCES offers (id) ON DELETE RESTRICT,
    kind TEXT NOT NULL CONSTRAINT offer_events_kind_known CHECK (
        kind IN ('price_changed', 'became_unavailable', 'became_available', 'suspected', 'suspended', 'reactivated')
    ),
    price_cents BIGINT CONSTRAINT offer_events_price_positive CHECK (price_cents > 0),
    occurred_at TIMESTAMPTZ NOT NULL,
    attempt_id BIGINT REFERENCES store_attempts (id),
    CONSTRAINT offer_events_price_when_changed CHECK (kind <> 'price_changed' OR price_cents IS NOT NULL)
);
CREATE INDEX offer_events_offer_time ON offer_events (offer_id, occurred_at);

CREATE TABLE price_points (
    offer_id BIGINT NOT NULL REFERENCES offers (id) ON DELETE RESTRICT,
    day DATE NOT NULL,
    first_price_cents BIGINT NOT NULL CONSTRAINT price_points_first_positive CHECK (first_price_cents > 0),
    first_at TIMESTAMPTZ NOT NULL,
    last_price_cents BIGINT NOT NULL CONSTRAINT price_points_last_positive CHECK (last_price_cents > 0),
    last_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (offer_id, day),
    CONSTRAINT price_points_order CHECK (last_at >= first_at)
);
