-- Fila de coleta do worker (M4; RF-74 a RF-80, PT-02). Só acrescenta.
--
-- A fila é a própria tabela `stores`: `next_attempt_at` diz quando a loja vence, o lease diz quem a está
-- processando. As regras ficam em `montae_core::lifecycle::schedule` e `store`; aqui ficam o estado e as
-- garantias que valem para qualquer processo.

-- 1. Origens oficiais (RF-32, RF-34). A importação manual continua gravando só 'manual'.
ALTER TABLE offers DROP CONSTRAINT offers_origin_known;
ALTER TABLE offers ADD CONSTRAINT offers_origin_known CHECK (origin IN ('manual', 'api', 'feed'));

-- Identificador da oferta na fonte (SKU, id do anúncio no feed), único na loja.
ALTER TABLE offers ADD COLUMN external_id TEXT CONSTRAINT offers_external_id_present CHECK (btrim(external_id) <> '');
ALTER TABLE offers ADD CONSTRAINT offers_external_identity UNIQUE (store_id, external_id);

-- 2. Lojas: adaptador que as coleta (NULL: sem coleta automática), última tentativa e sequência de
-- tentativas que bateram no limite estendido (RF-78).
ALTER TABLE stores
    ADD COLUMN adapter TEXT CONSTRAINT stores_adapter_format CHECK (adapter ~ '^[a-z0-9][a-z0-9_-]{0,63}$'),
    ADD COLUMN last_attempt_at TIMESTAMPTZ,
    ADD COLUMN last_attempt_outcome TEXT CONSTRAINT stores_last_outcome_known
        CHECK (last_attempt_outcome IN ('success', 'failure', 'timeout', 'interrupted')),
    ADD COLUMN last_attempt_duration_ms BIGINT CONSTRAINT stores_last_duration_valid CHECK (last_attempt_duration_ms >= 0),
    ADD COLUMN long_attempt_streak INTEGER NOT NULL DEFAULT 0
        CONSTRAINT stores_long_streak_valid CHECK (long_attempt_streak >= 0);
CREATE INDEX stores_due ON stores (next_attempt_at) WHERE adapter IS NOT NULL;

-- Fila e lease mudam a cada tentativa e não fazem parte do catálogo publicado: só nome, situação e
-- revalidação movem a revisão. Antes, qualquer escrita em `stores` a movia.
DROP TRIGGER stores_revision_update ON stores;
CREATE FUNCTION montae_bump_catalog_revision_row() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    UPDATE catalog_info SET revision = revision + 1;
    RETURN NULL;
END;
$$;
CREATE TRIGGER stores_revision_update AFTER UPDATE OF name, status, revalidation_cutoff ON stores FOR EACH ROW
    WHEN ((OLD.name, OLD.status, OLD.revalidation_cutoff) IS DISTINCT FROM (NEW.name, NEW.status, NEW.revalidation_cutoff))
    EXECUTE FUNCTION montae_bump_catalog_revision_row();

-- 3. Tentativas (RF-79): quem coletou, com que lease, até quando podia durar, o que aconteceu com as ofertas
-- e quando a loja volta.
ALTER TABLE store_attempts
    ADD COLUMN worker_id TEXT,
    ADD COLUMN lease_token UUID,
    ADD COLUMN deadline_at TIMESTAMPTZ,
    ADD COLUMN offers_verified INTEGER CONSTRAINT store_attempts_verified_valid CHECK (offers_verified >= 0),
    ADD COLUMN offers_rejected INTEGER CONSTRAINT store_attempts_rejected_valid CHECK (offers_rejected >= 0),
    ADD COLUMN offers_suspected INTEGER CONSTRAINT store_attempts_suspected_valid CHECK (offers_suspected >= 0),
    ADD COLUMN offers_reactivated INTEGER CONSTRAINT store_attempts_reactivated_valid CHECK (offers_reactivated >= 0),
    ADD COLUMN offers_not_found INTEGER CONSTRAINT store_attempts_not_found_valid CHECK (offers_not_found >= 0),
    ADD COLUMN offers_unmatched INTEGER CONSTRAINT store_attempts_unmatched_valid CHECK (offers_unmatched >= 0),
    ADD COLUMN next_attempt_at TIMESTAMPTZ;
-- Uma loja nunca tem duas tentativas em andamento, venha de onde vier a segunda.
CREATE UNIQUE INDEX store_attempts_one_running ON store_attempts (store_id) WHERE outcome = 'running';

-- 4. Itens que não viraram observação: recusados, sumidos da fonte ou sem oferta correspondente. Guarda o
-- valor como veio, para auditar a fonte e o limiar de preço suspeito.
CREATE TABLE collection_issues (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    attempt_id BIGINT NOT NULL REFERENCES store_attempts (id),
    store_id BIGINT NOT NULL REFERENCES stores (id),
    offer_id BIGINT REFERENCES offers (id),
    external_ref TEXT,
    kind TEXT NOT NULL CONSTRAINT collection_issues_kind_known CHECK (kind IN ('rejected', 'not_found', 'unmatched')),
    reason TEXT NOT NULL CONSTRAINT collection_issues_reason_present CHECK (btrim(reason) <> ''),
    detail TEXT,
    price_cents BIGINT,
    currency TEXT,
    observed_at TIMESTAMPTZ,
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX collection_issues_attempt ON collection_issues (attempt_id);
CREATE INDEX collection_issues_offer ON collection_issues (offer_id, recorded_at) WHERE offer_id IS NOT NULL;

-- 5. Preço aceito no momento da suspeita, para medir falsos positivos do limiar provisório de C-05: uma
-- suspeita confirmada depois era uma mudança real.
ALTER TABLE offer_events ADD COLUMN reference_price_cents BIGINT
    CONSTRAINT offer_events_reference_positive CHECK (reference_price_cents > 0);
CREATE FUNCTION montae_suspect_reference() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.kind = 'suspected' AND NEW.reference_price_cents IS NULL THEN
        SELECT price_cents INTO NEW.reference_price_cents FROM offers WHERE id = NEW.offer_id;
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER offer_events_suspect_reference BEFORE INSERT ON offer_events FOR EACH ROW
    EXECUTE FUNCTION montae_suspect_reference();

-- 6. Situação do worker, para saber se ele está vivo, o que está fazendo e quando volta (PT-10).
CREATE TABLE worker_status (
    singleton BOOLEAN PRIMARY KEY DEFAULT TRUE CONSTRAINT worker_status_single_row CHECK (singleton),
    worker_id TEXT NOT NULL,
    state TEXT NOT NULL CONSTRAINT worker_status_state_known CHECK (state IN ('collecting', 'idle', 'stopped')),
    started_at TIMESTAMPTZ NOT NULL,
    heartbeat_at TIMESTAMPTZ NOT NULL,
    current_store_id BIGINT REFERENCES stores (id),
    current_attempt_id BIGINT REFERENCES store_attempts (id),
    last_cycle_started_at TIMESTAMPTZ,
    last_cycle_finished_at TIMESTAMPTZ,
    next_wakeup_at TIMESTAMPTZ
);
