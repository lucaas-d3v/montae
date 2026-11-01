# Status da migração Python → Rust

Atualizado em 2026-10-31.

**Concluído:** o backend Rust em `backend/` substitui o Python no `Makefile`. Todas as rotas e regras
foram migradas, e os testes, a comparação diferencial e o fluxo do frontend passam. Relatório e
desvios em `docs/MIGRATION_RUST.md`.

**Pendente, por decisão do dono do repositório:**

- Commit: nada foi commitado. `backend/`, `tools/`, `.cargo/` e os documentos estão fora do Git, assim
  como as alterações anteriores em `app/`, `tests/` e `data/`.
- Remoção do Python: não foi feita; o procedimento está no relatório.
- Auditoria de dependências: `cargo-audit` não está instalado e a auditoria não foi executada.

**Sem bloqueios técnicos.**
