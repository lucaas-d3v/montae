-- Ciclo de vida das ofertas, histórico de preços e publicação pelo banco (M3, com a base de M5 e M6).
--
-- Só acrescenta: nenhuma coluna existente perde dado, e o binário anterior continua lendo as tabelas. As
-- regras de transição ficam em `montae_core::lifecycle`; o banco guarda o resultado e recusa o que nunca
-- pode acontecer, qualquer que seja o código que grave: moeda trocada, histórico apagado ou reescrito.

-- 1. Ofertas -----------------------------------------------------------------------------------------------

-- `observed_at` continua sendo a última verificação ACEITA: é a data mostrada e a base da validade (RF-02,
-- RF-08). `last_checked_at` é a última observação aplicada, aceita ou suspeita: uma observação igual ou
-- mais antiga não muda nada, e por isso repetir uma gravação é seguro.
ALTER TABLE offers ADD COLUMN last_checked_at TIMESTAMPTZ;
UPDATE offers SET last_checked_at = observed_at;
ALTER TABLE offers ALTER COLUMN last_checked_at SET NOT NULL;
ALTER TABLE offers ADD CONSTRAINT offers_checked_after_verified CHECK (last_checked_at >= observed_at);

-- Oferta que sai do catálogo não é apagada: perde a posição e guarda o instante da saída (RF-22). Seu
-- histórico continua consultável.
ALTER TABLE offers ADD COLUMN removed_at TIMESTAMPTZ;
ALTER TABLE offers ALTER COLUMN catalog_position DROP NOT NULL;
ALTER TABLE offers ADD CONSTRAINT offers_position_when_listed
    CHECK ((removed_at IS NULL) = (catalog_position IS NOT NULL));

-- Preço suspeito à espera de confirmação (RF-17, RF-18; limiar provisório de C-05). O preço aceito continua
-- em `price_cents`: o suspeito nunca o substitui sem confirmação.
ALTER TABLE offers
    ADD COLUMN suspect_price_cents BIGINT CONSTRAINT offers_suspect_price_positive CHECK (suspect_price_cents > 0),
    ADD COLUMN suspect_since TIMESTAMPTZ,
    ADD COLUMN suspect_checked_at TIMESTAMPTZ,
    ADD COLUMN suspect_confirmations INTEGER
        CONSTRAINT offers_suspect_confirmations_valid CHECK (suspect_confirmations >= 1);
ALTER TABLE offers ADD CONSTRAINT offers_suspect_complete CHECK (
    num_nulls(suspect_price_cents, suspect_since, suspect_checked_at, suspect_confirmations) IN (0, 4)
);
ALTER TABLE offers ADD CONSTRAINT offers_suspect_order CHECK (suspect_checked_at >= suspect_since);

-- A moeda de uma oferta nunca muda: o histórico dela não pode misturar moedas.
CREATE FUNCTION montae_offer_currency_is_fixed() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'a moeda da oferta % não muda (% para %)', OLD.id, OLD.currency, NEW.currency
        USING ERRCODE = 'check_violation', CONSTRAINT = 'offers_currency_fixed';
END;
$$;
CREATE TRIGGER offers_currency_fixed BEFORE UPDATE OF currency ON offers FOR EACH ROW
    WHEN (OLD.currency IS DISTINCT FROM NEW.currency) EXECUTE FUNCTION montae_offer_currency_is_fixed();

-- 2. Lojas -------------------------------------------------------------------------------------------------

-- `suspended_at`: início da suspensão em vigor (RF-37, RF-81). `revalidation_cutoff`: durante a recuperação,
-- ofertas verificadas até este instante aguardam nova validação (RF-39, RF-40).
ALTER TABLE stores
    ADD COLUMN suspended_at TIMESTAMPTZ,
    ADD COLUMN revalidation_cutoff TIMESTAMPTZ,
    ADD CONSTRAINT stores_suspended_since CHECK ((status = 'suspended') = (suspended_at IS NOT NULL)),
    ADD CONSTRAINT stores_revalidation_when_recovering
        CHECK ((status = 'recovering') = (revalidation_cutoff IS NOT NULL));

-- 3. Histórico ---------------------------------------------------------------------------------------------

-- Novos tipos: disponibilidade que passou a desconhecida, saída e volta ao catálogo.
ALTER TABLE offer_events DROP CONSTRAINT offer_events_kind_known;
ALTER TABLE offer_events ADD CONSTRAINT offer_events_kind_known CHECK (
    kind IN ('price_changed', 'became_unavailable', 'became_available', 'availability_unknown', 'suspected',
             'suspended', 'reactivated', 'removed', 'restored')
);
-- Indisponibilidade e saída são eventos, nunca preço (P-04); suspeita sempre registra o preço suspeito.
ALTER TABLE offer_events ADD CONSTRAINT offer_events_no_price_when_gone
    CHECK (kind NOT IN ('became_unavailable', 'removed') OR price_cents IS NULL);
ALTER TABLE offer_events ADD CONSTRAINT offer_events_price_when_suspected
    CHECK (kind <> 'suspected' OR price_cents IS NOT NULL);
-- O mesmo evento não se repete no mesmo instante: gravar de novo uma observação não duplica o histórico.
-- O índice da restrição também atende as consultas por oferta e período.
ALTER TABLE offer_events ADD CONSTRAINT offer_events_unique UNIQUE (offer_id, occurred_at, kind);
DROP INDEX offer_events_offer_time;

-- O histórico só cresce (RF-21, RF-22, PT-07). Eventos nunca mudam nem saem; de um ponto diário só o
-- último preço do dia pode avançar (RF-28). TRUNCATE também é recusado.
CREATE FUNCTION montae_history_is_append_only() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    RAISE EXCEPTION 'o histórico de preços só recebe acréscimos (%, %)', TG_TABLE_NAME, TG_OP
        USING ERRCODE = 'restrict_violation', CONSTRAINT = 'history_append_only';
END;
$$;
CREATE TRIGGER offer_events_append_only BEFORE UPDATE OR DELETE ON offer_events FOR EACH ROW
    EXECUTE FUNCTION montae_history_is_append_only();
CREATE TRIGGER offer_events_no_truncate BEFORE TRUNCATE ON offer_events FOR EACH STATEMENT
    EXECUTE FUNCTION montae_history_is_append_only();
CREATE TRIGGER price_points_no_delete BEFORE DELETE ON price_points FOR EACH ROW
    EXECUTE FUNCTION montae_history_is_append_only();
CREATE TRIGGER price_points_no_truncate BEFORE TRUNCATE ON price_points FOR EACH STATEMENT
    EXECUTE FUNCTION montae_history_is_append_only();
CREATE TRIGGER price_points_only_last_moves BEFORE UPDATE ON price_points FOR EACH ROW
    WHEN ((OLD.offer_id, OLD.day, OLD.first_price_cents, OLD.first_at)
              IS DISTINCT FROM (NEW.offer_id, NEW.day, NEW.first_price_cents, NEW.first_at)
          OR NEW.last_at < OLD.last_at)
    EXECUTE FUNCTION montae_history_is_append_only();

-- 4. Revisão do catálogo publicado (RF-89, PT-03) ----------------------------------------------------------

-- A API guarda o catálogo em memória e compara este número para saber se precisa recarregar. Toda escrita
-- que muda linhas das tabelas publicadas o incrementa na mesma transação, inclusive SQL manual: quem lê
-- vê o dado novo e a revisão nova juntos, ou nenhum dos dois.
ALTER TABLE catalog_info ADD COLUMN revision BIGINT NOT NULL DEFAULT 1
    CONSTRAINT catalog_info_revision_positive CHECK (revision > 0);

CREATE FUNCTION montae_bump_catalog_revision() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    -- Instrução que não alterou nenhuma linha não muda o catálogo.
    IF EXISTS (SELECT 1 FROM changed_rows) THEN
        UPDATE catalog_info SET revision = revision + 1;
    END IF;
    RETURN NULL;
END;
$$;

-- Uma tabela de transição só vale para um tipo de evento por gatilho: por isso, três gatilhos por tabela.
CREATE TRIGGER components_revision_insert AFTER INSERT ON components
    REFERENCING NEW TABLE AS changed_rows FOR EACH STATEMENT EXECUTE FUNCTION montae_bump_catalog_revision();
CREATE TRIGGER components_revision_update AFTER UPDATE ON components
    REFERENCING NEW TABLE AS changed_rows FOR EACH STATEMENT EXECUTE FUNCTION montae_bump_catalog_revision();
CREATE TRIGGER components_revision_delete AFTER DELETE ON components
    REFERENCING OLD TABLE AS changed_rows FOR EACH STATEMENT EXECUTE FUNCTION montae_bump_catalog_revision();

CREATE TRIGGER component_specs_revision_insert AFTER INSERT ON component_specs
    REFERENCING NEW TABLE AS changed_rows FOR EACH STATEMENT EXECUTE FUNCTION montae_bump_catalog_revision();
CREATE TRIGGER component_specs_revision_update AFTER UPDATE ON component_specs
    REFERENCING NEW TABLE AS changed_rows FOR EACH STATEMENT EXECUTE FUNCTION montae_bump_catalog_revision();
CREATE TRIGGER component_specs_revision_delete AFTER DELETE ON component_specs
    REFERENCING OLD TABLE AS changed_rows FOR EACH STATEMENT EXECUTE FUNCTION montae_bump_catalog_revision();

CREATE TRIGGER component_spec_conflicts_revision_insert AFTER INSERT ON component_spec_conflicts
    REFERENCING NEW TABLE AS changed_rows FOR EACH STATEMENT EXECUTE FUNCTION montae_bump_catalog_revision();
CREATE TRIGGER component_spec_conflicts_revision_update AFTER UPDATE ON component_spec_conflicts
    REFERENCING NEW TABLE AS changed_rows FOR EACH STATEMENT EXECUTE FUNCTION montae_bump_catalog_revision();
CREATE TRIGGER component_spec_conflicts_revision_delete AFTER DELETE ON component_spec_conflicts
    REFERENCING OLD TABLE AS changed_rows FOR EACH STATEMENT EXECUTE FUNCTION montae_bump_catalog_revision();

CREATE TRIGGER stores_revision_insert AFTER INSERT ON stores
    REFERENCING NEW TABLE AS changed_rows FOR EACH STATEMENT EXECUTE FUNCTION montae_bump_catalog_revision();
CREATE TRIGGER stores_revision_update AFTER UPDATE ON stores
    REFERENCING NEW TABLE AS changed_rows FOR EACH STATEMENT EXECUTE FUNCTION montae_bump_catalog_revision();
CREATE TRIGGER stores_revision_delete AFTER DELETE ON stores
    REFERENCING OLD TABLE AS changed_rows FOR EACH STATEMENT EXECUTE FUNCTION montae_bump_catalog_revision();

CREATE TRIGGER offers_revision_insert AFTER INSERT ON offers
    REFERENCING NEW TABLE AS changed_rows FOR EACH STATEMENT EXECUTE FUNCTION montae_bump_catalog_revision();
CREATE TRIGGER offers_revision_update AFTER UPDATE ON offers
    REFERENCING NEW TABLE AS changed_rows FOR EACH STATEMENT EXECUTE FUNCTION montae_bump_catalog_revision();
CREATE TRIGGER offers_revision_delete AFTER DELETE ON offers
    REFERENCING OLD TABLE AS changed_rows FOR EACH STATEMENT EXECUTE FUNCTION montae_bump_catalog_revision();
