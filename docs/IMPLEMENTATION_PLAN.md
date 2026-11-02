# Montaê — Plano de implementação

**Versão:** 1.1 · **Data:** 02/11/2026 · **Situação:** **direção aprovada em 02/11/2026. M1 e M2 autorizadas e em execução no branch `feat/m1-m2`; as demais fases aguardam autorização.** Decisões do proprietário: `docs/PRODUCT_SPEC.md`, seção 5.1.
**Requisitos:** `docs/PRODUCT_SPEC.md`. **Arquitetura:** `docs/ARCHITECTURE.md`. **Evidências do estado atual:** `docs/audit/auditoria-e-plano-arquitetura.md`, com os defeitos A-nn.

Este plano substitui a seção 6 da auditoria (F0 a F12).

**Regras de todas as fases:** testes antes do código. Nenhum dado fictício no catálogo. Contrato só muda de forma aditiva, salvo decisão explícita. Sem `DATABASE_URL`, o sistema segue por arquivo até a virada de M3. Nenhuma fase é dada como concluída sem evidência.

## 1. Ordem das fases

RF-71 define a ordem: dados, motor, experiência.

```text
M0 Decisões
 └► M1 Continuidade e base
     └► M2 Banco ─► M3 Publicação ─► M4 Worker ─► M5 Estados ─┬► M6 Histórico e confiabilidade
                                                              ├► M7 Deduplicação
                                                              ├► M9 Observabilidade
                                                              └► M10 Admin
                                       M6 + M7 + M9 + M10 ─► M8 Integração (só com aprovação externa)
     ─────────── infraestrutura de dados ──────────────────────────────────
     └► M11 Motor ─► M12 Contas e notificações ─► M13 Experiência
                                                     └► M14 Comercial, M15 Prova de autonomia
```

**M8 pode travar por terceiros sem bloquear M9 a M13,** mas **M15 não termina sem M8**.

## 2. Fases

### M0 — Decisões do proprietário

- **Objetivo:** aprovar a especificação e responder às decisões que travam fases.
- **Arquivos:** só documentos.
- **Dependências:** nenhuma.
- **Concluído quando:** C-01, C-02, C-10, C-12 e C-13 respondidas; demais com dono e prazo.
- **Risco:** C-02 e C-10 definem se haverá preços no site e quanto custará.
- **Situação (02/11/2026):** **parcial.** C-02, C-10, C-12 e C-13 respondidas. C-01 continua pendente: pela seção 4, ela só trava M4, por isso o proprietário autorizou M1 e M2 sem ela. As demais decisões seguem sem prazo definido.

### M1 — Continuidade e base de engenharia

- **Objetivo:** estancar a produção e criar a rede de segurança.
- **Requisitos:** C-02, C-12.
- **Escopo:** fechar bloqueadores da Fase Zero (validade, bancada, imagem); correção mínima de GPU e teto, se C-12 aprovar; CI; Cargo workspace; atualizar `AGENTS.md`, `API_CONTRACT.md`, `DEPLOY_RENDER.md` e o runbook; congelar o Python.
- **Arquivos:** `catalog/mod.rs`, `generator.rs`, `BuildPanel.tsx`, `ConfigSlots.tsx`, `e2e/*`, `.github/workflows/`, `backend/Cargo.toml`, `Dockerfile*`, documentos.
- **Dependências:** M0; Docker ligado na máquina.
- **Concluído quando:** Fase Zero publicada com sua aprovação, `/health` novo em produção; CI verde em fmt, clippy, testes, build e E2E; API sem mudança observável além do aprovado.
- **Testes:** suíte atual; os 2 E2E hoje ignorados voltam a rodar; imagem de `Dockerfile.render` construída; 429 pelo nginx.
- **Decisões aplicadas:** C-02 (origem e data da verificação na tela; dado manual vence em 7 dias, por interpretação registrada na seção 5.1 da especificação) e C-12 (exceção 1: GPU e teto, sem mudança de contrato).
- **Riscos:** o caminho do workspace quebrar o `Dockerfile.render`, que copia pastas uma a uma; poucas recomendações depois da regra de validade.
- **Situação (02/11/2026):** implementada no branch `feat/m1-m2`, **sem publicação**. Entregue: validade de 7 dias (F-01); origem e data da verificação na API e na tela (C-02); estoque na bancada e nos slots (F-02); busca com todas as GPUs e limite em duas passagens (C-12); workspace `core` + API; relógio de referência nos E2E, com comparação e paginação de volta (93 aprovados, 0 ignorados); imagem do `Dockerfile.render` e 429 validados por `tools/smoke-render-image.sh` (F-03); CI em `.github/workflows/`; documentos atualizados; Python congelado. **Falta para concluir:** publicar a Fase Zero e ver o `/health` novo em produção, o que depende de aprovação e de nova coleta de preços; rodar o CI no GitHub, o que depende de push autorizado.

### M2 — PostgreSQL e modelo de dados

- **Objetivo:** esquema, migrações, escolha do provedor, importação do catálogo atual, backup.
- **Requisitos:** RF-72, 73, PT-02, PT-05; base de RF-21, 22, 27 a 30.
- **Arquivos:** `crates/db/`, `migrations/`, `.sqlx/`, `compose.yaml` só em desenvolvimento, CI com Postgres, comandos `import-catalog` e `export-catalog`.
- **Dependências:** M1; C-10.
- **Concluído quando:** ida e volta `catalog.json → banco → catalog.json` preserva a semântica; relatório comparativo Neon × Supabase com medição real, e provedor escolhido; backup restaurado com sucesso.
- **Testes:** propriedade de ida e volta; restrições (preço > 0, referências, moeda); migração em banco vazio e populado; `cargo sqlx prepare --check`.
- **Decisões aplicadas:** C-10 (teto de R$ 50/mês; só plano gratuito). A medição real de Neon e Supabase depende de contas que só o proprietário pode criar: em 02/11/2026 ele optou por deixá-la pendente.
- **Riscos:** `note` tem vendedor e valor à vista em texto livre: o que não for inequívoco fica nulo. Conexão IPv4 a partir do Render.
- **Situação (02/11/2026):** implementada no branch `feat/m1-m2`. Entregue: crate `montae-db` (sqlx 0.9) e migração inicial; `import-catalog` e `export-catalog`, com ida e volta byte a byte do catálogo real, 40 catálogos gerados e idempotência; restrições testadas (preço > 0, moeda, origem, referências, histórico protegido); `.sqlx` com `prepare --check`; PostgreSQL 17 de desenvolvimento no `compose.yaml`; CI com serviço PostgreSQL; backup restaurado com sucesso (`tools/db/drill.sh`); sonda `montae-db probe`; comparativo com escolha provisória (`docs/db/PROVEDOR_BANCO.md`). `note` ficou em texto livre: extrair vendedor não era necessário a M2 e entra com A-10. **Falta para concluir:** medição real de Neon e Supabase e escolha final, que dependem de contas do proprietário.

### M3 — Publicação incremental

- **Objetivo:** API lê do banco, sem reinício, com queda segura.
- **Requisitos:** RF-89, PT-03, CA-07.
- **Arquivos:** `api/app.rs`, `main.rs`, `config.rs`, `catalog/mod.rs`, `dto.rs`, `openapi.json`, `API_CONTRACT.md`, `guards.ts`.
- **Dependências:** M2.
- **Concluído quando:** commit de uma oferta aparece na API em até 60 s, sem reiniciar; banco fora do ar mantém o último modelo; 6 h calculadas pela API; `/health` não acorda o banco; resposta com `catalog_version`.
- **Testes:** 100 buscas concorrentes durante mudanças, sem resposta mista; banco indisponível na subida e em execução; memória durante a troca.
- **Riscos:** dois modelos em memória em 512 MB; verificação frequente consumir cota do banco.

### M4 — Worker e fila de lojas

- **Objetivo:** worker separado, sequencial, que sobrevive a reinicializações.
- **Requisitos:** RF-01, 74 a 80, PT-01, PT-02, CA-02, CA-08.
- **Arquivos:** `crates/worker/` (agendador, fila, adapter genérico), `db/stores.rs`, `store_attempts`.
- **Dependências:** M3; C-01, C-14, C-15; opção de execução (C-10).
- **Concluído quando:** simulador cumpre RF-75 a 80 com clock simulado; matar o processo em qualquer ponto não perde nem duplica; loja travada não bloqueia as demais além de 1 h; agendador real roda 7 dias contra fonte de teste **fora do catálogo** com `queue_lag` medido.
- **Testes:** injeção de falhas; lease expirado; segundo processo sai sem agir; cada linha de RF-76 a 80 como caso de teste.
- **Riscos:** limite de duração do agendador; custo real; timeout de inatividade mal calibrado.

### M5 — Estados de oferta e loja

- **Objetivo:** todas as regras de validade, suspensão e reativação, como função pura.
- **Requisitos:** RF-02, 03, 09, 16 a 19, 33, 37 a 41, 81 a 83, PT-04, PT-05, CA-03, CA-04.
- **Arquivos:** `crates/core/offer_state.rs`, `store_state.rs`, adapter genérico.
- **Dependências:** M4; C-03, C-05, C-06.
- **Concluído quando:** cada linha da precedência tem teste; 6 h, 3 falhas, revalidação individual e reativação verificadas; feed vazio não marca nada como esgotado.
- **Testes:** tabela de transições por RF; propriedade "oferta inválida nunca é elegível"; replay com os dados reais de 25/10 → 01/11.
- **Riscos:** limiar de preço suspeito gerar falsos alarmes; sem saída definida, ofertas ficam presas (C-05).

### M6 — Histórico e confiabilidade

- **Objetivo:** dados, sem interface.
- **Requisitos:** RF-20 a 22, 27 a 30, 34 a 36, PT-07, CA-05.
- **Arquivos:** `price_points`, `offer_events`, endpoint público de histórico, cálculo de confiabilidade, `API_CONTRACT.md`.
- **Dependências:** M5.
- **Concluído quando:** primeiro/último do dia correto; indisponibilidade interrompe a série; produto descontinuado continua consultável; fórmula publicada e recalculada a cada tentativa.
- **Testes:** propriedades do histórico; virada de dia em `America/Sao_Paulo`; ajuste administrativo persistente.
- **Riscos:** crescimento do banco; consulta pública acordar o banco a cada visita.

### M7 — Deduplicação

- **Objetivo:** unir só com alta confiança.
- **Requisitos:** RF-05, 06, 84 a 88, PT-06, CA-06.
- **Arquivos:** `crates/core/matching.rs`, `listings`, testes.
- **Dependências:** M5; C-07.
- **Concluído quando:** conjunto rotulado real com **zero união errada** no limiar escolhido; casos incertos ficam separados; desfazer união preserva histórico; anúncio principal estável.
- **Testes:** conjunto rotulado; empate de RF-88; histerese.
- **Riscos:** fontes sem GTIN/MPN: tudo fica separado e duplicado. É o comportamento correto (RF-85), mas o produto perde comparação entre lojas.

### M8 — Primeira integração oficial

- **Objetivo:** primeira fonte real no ar.
- **Requisitos:** RF-32, 33, 34, PT-09, CA-01.
- **Arquivos:** `crates/worker/adapters/<fonte>.rs`, registro em `stores`, termos em `docs/fontes/`.
- **Dependências:** M5 a M7, M9; **aprovação de um programa**, credencial e amostra real. **Está fora do nosso controle.**
- **Concluído quando:** documento, termos e amostra arquivados; preços atualizam sozinhos por 14 dias; campos ausentes aparecem como desconhecidos; correspondências conferidas em amostra.
- **Testes:** fixture com formato real, anonimizada e fora do catálogo; download interrompido; respeito às regras da fonte.
- **Riscos:** feed inexistente, sem estoque ou com atualização diária (C-03, C-04). **Avaliar antes de escrever código.**

### M9 — Observabilidade e alertas críticos

- **Objetivo:** o sistema avisa quando para.
- **Requisitos:** PT-10, CA-10, DA.
- **Arquivos:** `outbox`, sender mínimo, vigia independente, `/health` aditivo, backup.
- **Dependências:** M4; canal definido.
- **Concluído quando:** cada falha simulada gera 1 alerta, sem duplicar: worker parado, fila atrasada, loja suspensa, zero recomendações, cota, backup.
- **Testes:** deduplicação; falha do canal não bloqueia coleta; agendador parado de verdade.
- **Riscos:** vigia depender da mesma infraestrutura; excesso de alertas contrariar a diretriz.

### M10 — Administração e segurança

- **Objetivo:** revisão excepcional, com autenticação exigida, no mínimo necessário.
- **Requisitos:** RF-41 a 70.
- **Arquivos:** `crates/api/admin/`, tabelas `admin_*`, `audit_log`, tela administrativa mínima.
- **Dependências:** M5, M9; C-09. **Entregar em duas partes:** M10a (login, 2FA, bloqueio, revisão, auditoria) antes de M8; M10b (contatos e recuperação) em seguida.
- **Concluído quando:** tabela de RF-51 a 57 passa; recuperação de RF-64 a 68 funciona de ponta a ponta; não existe caminho para editar preço ou estoque; retenção de 90 + 90 dias executada.
- **Testes:** cada número da especificação; códigos de uso único; encerramento de todas as sessões.
- **Riscos:** o maior escopo de segurança em um projeto que pediu para não centrar nisso; autenticação própria tem superfície de ataque. Dependências novas serão justificadas.

### M11 — Motor

- **Objetivo:** escolha correta de oferta, busca sem truncamento e regras completas.
- **Requisitos:** RF-02, 04, 05, 06, 07, CA-04; ROADMAP 4; A-01 a A-07, A-11 a A-13.
- **Arquivos:** `mounting/*`, `compatibility/*`, `catalog/mod.rs`, `recommend.rs`, `dto.rs`, `benches/`.
- **Dependências:** M3, M5; C-04, C-07. **Muda contrato em `review_candidates` e `limit_reached`: requer aprovação.**
- **Concluído quando:** oferta principal é a mais barata válida; todas as CPUs e GPUs elegíveis são consideradas; resultado igual à força bruta; sem corte silencioso; 5.000 componentes sem estourar memória; orçamento mínimo pelo backend.
- **Testes:** poda × exaustiva em milhares de catálogos gerados; embaralhar o arquivo não muda nada; neutralidade com e sem afiliado; carga em 1 núcleo.
- **Riscos:** contagem exata difícil sem enumerar; regras novas reduzirem resultados, porque mais casos viram desconhecidos. Ranking por desempenho exige benchmark rastreável, que não existe.

### M12 — Contas, acompanhamento e notificações

- **Objetivo:** lista de desejos, montagens salvas e notificações configuráveis.
- **Requisitos:** RF-10 a 15, 16 a 19, 31; CA-09.
- **Arquivos:** `crates/api/users/`, `watches`, `notification_prefs`, `notifications`, `push_subscriptions`, sender, service worker, política de privacidade.
- **Dependências:** M6, M11; C-08; provedor de e-mail verificado.
- **Concluído quando:** usuário configura eventos, canais e frequência; mudança relevante gera notificação correta; montagem salva acima do orçamento avisa; descadastro funciona; dados pessoais documentados.
- **Testes:** matriz de evento × preferência × canal; resumo diário e semanal; deduplicação; falha do provedor.
- **Riscos:** LGPD; limites do provedor; reputação de e-mail.

### M13 — Experiência do usuário

- **Objetivo:** mostrar tudo isso, seguindo `docs/design/`.
- **Requisitos:** RF-07, 08, 20, 22 a 26, 34, 81, 82; ROADMAP 5.
- **Arquivos:** `features/recommend/*`, `features/build/*`, `features/catalog/*`, novas telas de histórico e preferências, `labels.ts`, `guards.ts`.
- **Dependências:** M6, M11, M12.
- **Concluído quando:** aviso de frete; data de verificação; confiabilidade e campos ausentes; gráfico com filtros; aviso de suspensão e descontinuado; lista de compra visível.
- **Testes:** Vitest, Playwright em 320, 390, 768 e 1440 px, teclado, a11y; backend real.
- **Riscos:** nova dependência de gráfico: justificar. Recomendações ausentes durante indisponibilidades precisam de estado claro.

### M14 — Comercial

- **Objetivo:** afiliados, neutralidade, páginas institucionais, antes de anúncios.
- **Requisitos:** ROADMAP 6; C-11; DA.
- **Dependências:** M8, M13; aprovação do programa; revisão jurídica; resposta por escrito sobre mídia paga.
- **Concluído quando:** critérios da seção 10 do roadmap; ranking idêntico com e sem afiliado por teste; hospedagem paga sem sono antes do primeiro anúncio.
- **Riscos:** receita não pagar a mídia.

### M15 — Prova de autonomia

- **Objetivo:** demonstrar CA-01 a CA-11.
- **Dependências:** M8 a M13.
- **Concluído quando:** **30 dias seguidos em produção sem operação diária,** com ao menos uma falha real ou provocada de cada tipo, recuperada e documentada; registro de cada intervenção humana e seu motivo.
- **Risco:** é aqui que se descobre o trabalho humano residual. Ele não será zero: credenciais, termos, especificações de novos produtos e revisões excepcionais continuam.

## 3. Matriz de rastreabilidade

**Situação:** ✅ correto · 🟡 parcial · 🔧 existe, mas contradiz o requisito · ⛔ não implementado · 🌐 depende de externo · 📋 regra de processo.

**A auditoria e a leitura de código de 01/11/2026 sustentam a coluna de evidência.** "Sem ocorrência" significa busca sem resultado em `backend/src` e `frontend/src`.

| Req. | Tema | Situação | Evidência atual | Fase | Verificação planejada |
| --- | --- | --- | --- | --- | --- |
| RF-01 | Coleta a cada 1 h | ⛔ 🌐 | Manual; `ATUALIZACAO_PRECOS.md` | M4, M8 | `queue_lag` em 30 dias |
| RF-02 | Reter 6 h e remover | 🔧 | Coleta manual vence em 7 dias (C-02), `crates/core/src/catalog/mod.rs`; as 6 h da coleta automática ainda não existem | M3, M5, M11 | Clock simulado |
| RF-03 | Estoque desconhecido explícito | 🟡 | `in_stock: Option`, `price.rs:41`; rótulo ausente, `OfferList.tsx` (F-15) | M5, M13 | Tripla em API e tela |
| RF-04 | Desconhecido só sem alternativa | 🔧 | Sempre bloqueia, `build.rs:90` | M11 | Casos por C-04 |
| RF-05 | Menor preço válido entre lojas | 🔧 | Primeiro registro, `catalog/mod.rs:208` | M11 | Propriedade |
| RF-06 | Principal + alternativas | 🔧 | Lista existe (`OfferList.tsx`); principal errada | M7, M11, M13 | E2E |
| RF-07 | Frete fora do total e aviso | 🟡 | Total sem frete; sem aviso, sem ocorrência em `frontend/src` | M11, M13 | E2E |
| RF-08 | Estado e última verificação | 🟡 | Origem e data da verificação em toda tela com preço (C-02); resumo mostra a verificação mais antiga; falta a hora | M13 | E2E |
| RF-09 | Loja indisponível suspensa | ⛔ | Sem ocorrência | M5 | Tabela de estados |
| RF-10 | Aviso de estouro de orçamento | ⛔ | Sem contas | M12 | Integração |
| RF-11 | Eventos configuráveis | ⛔ | Sem ocorrência | M12 | Matriz |
| RF-12 | Central, Push, e-mail | ⛔ 🌐 | Sem ocorrência | M12 | Matriz |
| RF-13 | Tipos de evento por usuário | ⛔ | Sem ocorrência | M12 | Matriz |
| RF-14 | Lista de desejos e montagens salvas | ⛔ | Só bancada em `localStorage`, `persistence.ts` | M12 | E2E |
| RF-15 | Imediata, diária, semanal | ⛔ | Sem ocorrência | M12 | Clock simulado |
| RF-16 | Oferta some: 6 h e suspende | ⛔ | Sem ocorrência | M5 | Tabela |
| RF-17 | Preço suspeito suspende | ⛔ | Sem ocorrência | M5 | Tabela |
| RF-18 | Segunda suspeita: 1 h | ⛔ | Sem ocorrência | M5 | Clock simulado |
| RF-19 | Reativação automática | ⛔ | Sem ocorrência | M5, M12 | Tabela |
| RF-20 | Resumo do histórico | ⛔ | Sem ocorrência | M6, M13 | API e E2E |
| RF-21 | Manter indefinidamente | 🟡 | Esquema: histórico só acrescentado, sem cascata (`offer_events`, `price_points`); backup ensaiado (`tools/db/drill.sh`); gravação e backup agendado faltam | M2, M6 | Sem job de exclusão; backup |
| RF-22 | Descontinuado consultável | 🟡 | Importação marca `discontinued` em vez de apagar (`crates/db/src/import.rs`); falta API e tela | M2, M6, M13 | E2E |
| RF-23 | Histórico público | ⛔ | Sem ocorrência | M6, M13 | Sem autenticação |
| RF-24 | Gráfico com menor e maior | ⛔ | Sem ocorrência | M13 | E2E |
| RF-25 | Início em 30 dias | ⛔ | Sem ocorrência | M13 | E2E |
| RF-26 | Filtros 7, 30, 90, tudo | ⛔ | Sem ocorrência | M6, M13 | E2E |
| RF-27 | Ponto só na mudança | ⛔ | Sem ocorrência | M6 | Propriedade |
| RF-28 | Primeiro e último do dia | ⛔ | Sem ocorrência | M6 | Propriedade |
| RF-29 | Indisponível interrompe linha | ⛔ | Sem ocorrência | M6, M13 | Propriedade e E2E |
| RF-30 | Retorno retoma linha | ⛔ | Sem ocorrência | M6, M13 | Propriedade e E2E |
| RF-31 | Retorno com preço diferente notifica | ⛔ | Sem ocorrência | M12 | Matriz |
| RF-32 | Só API ou feed oficial | 🔧 🌐 | Exceção temporária C-02: as 37 ofertas são `origin: manual` e a tela diz isso | M1, M8 | Registro de termos por loja |
| RF-33 | Campo ausente é desconhecido | 🟡 | Domínio com `Option`; sem integração | M5, M8 | Fixture de formato real |
| RF-34 | Confiabilidade, origem e campos | 🟡 | Origem (`manual`) na API e na tela; confiabilidade e campos ausentes faltam | M6, M13 | API e E2E |
| RF-35 | Classificação híbrida | ⛔ | Sem ocorrência | M6, M10 | Testes |
| RF-36 | Recalcular a cada hora | ⛔ | Sem ocorrência | M6 | Testes |
| RF-37 | 3 falhas suspendem loja | ⛔ | Sem ocorrência | M4, M5 | Tabela |
| RF-38 | Reativação automática da loja | ⛔ | Sem ocorrência | M5 | Tabela |
| RF-39 | Validar oferta a oferta | ⛔ | Sem ocorrência | M5 | Tabela |
| RF-40 | Reativar aprovadas; pendentes por hora | ⛔ | Sem ocorrência | M5 | Clock simulado |
| RF-41 | 3 falhas da oferta: revisão | ⛔ | Sem ocorrência | M5, M10 | Tabela |
| RF-42 | Admin não corrige preço | ⛔ | Não há painel; hoje a correção é no JSON | M10 | Ausência de rota; teste |
| RF-43 | Registrar ações | ⛔ | Sem ocorrência | M10 | Integração |
| RF-44 | 90 + 90 dias | ⛔ | Sem ocorrência | M10 | Clock simulado |
| RF-45 | Registros restritos | ⛔ | Sem ocorrência | M10 | Autorização |
| RF-46 | Login com 2FA obrigatório | ⛔ | Sem ocorrência | M10 | Integração |
| RF-47 | Recuperação por códigos | ⛔ | Sem ocorrência | M10 | Integração |
| RF-48 | 5 códigos de uso único | ⛔ | Sem ocorrência | M10 | Unitário |
| RF-49 | Renovar com 1 restante | ⛔ | Sem ocorrência (C-09) | M10 | Integração |
| RF-50 | Alerta se não renovar | ⛔ | Sem ocorrência | M10 | Integração |
| RF-51 | Bloquear com 5 falhas | ⛔ | Sem ocorrência | M10 | Tabela |
| RF-52 | 15 min | ⛔ | Sem ocorrência | M10 | Tabela |
| RF-53 | Progressivo | ⛔ | Sem ocorrência | M10 | Tabela |
| RF-54 | 30 min, dobra | ⛔ | Sem ocorrência | M10 | Tabela |
| RF-55 | Máximo de 24 h | ⛔ | Sem ocorrência | M10 | Tabela |
| RF-56 | Sucesso zera falhas | ⛔ | Sem ocorrência | M10 | Tabela |
| RF-57 | Alertas 1ª falha, sucesso, 3 em 3 | ⛔ | Sem ocorrência | M10 | Tabela |
| RF-58 | E-mail e Push | ⛔ 🌐 | Sem ocorrência | M10 | Integração |
| RF-59 | Canais alternativos | ⛔ | Sem ocorrência | M10 | Integração |
| RF-60 | Contato adicional | ⛔ | Sem ocorrência | M10 | Integração |
| RF-61 | Validar contato por código | ⛔ 🌐 | Sem ocorrência; SMS tem custo | M10 | Integração |
| RF-62 | Até 2 contatos | ⛔ | Sem ocorrência | M10 | Unitário |
| RF-63 | Eventos por contato | ⛔ | Sem ocorrência | M10 | Integração |
| RF-64 | Contato não acessa painel | ⛔ | Sem ocorrência | M10 | Autorização |
| RF-65 | Código ao próprio contato | ⛔ | Sem ocorrência | M10 | Integração |
| RF-66 | Admin confirma por outro meio | ⛔ | Sem ocorrência | M10 | Integração |
| RF-67 | Confirmar com código de recuperação | ⛔ | Sem ocorrência | M10 | Integração |
| RF-68 | Encerrar todas as sessões | ⛔ | Sem ocorrência | M10 | Integração |
| RF-69 | Reconfigurar 2FA só com suspeita | ⛔ | Sem ocorrência (C-09) | M10 | Integração |
| RF-70 | Detecção automática de invasão | ⛔ | Sem ocorrência (C-09) | M10 | Cenários |
| RF-71 | Ordem: dados, motor, UX | 📋 | Esta matriz segue a ordem; exceções em C-12 | M0 | Revisão |
| RF-72 | PostgreSQL | 🟡 | Esquema, migrações e import/export em `backend/crates/db` (M2); produção lê o arquivo até M3 | M2 | Migrações no CI |
| RF-73 | Neon ou Supabase | 🟡 🌐 | Comparativo e escolha provisória (Supabase), `docs/db/PROVEDOR_BANCO.md`; medição real pendente | M2 | Relatório medido |
| RF-74 | Worker separado | ⛔ | Único binário HTTP, `main.rs` | M4 | Processo próprio |
| RF-75 | Uma loja por vez | ⛔ | Sem ocorrência | M4 | Advisory lock |
| RF-76 | Limite de 1 h | ⛔ | Sem ocorrência | M4 | Simulador |
| RF-77 | Até 2 h no fim da fila | ⛔ | Sem ocorrência | M4 | Simulador |
| RF-78 | Nova tentativa dinâmica | ⛔ | Sem ocorrência | M4 | Simulador |
| RF-79 | Registrar execução | ⛔ | Sem ocorrência | M4 | Integração |
| RF-80 | Fim da fila, 2 h, 3 tentativas | ⛔ | Sem ocorrência | M4 | Simulador |
| RF-81 | Suspender, visível com aviso | ⛔ | Sem ocorrência | M5, M13 | Tabela e E2E |
| RF-82 | Último preço como desatualizado | 🟡 | Rótulo existe para vencido, `BuildPanel.tsx:75`; sem suspensão | M5, M13 | E2E |
| RF-83 | Atualizar tudo ao voltar | ⛔ | Sem ocorrência | M5 | Integração |
| RF-84 | Correspondência com alta confiança | ⛔ | Sem ocorrência | M7 | Conjunto rotulado |
| RF-85 | Incerto fica separado | ⛔ | Sem ocorrência | M7 | Conjunto rotulado |
| RF-86 | Duplicatas na mesma loja | ⛔ | Sem ocorrência | M7 | Conjunto rotulado |
| RF-87 | Pontuação do anúncio | ⛔ | Sem ocorrência | M7 | Unitário |
| RF-88 | Desempate pelo mais barato | ⛔ | Sem ocorrência | M7 | Unitário |
| RF-89 | Publicar cada alteração válida | ⛔ | Catálogo só muda com deploy, `app.rs:43` | M3, M5 | Concorrência |
| DA | Autonomia sem inventar dados | 🟡 | Regra de dados ✅ (`build.rs:80`, `generator.rs:425`); operação ⛔ | M4 a M15 | M15 |
| PT-01 | Capacidade horária | ⛔ | Quantificada em `ARCHITECTURE.md` seção 6 | M4 | Simulador |
| PT-02 | Persistência da fila | 🟡 | Colunas de fila em `stores` e tabela `store_attempts` (M2); uso em M4 | M4 | Matar processo |
| PT-03 | Publicação sem estado parcial | ⛔ | Sem ocorrência | M3 | Concorrência |
| PT-04 | 6 h × 3 falhas | ⛔ | Precedência proposta (P-01) | M5 | Tabela |
| PT-05 | Sem valor fictício | 🟡 | Preço ausente ✅; frete e campos novos a fazer | M5, M11 | Propriedade |
| PT-06 | Pontuação e limiar | ⛔ | Sem ocorrência | M7 | Conjunto rotulado |
| PT-07 | Histórico sem confundir preço antigo | ⛔ | Sem ocorrência | M6 | Propriedade |
| PT-08 | Hospedagem | 🌐 | Avaliada, `ARCHITECTURE.md` seções 7 e 9 e `docs/db/PROVEDOR_BANCO.md`; teto de R$ 50 (C-10) | M2, M4 | Medição real |
| PT-09 | Integração verificada | 🌐 | Nenhuma confirmada | M8 | Termos arquivados |
| PT-10 | Observabilidade | 🟡 | `/health` e logs; sem alerta; A-08 | M9 | Falhas simuladas |
| CA-01 | Atualização sem intervenção | ⛔ 🌐 | Manual | M8, M15 | 30 dias |
| CA-02 | Loja indisponível não bloqueia | ⛔ | Sem coleta | M4 | Simulador |
| CA-03 | Falhas transitórias recuperadas | ⛔ | Sem coleta | M4, M5 | Falhas simuladas |
| CA-04 | Oferta inválida não contamina | 🟡 | Motor recusa esgotada, sem estoque e vencida em 7 dias; bancada avisa; A-05 segue | M5, M11 | Propriedade |
| CA-05 | Preço e histórico preservados | ⛔ | Sem histórico | M6 | Propriedade + backup |
| CA-06 | Duplicatas com cautela | ⛔ | Sem ocorrência | M7 | Conjunto rotulado |
| CA-07 | Publicação incremental | ⛔ | Só deploy | M3 | Concorrência |
| CA-08 | Worker recupera estado | ⛔ | Sem worker | M4 | Matar processo |
| CA-09 | Acompanhar e configurar | ⛔ | Sem ocorrência | M12 | E2E |
| CA-10 | Problemas críticos comunicados | ⛔ | Sem alerta | M9 | Falhas simuladas |
| CA-11 | Sem operador diário | ⛔ | Rotina semanal manual | M15 | 30 dias |

**Totais das 89 decisões (atualizado em 02/11/2026, fim de M1 e M2):** 0 corretas · 10 parciais · 5 contradizem o requisito · 73 não implementadas · 1 regra de processo. Dessas, 6 também dependem de serviço externo. **Nenhuma decisão RF está integralmente cumprida hoje.** Os pontos sólidos do código sustentam partes de várias delas.

**O que precisa ser preservado do código atual:** compatibilidade e finanças como estados separados (`build.rs:15-41`), preço ausente diferente de zero (`generator.rs:425`), centavos inteiros, moedas sem mistura (`price.rs:20-23`), ordem determinística (`ranking.rs`), limite de concorrência (`limits.rs`) e catálogo inválido impedindo a subida (`main.rs:39-41`). Esses pontos sustentam partes de RF-03, 04, 33, DA e PT-05.

## 4. Pendências do proprietário por fase

| Antes de | Decisões |
| --- | --- |
| **M1** | ~~C-02 (preços atuais), C-12 (exceções à ordem), C-13 (89/90 e roadmap)~~ respondidas em 02/11/2026 |
| **M2** | ~~C-10 (teto de custo)~~ respondida em 02/11/2026 |
| **M4** | C-01 (significado de "a cada hora"), C-14, C-15 |
| **M5** | C-03, C-05, C-06 |
| **M7** | C-07 |
| **M10** | C-09 |
| **M11** | C-04 |
| **M12** | C-08 |
| **M14** | C-11 |

## 5. Custos e dependências externas previstos

**Teto (C-10, 02/11/2026):** R$ 50/mês para toda a infraestrutura antes de haver receita, com prioridade para serviços gratuitos. Nenhum serviço pago é contratado sem autorização.

| Item | Quando | Custo | Situação |
| --- | --- | --- | --- |
| Banco | M2 | R$ 0 no início (RF-73) | Limite real a medir |
| Execução do worker | M4 | **Provavelmente pago e baixo;** ver `ARCHITECTURE.md` seção 7 | Preços de fontes secundárias: confirmar |
| Provedor de e-mail | M10, M12 | A verificar | Não selecionado |
| SMS, se usado em RF-61 | M10 | Pago | Evitável com C-09 |
| Web e banco sem sono | **Antes do primeiro anúncio** | Pago | C-10 |
| Domínio | M14 | Pago | `montae.site` sem resolução |
| Jurídico e contábil | M12, M14 | Pago | LGPD, afiliados |
| Programas de afiliados | M8 | Sem custo; aprovação de terceiros | **Bloqueio mais importante** |
