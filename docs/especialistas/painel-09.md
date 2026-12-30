## Painel 09 — Engenharia, performance e infraestrutura

### Especialistas
- Rafael Okada — engenheiro Rust/axum, 8 anos em motores de busca combinatória e APIs de baixa latência.
- Bianca Torres — engenheira React/Vite, especialista em code-splitting, prerender e React Router 7.
- Diego Albuquerque — especialista em hospedagem grátis (Render, Cloudflare Pages/Workers, Fly, Oracle Free), cicatrizes de limites escondidos.
- Júlia Menezes — Web Performance, mede LCP/INP em celular Android de entrada no 4G brasileiro.
- Tiago Brandão — engenheiro de confiabilidade (SRE), foco em "o que quebra sozinho quando ninguém olha".
- Camila Rocha — CI/CD, GitHub Actions, testes flakey e custo de minutos.
- Henrique Lacerda — acessibilidade técnica (WCAG 2.2, axe, leitores de tela).
- Marina Couto — arquiteta de "site estático + API opcional", pré-cálculo e cache em CDN.
- Paulo Sena — revisor de manutenção para dev solo: complexidade, dívida técnica, docs.
- Larissa Mota — segurança de cadeia de suprimentos (Actions, segredos, dependências).

### Achados (fatos)
- **Latência local da recomendação** (release build, máquina de 4 núcleos, medida hoje com curl): 110–170 ms por pedido; p50 155 ms com `config_page_size=10&review_page_size=10` (o que o site pede, `frontend/src/pages/Budget.tsx:29,70-72`). Modo Seguro sai em 30–50 ms. 16 pedidos simultâneos: 165–708 ms, ~20 pedidos/s no total. A CPU do Render grátis não aparece na página de preços e `docs/DEPLOY_RENDER.md:106-109` admite que isso "ainda não foi medido no Render". **Estimativa** do painel: algo entre 0,5 e 2 s por pedido lá.
- **Resposta grande**: sem paginação, a recomendação tem 440–590 KB. Com a página de 10 itens são 310 KB crus, ou 21 KB com gzip. A R$ 3.000 o motor acha 3.923 montagens e 43.669 "candidatas a revisão", e bate no teto (`limit_reached: true`, `DEFAULT_MAX_COMBOS = 50_000` em `crates/core/src/mounting/generator.rs:36`). A amostra da home pede 1 item e mesmo assim recebe 91 KB crus (9 KB gzip), por causa de `picks`, `next_upgrade`, `pix_upgrade` e `cheapest_within_budget`.
- **Trocar de página recalcula tudo**: a API não guarda nada em memória entre pedidos (nenhum cache em `backend/src/api/`). Cada clique de página na lista roda o motor de novo (~110 ms locais). Gzip só existe no Nginx (`frontend/nginx.conf:26-30`). A recomendação é POST, então nenhuma CDN guarda a resposta.
- **Limites do Render Hobby** ([pricing](https://render.com/pricing), [free](https://render.com/docs/free)): 5 GB de banda por mês (o site estático do Render também conta), 500 minutos de build por mês e 750 horas de instância. O serviço dorme depois de 15 min, e dormindo o `/robots.txt` responde "disallow all". A página não proíbe nem libera ping para manter acordado.
- **Cada atualização de preço recompila o Rust com LTO completo** no Render: `codegen-units=1, lto=true` em `backend/Cargo.toml`, o catálogo vai dentro da imagem e `render.yaml` publica com `autoDeployTrigger: checksPass`. Com duas coletas por semana (`atualizar-precos.yml:8`), isso consome minutos de build e cada uma termina num deploy.
- **Canonical, og:image e JSON-LD apontam para `montae.onrender.com`** (`frontend/dist/index.html`; `frontend/guides/render.ts:192` `DEFAULT_SITE_URL`). `Dockerfile.render` deixa `VITE_SITE_URL` vazio. O domínio montae.site existe, mas o Google está sendo ensinado a indexar o subdomínio do Render.
- **A home depende da API**: `Home.tsx:20-27` pede uma recomendação de R$ 5.000 e o catálogo inteiro (162 KB crus, 22 KB gzip). Toda visita à home acorda o servidor e gasta CPU. Com o servidor dormindo, a amostra fica como placeholder por até 90 s (`api/endpoints.ts:7`).
- **O frontend está razoável**: a home é pré-renderizada com o `<h1>` no HTML (LCP é texto). Todo o JS soma 183 KB gzip, e a entrada leva 80,6 KB (index) + 34 KB (runtime) gzip, mais 14 modulepreloads e 6 CSS. As fontes usam `font-display: swap` com `unicode-range`. 107 páginas HTML estáticas no `dist`.
- **O repositório é público** (`api.github.com/repos/lucaas-d3v/montae` → 200). O comentário de `ci.yml:3-6`, "repositório privado... US$ 12/mês", está desatualizado: em repositório público, os minutos de runner padrão são grátis. Por outro lado, o GitHub desliga workflows agendados de repositório público depois de 60 dias sem atividade.
- **O health não alerta preço vencido para quem olha só o status**: responde 200 com `"status":"degraded"` quando os preços vencem (`backend/src/api/app.rs:252-262`). Para o health check do Render isso é certo, porque evita reinícios em loop. Um monitor que olha só o código HTTP nunca dispara. Hoje: `"status":"ok","prices":{"state":"aging","aging":14,...}`.
- **A coleta automática está travada por um teste que lê o catálogo real**: `tools/test_precos.py:44-48`, com data fixa 2027-01-10. Ele falhou no branch de 28/12 e nenhum PR saiu (DOSSIÊ).
- **Cadeia de suprimentos**: as Actions são fixadas por tag, e `dtolnay/rust-toolchain@master` é um branch mutável em 4 workflows (`ci.yml:34,89`, `atualizar-precos.yml:48`, `precos.yml:28`, `dependencias.yml:44`). Os segredos de AliExpress, Shopee e ML entram só no `ofertas.yml`, que roda por agenda ou dispatch, nunca em `pull_request`. Não há Dependabot. Existe o `dependencias.yml` caseiro com `cargo-audit`.
- **Tamanho do código para um dev solo**: o backend tem 10,3 mil linhas de Rust (`generator.rs` sozinho tem 1.603). O módulo `crates/core/src/py/` tem ~1.100 linhas que reimplementam `json`, `datetime` e `repr` do CPython (`py/json.rs:1-5`), herança do port do Python. Frontend: 10,5 mil linhas, mais 4 mil de testes. Docs: 3,9 mil linhas.
- **A11y já tem rede de proteção**: axe roda com `wcag22aa` no E2E (`frontend/e2e/visual-a11y.spec.ts:56`). O aviso "Acordando o servidor" usa `role="status"` (`components/WakingNotice.tsx:13`).
- **Cloudflare Pages grátis** ([limites](https://developers.cloudflare.com/pages/platform/limits)): 500 builds por mês, 20 mil arquivos, 100 regras em `_headers`, `_redirects`. A página de limites não põe teto em banda ou pedidos estáticos. Workers grátis têm limite de CPU de poucos ms por pedido, e o motor gasta 30–170 ms.

### Debate (resumo)
1. **Manter a API acordada: ping, plano pago ou Oracle?** Tiago defendeu um monitor externo grátis batendo em `/health` a cada 10 min: as 750 h cobrem um serviço 24/7 (744 h num mês de 31 dias), e o mesmo monitor vira o alerta. Diego lembrou que o Render não proíbe por escrito, mas é zona cinzenta, e que o Starter de US$ 7 (0,5 CPU) resolve de vez. Paulo vetou a Oracle Free: VM para manter, patch de sistema, risco de recuperação de instância ociosa, tudo para um dev sem tempo. **Fechado:** ping externo agora, e pagar o Render só quando a renda de afiliado passar de ~R$ 100/mês ou o p95 medido passar de 3 s.
2. **Site estático: Render Static ou Cloudflare Pages?** Bianca queria o Render Static, que `docs/DEPLOY_ESTATICO.md` já detalha e o E2E já testa (`e2e/static-site.spec.ts`). Diego e Júlia mostraram que os 5 GB/mês do Hobby somam site e API: com ~300–400 KB por primeira visita (JS + fontes + dados, estimativa), dá ~13–16 mil primeiras visitas por mês antes de cobrar US$ 0,15/GB. O Cloudflare tem PoP no Brasil e não põe teto de banda na página de limites. **Fechado:** Cloudflare Pages no domínio montae.site, reaproveitando as tabelas do guia como `_headers`. O Render Static fica como plano B, porque o código serve aos dois.
3. **Pré-calcular as recomendações?** Marina propôs uma grade estática (orçamento de R$ 100 em R$ 100 × Seguro/Econômico × PIX × uso), com a API só para "a partir de peças". Paulo e Rafael foram contra: seriam ~1.100+ arquivos que mudam todo dia com o relógio de validade, duas fontes da verdade e divergência entre a grade e a API. **Fechado:** pré-calcular só o que já é fixo, ou seja, a amostra da home e o snapshot do catálogo, pelo mecanismo que já captura os guias (`frontend/scripts/capture-guides.sh`). A grade completa fica para depois, e só se a medição no Render mostrar lentidão.
4. **Emagrecer a resposta ou guardar em memória?** Bianca queria baixar `PAGE_SIZE` de 10 para 5. Rafael mostrou que o custo é o motor (~110 ms com 1 item contra 135 ms com 10), não o JSON, e propôs memoizar no processo. Paulo exigiu nenhuma dependência nova e teto de memória. **Fechado:** um `HashMap` com teto, chave (corpo + página + dia do relógio) e limpeza ao trocar de dia. Paginar vira barato. A lista de revisão passa a pedir 1 item até a pessoa abri-la.
5. **Remover o módulo `py/`?** Paulo quis remover: são 1.100 linhas imitando o CPython. Rafael e Camila lembraram que as mensagens de `VALIDATION_ERROR` fazem parte do contrato (`docs/API_CONTRACT.md`) e dos testes. A troca é semana+ de trabalho e não traz renda. **Fechado:** não remover agora. Registrar como dívida no BACKLOG. Votação 3 SIM / 6 NÃO / 1 ABST, por isso não virou proposta.
6. **Onde gastar o pouco tempo do dono?** Henrique e Júlia concordaram que o frontend já está acima da média (prerender, axe, fontes certas) e que mexer em bundle agora rende pouco. O consenso foi que a infra está **bem feita, mas configurada para o endereço errado e dormindo**, e é isso que custa tráfego.

### Propostas

#### P09-01 — Monitor externo que mantém a API acordada e avisa quando o preço vence
- Tipo: ADICIONAR
- O quê: criar um monitor grátis (ex.: cron-job.org ou UptimeRobot; conferir os termos do plano grátis para uso comercial) chamando `https://<api>/health` a cada 10 min, com **checagem de palavra-chave** `"status":"ok"` e alerta por e-mail. Um único monitor resolve o sono e o alerta de "degraded".
- Por quê: o serviço dorme depois de 15 min e volta em ~1 min. Quem entra pelo Google e clica em "Montar" espera um minuto e desiste. O health devolve 200 mesmo com preço vencido (`app.rs:252-262`), então só a palavra-chave pega a data de ~21/01.
- Esforço: P. Quem faz: dono.
- Risco/contra: o Render pode passar a tratar ping como abuso. As 750 h ficam quase todas gastas, então um segundo web service grátis dormiria mais.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1 (Diego se absteve: prefere pagar US$ 7 para não depender de zona cinzenta).

#### P09-02 — Apontar montae.site e corrigir canonical, og e sitemap
- Tipo: MUDAR
- O quê: definir `VITE_SITE_URL=https://montae.site` no build que serve o site (hoje vazio em `Dockerfile.render`) e trocar `DEFAULT_SITE_URL` em `frontend/guides/render.ts:192`. Depois, `SITE` em `tools/indexnow.py` e o sitemap no Search Console.
- Por quê: as 107 páginas declaram `montae.onrender.com` como canônico. Todo link e toda indexação vão para um domínio que o dono não controla e que responde "disallow all" dormindo.
- Esforço: P. Quem faz: ambos (DNS e painel são do dono).
- Risco/contra: enquanto o DNS propaga, há duas cópias. O canonical resolve, mas é preciso conferir com o checklist de `DEPLOY_ESTATICO.md`.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P09-03 — Site estático no Cloudflare Pages, API no Render
- Tipo: MUDAR
- O quê: publicar `frontend/dist` no Cloudflare Pages em montae.site, com `VITE_API_BASE` = URL da API. Transformar as tabelas de headers de `DEPLOY_ESTATICO.md` num `frontend/public/_headers` versionado. Na API, `MONTADOR_CORS_ORIGINS=https://montae.site`. Manter o Render só como API.
- Por quê: as páginas abrem na hora e o `robots.txt` é sempre o do site. Sai do teto de 5 GB/mês do Hobby. O código já suporta esse formato (E2E `static-site.spec.ts`).
- Esforço: M. Quem faz: ambos.
- Risco/contra: o comportamento do Cloudflare em `/pagina` → `pagina.html` e no `404.html` precisa ser conferido com os `curl` do guia. O 429 do Nginx chega sem CORS (limite já documentado). O dono passa a ter mais um painel.
- Votos do painel: SIM 8 / NÃO 1 / ABST 1 (Bianca votou NÃO: o Render Static já está documentado e testado, e trocar de fornecedor custa uma noite; Paulo se absteve).

#### P09-04 — Home e catálogo sem chamar a API
- Tipo: MUDAR
- O quê: capturar no build a amostra de R$ 5.000 da home e o snapshot de `/api/v1/catalog/components`, como `capture-guides.sh` já faz com os guias. Servir esse snapshot como JSON com hash e injetar a amostra no HTML pré-renderizado. A API fica só para montar.
- Por quê: hoje cada visita à home acorda o servidor e baixa 22 KB gzip de catálogo mais 9 KB de recomendação (`Home.tsx:20-27`). Com a API dormindo, o "PC de exemplo", a prova de valor da página, some por até 90 s.
- Esforço: M. Quem faz: código.
- Risco/contra: a amostra envelhece entre builds. Por isso o build diário da P09-07 precisa existir, ou a data do preço exibida fica errada.
- Votos do painel: SIM 9 / NÃO 1 / ABST 0 (Paulo votou NÃO: mais um artefato capturado para manter).

#### P09-05 — Cache em memória das recomendações
- Tipo: ADICIONAR
- O quê: no handler de `/api/v1/mount/recommend`, guardar o resultado do motor num `HashMap` com teto (ex.: 256 entradas, limpo ao trocar o dia do `clock`). A chave é o corpo normalizado, sem a página, e a paginação passa a fatiar o resultado guardado. Nenhuma crate nova.
- Por quê: o motor custa ~110 ms locais e cada clique de página recalcula tudo. No Render, numa CPU menor, isso é a diferença entre "instantâneo" e "travou". Orçamentos redondos (R$ 2.000, 3.000, 4.000, 8.000 nos atalhos da home) se repetem muito.
- Esforço: M. Quem faz: código.
- Risco/contra: memória em 512 MB. Uma resposta crua chega a 590 KB, então o teto precisa ser medido (256 × ~0,6 MB ≈ 150 MB no pior caso; guardar a estrutura, não o JSON). Se a chave errar, aparece um resultado de outro pedido, por isso o caso de teste é obrigatório.
- Votos do painel: SIM 8 / NÃO 1 / ABST 1 (Marina votou NÃO: preferia a grade estática; Henrique se absteve).

#### P09-06 — Lista de revisão sob demanda
- Tipo: MUDAR
- O quê: em `Budget.tsx`, pedir `review_page_size=1` (o mínimo do contrato, `API_CONTRACT.md:223-225`) até a pessoa abrir a lista de "revisar". Só então pedir a página de 10.
- Por quê: a lista de revisão tem 43.669 itens e metade dos 310 KB crus de cada resposta (`review_candidates` com 258 KB num pedido sem paginação). Isso pesa no 4G e na banda do Render.
- Esforço: P. Quem faz: código.
- Risco/contra: abrir a lista vira um segundo pedido. Com a P09-05 ele sai do cache.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1 (Rafael se absteve: o ganho principal vem da P09-05).

#### P09-07 — Destravar a coleta automática e publicar sozinha todo dia
- Tipo: MUDAR
- O quê: fazer `tools/test_precos.py` usar um catálogo de fixture copiado para um diretório temporário, não o `data/catalog.json` real. Depois, um build diário do site estático (cron no GitHub, grátis em repo público) para renovar as datas e a amostra.
- Por quê: sem isso, por volta de 21/01 o site para de recomendar (DOSSIÊ). É a falha mais cara do projeto e se resolve em horas.
- Esforço: P. Quem faz: código. Juntar o PR semanal é do dono.
- Risco/contra: o teste com fixture deixa de pegar mudanças de formato do catálogo real. Por isso convém manter um teste de esquema separado.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P09-08 — Medir no Render de verdade e definir quando pagar
- Tipo: ADICIONAR
- O quê: com a API acordada, rodar 20 pedidos de R$ 3.000 Econômico e 4 simultâneos (os mesmos `curl` deste painel) contra o Render. Anotar p50 e p95 e a fila de 503 em `docs/DEPLOY_RENDER.md`. Regra escrita: p95 acima de 3 s ou renda acima de ~R$ 100/mês → Starter de US$ 7.
- Por quê: hoje a decisão de infra é chute (`DEPLOY_RENDER.md:106-109`). Localmente são 155 ms. A estimativa para 0,1 CPU é de 0,5 a 2 s, e o painel não sabe qual lado vale.
- Esforço: P. Quem faz: ambos.
- Risco/contra: a CPU compartilhada varia. Medir em três horários.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P09-09 — Fixar as Actions por SHA e ligar o Dependabot só para Actions
- Tipo: MUDAR
- O quê: trocar `dtolnay/rust-toolchain@master` e as demais tags por SHA com comentário da versão. Criar `.github/dependabot.yml` só com `package-ecosystem: github-actions`, mensal.
- Por quê: `@master` é um branch mutável que roda em workflows com `contents: write` e `pull-requests: write` (`atualizar-precos.yml:11-16`). Um commit malicioso ali alcança o repositório e o `GH_TOKEN`.
- Esforço: P. Quem faz: código.
- Risco/contra: ruído de PRs do Dependabot. Mensal e só Actions mantém isso em ~1 PR por mês.
- Votos do painel: SIM 9 / NÃO 1 / ABST 0 (Paulo votou NÃO: SHA dificulta a leitura, e ele aceitaria só trocar `@master` por `@v1`).

#### P09-10 — Conferir os minutos de build do Render antes que acabem
- Tipo: MUDAR
- O quê: depois de duas atualizações de preço, ver no painel do Render quantos minutos cada deploy gastou. Se passar de ~100 min/mês, usar perfil de release mais leve no Render (`lto = "thin"`, `codegen-units = 16`, como o CI já faz em `ci.yml:83-86`) e medir de novo a latência.
- Por quê: o catálogo está dentro da imagem, então cada preço novo recompila Rust com LTO completo. O Hobby dá 500 min/mês, e depois disso cobra.
- Esforço: P. Quem faz: ambos.
- Risco/contra: o LTO thin pode deixar o motor alguns % mais lento. Por isso medir com a P09-08.
- Votos do painel: SIM 8 / NÃO 0 / ABST 2 (Henrique e Júlia, fora da área).

#### P09-11 — Atualizar o comentário de custo do CI e proteger as rotinas agendadas
- Tipo: MUDAR
- O quê: corrigir `ci.yml:3-6` (o repo é público, os minutos são grátis), deixar de economizar E2E por medo de cota e documentar que o GitHub desliga workflows agendados depois de 60 dias sem atividade. O alerta do monitor (P09-01) cobre esse caso.
- Por quê: decisões de CI estão sendo tomadas com base num custo que não existe. Se as rotinas desligarem em silêncio, a coleta e o aviso de validade param juntos.
- Esforço: P. Quem faz: código.
- Risco/contra: se o repo voltar a ser privado, a conta muda.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1 (Henrique).

### O que o painel NÃO promete
- Nada aqui gera renda sozinho. A infra só garante que a visita do Google encontre o site acordado, no domínio certo e com preço válido. A renda depende dos links de afiliado (outros painéis).
- Os números do Render são estimativas até a P09-08 rodar. O painel não mediu a produção (bloqueada aqui).
- Ficar 100% grátis tem prazo: com tráfego real, os US$ 7/mês do Render ou um limite do Cloudflare aparecem. O painel prefere avisar isso agora a vender "custo zero para sempre".
