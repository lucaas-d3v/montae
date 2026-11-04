# Operação do banco de dados

**Data:** 02/11/2026 · **Situação:** procedimento pronto e ensaiado no PostgreSQL local; **nenhum banco de produção
existe ainda**. A escolha do provedor está em `docs/db/PROVEDOR_BANCO.md`.

## 1. Configuração

| Variável | Quem lê | Padrão | Para quê |
| --- | --- | --- | --- |
| `DATABASE_URL` | API e `montae-db` | ausente | Sem ela, a API serve `data/catalog.json`. Com ela, o catálogo publicado do banco |
| `MONTADOR_DB_REFRESH_SECONDS` | API | `60` (5 a 3.600) | Intervalo entre verificações da revisão do catálogo, só enquanto houver tráfego |
| `MONTADOR_DB_MAX_CONNECTIONS` | API | `2` (1 a 16) | Conexões da API; conexões paradas fecham depois de 60 s |

**Regras da URL**, conferidas ao conectar (`backend/crates/db/src/connect.rs`):

- servidor remoto exige `sslmode=require` ou `verify-full`; sem isso, a conexão poderia seguir sem cifrar;
- o pooler do Supabase em modo transação (porta 6543) é recusado: ele não aceita prepared statements;
- a URL nunca aparece em log, em `/health` nem em mensagem de erro; na configuração, ela aparece como `<oculta>`.

**URLs por provedor:**

```text
# Supabase: pooler compartilhado, modo sessão (IPv4, alcançável do Render)
postgres://postgres.<ref>:<senha>@aws-0-<região>.pooler.supabase.com:5432/postgres?sslmode=require
# Neon: conexão direta (IPv4)
postgres://<usuário>:<senha>@ep-<nome>.<região>.aws.neon.tech/<banco>?sslmode=require
```

**Worker de coleta:** use a conexão direta ou o modo sessão do pooler. A trava global do worker é de sessão e não
funciona pelo pooler em modo transação (`docs/process/WORKER.md`).

**Onde guardar:** no Render, como variável secreta do serviço, no painel. Nunca no `render.yaml`, no Git ou em
issue. Localmente, em `.env.providers` (ignorado pelo Git).

## 2. Migrações seguras

As migrações ficam em `backend/crates/db/migrations/` e vão embutidas nos binários.

1. **Só acréscimos.** Nenhuma migração apaga coluna, tabela ou dado de histórico. Assim, o binário anterior continua
   funcionando com o esquema novo, e a ordem de publicação é sempre: **migrar primeiro, trocar o binário depois.**
2. **Imutáveis depois de aplicadas.** O teste `applied_migrations_never_change` fixa o checksum de cada uma. Para mudar
   o esquema, crie outra migração (`sqlx migrate add`), nunca edite a antiga.
3. **A API nunca migra.** Ela só lê e, na subida e a cada recarga, confere as migrações aplicadas
   (`montae-db check-schema` faz o mesmo). Banco sem as migrações dela, ou com uma migração diferente, fica sem
   leitura (`database.state: "schema_outdated"` em `/health`), em vez de falhar no meio de uma consulta.
4. **Transação por migração.** O PostgreSQL desfaz uma migração que falha; o sqlx trava a tabela de controle para
   duas execuções simultâneas não se atropelarem.

Procedimento em produção, depois da aprovação do proprietário:

```bash
DATABASE_URL='<produção>' tools/db/backup.sh antes-da-migracao.dump   # 1. backup
DATABASE_URL='<produção>' make db-migrate                              # 2. migra
DATABASE_URL='<produção>' make db-check                                # 3. confere
# 4. publica o binário novo (docs/DEPLOY_RENDER.md) e confere /health: "database": {"state": "ready"}
```

**Não reverta migração em produção** (`sqlx migrate revert`): as migrações não têm volta, e o histórico só cresce. Para
voltar atrás, publique o binário anterior: ele continua lendo o esquema novo.

## 3. Primeira carga e rotina

```bash
DATABASE_URL='<url>' make db-migrate
DATABASE_URL='<url>' make db-import     # importa data/catalog.json, já com histórico
```

Depois disso, cada coleta manual entra por `make db-import` e chega à API em até 60 s, sem deploy
(`docs/process/ATUALIZACAO_PRECOS.md`). O arquivo continua versionado como registro da coleta; `make db-export`
devolve o catálogo publicado no mesmo formato.

## 4. Proteções no próprio banco

Valem para qualquer código que grave, inclusive SQL manual:

| Proteção | Como |
| --- | --- |
| Preço é positivo; moeda conhecida | `CHECK` em `offers`, `offer_events`, `price_points` |
| A moeda de uma oferta nunca muda | Gatilho `offers_currency_fixed` |
| Histórico só cresce (RF-21) | Gatilhos recusam `UPDATE`, `DELETE` e `TRUNCATE` em `offer_events`; em `price_points`, só o último preço do dia avança |
| Oferta com histórico não é apagada | Chaves estrangeiras `ON DELETE RESTRICT`; a saída do catálogo é `removed_at` |
| Mesmo evento não se repete | `UNIQUE (offer_id, occurred_at, kind)` |
| Suspeita completa ou ausente | `offers_suspect_complete` |
| Toda mudança publicada move a revisão | Gatilhos de instrução nas tabelas publicadas, na mesma transação; em `stores`, só nome, situação e revalidação, não a fila |
| Uma loja, uma tentativa em andamento | Índice único `store_attempts_one_running` |
| Origem da oferta conhecida | `offers_origin_known`: `manual`, `api` ou `feed` |

## 5. Backup e recuperação

**Backup** (`tools/db/backup.sh`): `pg_dump` no formato custom, comprimido, com esquema, dados, histórico, gatilhos e
o controle de migrações. Use a conexão direta ou o modo sessão; o modo transação não serve.

**Restauração** (`tools/db/restore.sh`): sempre num banco vazio; o script recusa um banco com tabelas.

**Ensaio** (`make db-drill`, também no CI): importa o catálogo, grava uma segunda coleta com mudança de preço e preço
suspeito, faz o backup, restaura noutro banco e confere esquema em dia, catálogo publicado idêntico, **todas as tabelas
linha a linha** (inclusive o controle de migrações), histórico e oferta suspensa presentes, e que apagar histórico
continua recusado. Resultado em 02/11/2026: aprovado, 10 tabelas, backup de 56 KB.

**Recuperação, passo a passo:**

1. Criar um banco vazio (no mesmo provedor ou noutro).
2. `TARGET_DATABASE_URL='<novo>' tools/db/restore.sh <backup>.dump`
3. `DATABASE_URL='<novo>' make db-check` e `DATABASE_URL='<novo>' make db-export` para conferir o catálogo.
4. Trocar `DATABASE_URL` no Render e reiniciar o serviço. Conferir `/health`.

**Metas:** com backup diário, perde-se no máximo 1 dia de coleta (RPO de 24 h); no Neon, a restauração instantânea
cobre as últimas 6 h. A restauração do banco atual leva segundos; o tempo total é dominado por criar o banco e trocar
a variável no Render (RTO estimado em menos de 30 min, **não medido** num provedor).

**Pendente (M9, depende do proprietário):** agendar o backup diário, cifrado e guardado fora do provedor, com alerta se
falhar ou passar de 26 h. Exige escolher onde guardar e cadastrar a credencial. No Supabase, o backup diário também
conta como atividade e evita a pausa por inatividade.

## 6. Situações e o que fazer

| Situação | O que acontece | O que fazer |
| --- | --- | --- |
| Banco fora do ar com a API rodando | O último catálogo continua no ar; `/health` fica `degraded` e `database.state` `unavailable`; preços vencem pelo relógio | Nada, se for passageiro: a API tenta de novo a cada verificação com tráfego |
| Banco fora do ar quando a API sobe | Catálogo `unavailable`, `/health` 503; a API tenta de novo a cada 10 s | Verificar o provedor |
| Supabase pausado por inatividade | Igual a banco fora do ar | "Resume project" no painel do Supabase |
| Neon sem cota de computação | Igual a banco fora do ar, até o próximo ciclo | Esperar o ciclo ou contratar (exige autorização, C-10) |
| `schema_outdated` em `/health` | A API não lê o banco | `make db-migrate` e `make db-check` com a URL do banco |
| Dado errado gravado | Histórico não pode ser editado | Nova verificação, com data nova; para desfazer muito, restaurar o backup num banco novo |
