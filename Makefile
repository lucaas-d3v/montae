.PHONY: db-up db-down db-migrate db-check db-import db-export db-test db-prepare db-drill db-probe run-b-db worker-run worker-serve worker-status help install install-back install-py install-front dev run run-b run-b-release run-b-py rollback run-f build build-b test test-py test-f test-e2e lint lint-py compare bench bench-engine audit fixtures check-prices clean

help:
	@echo "Comandos disponíveis:"
	@echo "  make install        - Prepara backend (Rust) e frontend"
	@echo "  make install-back   - Baixa as dependências do backend Rust"
	@echo "  make install-py     - Instala o backend Python de referência (.venv)"
	@echo "  make install-front  - Instala dependências do frontend"
	@echo "  make run            - Roda backend Rust e frontend juntos"
	@echo "  make run-b          - Roda apenas o backend Rust (catálogo do arquivo)"
	@echo "  make run-b-db       - Roda o backend Rust lendo o catálogo do banco (DATABASE_URL ou o local)"
	@echo "  make run-b-release  - Roda o backend Rust otimizado"
	@echo "  make run-b-py       - Roda o backend Python com recarga automática"
	@echo "  make rollback       - Roda o backend Python, como em produção antes da migração"
	@echo "  make run-f          - Roda apenas o frontend"
	@echo "  make dev            - Alias para make run"
	@echo "  make build          - Build do frontend"
	@echo "  make build-b        - Build de release do backend Rust"
	@echo "  make test           - Roda testes do backend Rust"
	@echo "  make test-py        - Roda testes do backend Python de referência"
	@echo "  make test-f         - Roda testes unitários e de integração do frontend"
	@echo "  make test-e2e       - Roda os testes E2E do frontend contra o backend Rust real"
	@echo "  make lint           - Lint do backend Rust e do frontend"
	@echo "  make lint-py        - Lint do Python de referência e das ferramentas"
	@echo "  make compare        - Compara os backends Python e Rust"
	@echo "  make bench          - Mede o desempenho HTTP dos dois backends"
	@echo "  make bench-engine   - Mede o motor por fase, sem HTTP"
	@echo "  make audit          - Audita as dependências (requer cargo-audit)"
	@echo "  make check-prices   - Confere idade e estoque dos preços do catálogo"
	@echo "  make db-up          - Sobe o PostgreSQL de desenvolvimento (Docker, porta 55432)"
	@echo "  make db-down        - Para o PostgreSQL de desenvolvimento"
	@echo "  make db-migrate     - Aplica as migrações em DATABASE_URL"
	@echo "  make db-check       - Confere se DATABASE_URL tem as migrações deste binário (não grava)"
	@echo "  make db-import      - Importa data/catalog.json para DATABASE_URL"
	@echo "  make db-export      - Exporta o catálogo de DATABASE_URL (saída padrão)"
	@echo "  make db-test        - Testes do banco, do worker e da API lendo o banco (exige make db-up)"
	@echo "  make worker-run     - Um ciclo do worker de coleta em DATABASE_URL (ou no banco local)"
	@echo "  make worker-serve   - Worker de coleta contínuo, até Ctrl+C"
	@echo "  make worker-status  - Fila, lojas e worker; sai com 1 se a fila atrasar"
	@echo "  make db-prepare     - Atualiza backend/.sqlx (exige sqlx-cli 0.9.0 e make db-up)"
	@echo "  make db-drill       - Ensaio de backup e restauração (exige Docker)"
	@echo "  make db-probe       - Mede o banco de DATABASE_URL (grava nele; veja docs/db/PROVEDOR_BANCO.md)"
	@echo "  make fixtures       - Regenera as fixtures douradas a partir do Python"
	@echo "  make clean          - Limpa arquivos temporários"

install: install-back install-front

install-back:
	@echo "Baixando dependências do backend..."
	cargo fetch --manifest-path backend/Cargo.toml

install-py:
	@echo "Instalando o backend Python de referência..."
	python3 -m venv .venv 2>/dev/null || true
	. .venv/bin/activate && pip install --upgrade pip && pip install -e ".[dev]"

install-front:
	@echo "Instalando dependências do frontend..."
	cd frontend && npm install

# Banco de desenvolvimento. A senha é local e só vale em 127.0.0.1 (compose.yaml). Os alvos db-* usam
# DATABASE_URL do ambiente, se houver; sem ela, o banco local. Nenhum outro alvo depende de banco: sem
# DATABASE_URL, o sqlx compila pelas consultas registradas em backend/.sqlx.
DEV_DATABASE_URL = postgres://montae:montae-dev@127.0.0.1:55432/montae
WITH_DB = DATABASE_URL="$${DATABASE_URL:-$(DEV_DATABASE_URL)}"
MONTAE_DB = $(WITH_DB) SQLX_OFFLINE=true cargo run --quiet --manifest-path backend/Cargo.toml -p montae-db --bin montae-db --

db-up:
	docker compose --profile db up -d --wait postgres

db-down:
	docker compose --profile db stop postgres

db-migrate:
	$(MONTAE_DB) migrate

db-check:
	$(MONTAE_DB) check-schema

db-import:
	$(MONTAE_DB) import-catalog data/catalog.json

db-export:
	$(MONTAE_DB) export-catalog

db-test:
	$(WITH_DB) cargo test --manifest-path backend/Cargo.toml -p montae-db -p montae-worker
	$(WITH_DB) SQLX_OFFLINE=true cargo test --manifest-path backend/Cargo.toml -p montador-backend --features db-tests --test db_mode

db-prepare:
	cd backend && $(WITH_DB) SQLX_OFFLINE=false cargo sqlx prepare --workspace -- --workspace --all-targets

db-probe:
	$(MONTAE_DB) probe data/catalog.json

db-drill:
	$(WITH_DB) tools/db/drill.sh

# Worker de coleta (M4). Sem fonte autorizada, ele não coleta nada: veja docs/process/WORKER.md.
MONTAE_WORKER = $(WITH_DB) SQLX_OFFLINE=true cargo run --quiet --manifest-path backend/Cargo.toml -p montae-worker --bin montae-worker --

worker-run:
	$(MONTAE_WORKER) run

worker-serve:
	$(MONTAE_WORKER) serve

worker-status:
	$(MONTAE_WORKER) status

check-prices:
	cargo run --quiet --manifest-path backend/Cargo.toml --bin montador-backend -- check-prices

run-b:
	@echo "Iniciando backend em http://127.0.0.1:8080..."
	cargo run --manifest-path backend/Cargo.toml --bin montador-backend

# O banco precisa estar migrado e com catálogo (make db-up db-import). A API não migra nem importa.
run-b-db:
	@echo "Iniciando backend em http://127.0.0.1:8080, com o catálogo do banco..."
	$(WITH_DB) SQLX_OFFLINE=true cargo run --manifest-path backend/Cargo.toml --bin montador-backend

run-b-release: build-b
	backend/target/release/montador-backend

rollback:
	.venv/bin/uvicorn app.main:app --host 127.0.0.1 --port 8080

run-b-py:
	@echo "Iniciando backend Python em http://127.0.0.1:8080..."
	. .venv/bin/activate && uvicorn app.main:app --host 127.0.0.1 --port 8080 --reload

run-f:
	@echo "Iniciando frontend em http://localhost:5173..."
	cd frontend && npm run dev

run: dev

dev:
	@echo "Iniciando backend e frontend juntos..."
	@echo "Backend: http://127.0.0.1:8080"
	@echo "Frontend: http://localhost:5173"
	@trap 'kill 0' EXIT; \
	cargo run --manifest-path backend/Cargo.toml --bin montador-backend & \
	(cd frontend && npm run dev) & \
	wait

build:
	@echo "Fazendo build do frontend..."
	cd frontend && npm run build

build-b:
	@echo "Fazendo build de release do backend..."
	cargo build --release --manifest-path backend/Cargo.toml --bin montador-backend

test:
	@echo "Rodando testes do backend (os do banco e do worker ficam em make db-test)..."
	cargo test --manifest-path backend/Cargo.toml --workspace --exclude montae-db --exclude montae-worker

test-py:
	@echo "Rodando testes do backend Python de referência..."
	. .venv/bin/activate && python -m pytest -v

test-f:
	@echo "Rodando testes do frontend..."
	cd frontend && npm test

test-e2e:
	@echo "Rodando testes E2E do frontend..."
	cd frontend && npm run test:e2e

lint:
	@echo "Lint do backend..."
	cargo fmt --manifest-path backend/Cargo.toml --all --check
	cargo clippy --manifest-path backend/Cargo.toml --workspace --all-targets --all-features -- -D warnings
	@echo "Lint do frontend..."
	cd frontend && npm run lint

lint-py:
	@echo "Lint do Python de referência e das ferramentas..."
	. .venv/bin/activate && ruff check .

compare: build-b
	. .venv/bin/activate && python tools/compare_backends.py

bench: build-b
	. .venv/bin/activate && python tools/compare_backends.py --bench

bench-engine:
	cargo bench --manifest-path backend/Cargo.toml --bench engine

audit:
	cd backend && cargo audit

fixtures: build-b
	. .venv/bin/activate && python tools/compare_backends.py --write-fixtures

clean:
	@echo "Limpando..."
	rm -rf frontend/dist frontend/node_modules/.cache backend/target
	find . -type d -name __pycache__ -not -path './.venv/*' -exec rm -rf {} + 2>/dev/null || true
	find . -type d -name .pytest_cache -exec rm -rf {} + 2>/dev/null || true
	find . -type d -name .ruff_cache -exec rm -rf {} + 2>/dev/null || true
