## Painel 05 — Confiança do consumidor, segurança e jurídico

### Especialistas
- Dra. Helena Bastos — advogada consumerista, 15 anos de contencioso CDC e ex-assessora de Procon; foco em responsabilidade de quem recomenda.
- Rafael Ito — consultor de LGPD e encarregado (DPO) terceirizado; especialista em medição sem cookie.
- Marcos Vilar — investigador de golpes de marketplace, ex-moderador de fórum de hardware; viu centenas de Xeon/X99 "recondicionados".
- Patrícia Nogueira — contadora de comércio exterior para pessoa física (Remessa Conforme, ICMS, reforma tributária).
- Jorge Albuquerque — técnico de RMA, 10 anos em assistência de peças importadas e kits chineses.
- Dra. Camila Reis — pesquisadora de confiança em sites desconhecidos (sinais de credibilidade, Reclame Aqui, testes com usuários).
- Bruno Sato — ex-gerente de programa de afiliados; especialista em transparência e neutralidade de ranking.
- Lívia Monteiro — engenheira de segurança de aplicação web (redirect, headers, abuso, tráfego inválido).
- Rosa Teixeira — ombudsman do iniciante; conduz testes com gente que nunca montou PC.
- Dr. Eduardo Lins — advogado de termos de uso e responsabilidade civil por informação técnica.

### Achados (fatos)
- **O modo padrão é o Econômico** (`frontend/src/lib/url.ts:36`, `safe: false`). Pela API local, de R$ 1.000 a R$ 1.500 as **únicas** opções são o kit i5-3470 + H61 (R$ 848,08 e R$ 914,07). O risco do kit diz: "vendedor nota 2,7 de 5 [...] com aviso de que não responde", garantia de 3 meses e peças "novas ou usadas?" (`data/catalog.json`, kit `kit-i5-3470-h61-8gb`). Em R$ 2.000 Econômico, a única opção é o mesmo kit com uma RX 580. O modo Seguro não tem nada abaixo de R$ 1.877,80.
- A API já calcula a alternativa sem risco (`without_risk`): R$ 1.736,12 para quem pediu R$ 1.000 e R$ 2.858,36 para quem pediu R$ 2.000 (POST /api/v1/mount/recommend). O frontend só mostra isso **dentro** da caixa de risco (`PickSheet.tsx:233-237`).
- **A caixa de risco vem depois das linhas com os botões de compra.** A ordem em `PickSheet.tsx:212-243` é barra de preço → aviso dos botões → linhas (com Amazon/Shopee) → "Sai barato porque tem risco" → total. A aba tem o selo "Tem risco" (`Picks.tsx:48-50`), mas o texto do risco só aparece abaixo dos botões.
- **Na linha do kit, os botões de afiliado buscam outro anúncio.** `kitQuery` monta "Kit Core i5-3470 Placa H61…" (`pickSummary.ts:56-58`), e a `Row` usa isso como busca na Amazon/Shopee (`PickSheet.tsx`, `const query = kitSearch ?? …`). A pessoa sai de um anúncio que o site avaliou (vendedor, nota, garantia) para uma lista de vendedores que ninguém avaliou. O risco escrito continua falando do vendedor da KaBuM!. Esses botões têm mais destaque que "visto na" (`docs/AFFILIATES.md`, seção "Busca em outras lojas").
- O texto do risco do i5-3470 só cita o Windows 11. As atualizações gratuitas do Windows 10 (ESU) foram estendidas até 12/10/2027 e exigem inscrição ([Tom's Hardware](https://tomshardware.com/software/windows/microsoft-extends-free-windows-10-security-updates-for-a-second-year), [Microsoft](https://www.microsoft.com/en-us/windows/extended-security-updates)). Esse PC fica sem Windows com suporte em menos de 10 meses.
- **O imposto está certo para hoje.** `tools/ofertas.py:41-59` usa 0% federal até US$ 50, 60% menos US$ 30 acima disso e ICMS de 20%, a regra que vale desde 12/05/2026 ([InfoMoney](https://www.infomoney.com.br/minhas-financas/fim-da-taxa-das-blusinhas-veja-o-que-muda-nas-compras-internacionais/)). Mas a CBS (LC 214/2025) deve passar a cobrar compras de até US$ 50 em 2027, com alíquota ainda em definição; a estimativa do governo é de 8,8% ([Tecnoblog](https://tecnoblog.net/noticias/compras-de-ate-us-50-devem-voltar-a-pagar-imposto-federal-em-2027/)). A função calcula "uma compra internacional com só este item" (`ofertas.py:53`). Vários importados num pedido só passam de US$ 50, e nada avisa isso.
- O aviso de imposto e prazo só existe para o AliExpress (`storeSearch.ts`, `importNote`). A busca da Shopee também traz vendedores do exterior, sem aviso.
- **A página de afiliados afirma neutralidade total:** "Ele não sabe quais lojas pagam comissão nem quanto pagam" (`pages/Affiliates.tsx`). Se o dono priorizar lojas que pagam, a frase fica falsa, e isso é publicidade enganosa por afirmação (CDC art. 37 §1º).
- **Os botões de busca não passam pelo `/r/`.** São contados só pelo evento GoatCounter `procurar-na-loja` (`lib/analytics.ts`), que não dispara com DNT/GPC. A página de privacidade descreve isso corretamente (`Privacy.tsx`, seção "lojas").
- **O `GET /r/` não tem limite de taxa.** A chave do `limit_req` é vazia para tudo que não é o POST de recomendação (`frontend/nginx.conf:46-51`). O log do clique não tem IP (`backend/src/api/offer.rs:47-57`), então não dá para separar clique de robô. O teste de redirecionamento aberto passou: `/r/https%3A%2F%2Fevil.com` e `/r/..%2F..%2Fetc` → 404 (testado na API local). O `robots.txt` bloqueia `/r/` (`frontend/dist/robots.txt`).
- **Headers:** há CSP, `nosniff`, `Referrer-Policy` e `frame-ancestors 'none'` (`nginx.conf:64-67`). Não há HSTS nem `Permissions-Policy`.
- **Identidade:** o contato é um Gmail pessoal marcado "Provisório" (`lib/contact.ts`). A privacidade diz "pessoa física, no Brasil", sem nome. Não existe página de termos (`app/router.tsx:17-36`).
- **Base jurídica:** no AREsp 1.225.274 (Buscapé), o STJ afastou a responsabilidade do buscador pela falha da loja porque ele não intermedeia a venda nem o pagamento ([Migalhas](https://www.migalhas.com.br/quentes/281104/buscape-nao-e-responsavel-por-problema-em-compra-de-produto-que-indicou)). O Montaê está na mesma posição enquanto não intermediar pagamento nem "garantir" vendedor.
- As notas de vendedor dos kits são de 22/12/2026, e nenhum processo volta a conferi-las. O preço envelhece com 7 dias e sai com 30 (`Method.tsx`). A nota do vendedor não envelhece.

### Debate (resumo)
1. **Modo padrão.** Rosa e Camila queriam o Seguro como padrão: quem nunca montou PC não lê "kit com risco" como "pode não ligar". Bruno e Helena foram contra. No Seguro, quem pede R$ 1.000 ou R$ 1.500 recebe "nada cabe" e vai embora. Helena acrescentou que o risco está escrito, e esconder a opção barata também tira escolha do consumidor. **Fechamento:** o Econômico continua padrão. Quando *todas* as opções forem kit com risco, a alternativa sem risco sobe para o topo com o mesmo peso visual (P05-03). Rosa aceitou; Camila ficou na abstenção.
2. **Botões de afiliado na linha do kit.** Bruno defendeu manter, porque é ali que o clique acontece. Marcos e Jorge mostraram que a busca "Kit i5-3470 H61" na Shopee/AliExpress é justamente onde aparecem chipset reciclado, pente "8 GB" que é 4 GB e CPU remarcada. Disseram que o site estaria empurrando a pessoa do anúncio avaliado para o não avaliado, e cobrando comissão por isso. Helena: é aí que a tese do "só indiquei" fica fraca, porque o site escolheu o termo de busca. **Fechamento:** os botões saem da linha do kit e ficam nas peças avulsas (P05-02). Bruno votou NÃO: o kit é o único item barato com clique.
3. **Termos de uso com limitação de responsabilidade.** Eduardo queria cláusula de "não nos responsabilizamos por…". Helena respondeu que, se houver relação de consumo (serviço gratuito com remuneração indireta por comissão), a cláusula que exonera é nula (CDC art. 25 e art. 51, I) e ainda passa má impressão. **Fechamento:** a página de termos define o *escopo* do que o site confere e aponta para "Como funciona", sem cláusula exculpatória (P05-09).
4. **"Priorizar lojas que pagam".** Bruno: priorizar loja é legítimo na escolha de *qual oferta mostrar para a mesma peça* com preço praticamente igual, e na decisão de *quais lojas cadastrar*. Nunca na nota, na compatibilidade ou na ordem das montagens. Rosa e Camila aceitaram, desde que a página diga isso antes de a regra entrar no ar. **Fechamento:** P05-08, desempate de até 2% ou R$ 10 (o que for menor), divulgado.
5. **Kit i5-3470 com Windows sem futuro.** Rosa queria tirar o kit. Marcos e Jorge preferiram mantê-lo, porque é o único PC abaixo de R$ 1.000 e roda Linux bem, com o aviso corrigido. **Fechamento:** fica, com o texto atualizado (P05-05). Rosa votou NÃO.
6. **Renomear "Seguro"** (Eduardo: sugere garantia). Rosa e Camila: a dica de `BudgetForm.tsx:16` basta. Não renomear.

### Propostas

#### P05-01 — Risco antes do primeiro botão de compra
- Tipo: MUDAR
- O quê: no `PickSheet`, quando `config.kit.risks` existir, renderizar a caixa "Sai barato porque tem risco" logo após a `PriceBar`, antes de `buttonsNote` e das linhas, e repetir o `risk_summary` numa linha curta perto do total.
- Por quê: hoje a pessoa vê "Shopee/Amazon" antes do aviso (`PickSheet.tsx:212-243`). Aviso que vem depois do clique não conta como informação "prévia e adequada" (CDC art. 6º, III, e art. 31) e é a primeira coisa que um Procon olharia.
- Esforço: P. Quem faz: código.
- Risco/contra: pode reduzir cliques nos kits. É a perda certa.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P05-02 — Linha do kit sem busca em marketplace
- Tipo: REMOVER
- O quê: na linha `kit === 'lead'`, não mostrar os botões de `searchStores()`. Fica só o link `/r/` do anúncio avaliado ("Ver o anúncio avaliado na KaBuM!") e a nota "Outros kits com o mesmo nome têm outros vendedores e outros riscos". Nas peças avulsas, nada muda.
- Por quê: a busca "Kit Core i5-3470 Placa H61…" (`pickSummary.ts:56`) leva a vendedores que ninguém avaliou, enquanto o texto do risco descreve outro vendedor. É o caminho mais curto para prejuízo de verdade (CPU remarcada, placa reciclada, RAM falsa) e enfraquece a defesa "só indiquei" (AREsp 1.225.274), porque o site escolheu o termo de busca.
- Esforço: P. Quem faz: código.
- Risco/contra: perde o clique de afiliado mais provável na faixa de R$ 1.000. Não temos dado de quanto isso rende hoje.
- Votos do painel: SIM 8 / NÃO 1 / ABST 1 — Bruno votou NÃO (prefere manter com checklist). Lívia se absteve (fora da área dela).

#### P05-03 — Alternativa sem risco no topo quando só sobram kits
- Tipo: MUDAR
- O quê: se todas as `picks` tiverem `kit.risks`, o `RecommendResults` abre com um bloco de duas colunas de mesmo peso: "Mais barato, com risco: R$ 848" e "Sem risco: R$ 1.736 (+R$ 888)". O segundo usa o `without_risk` que a API já devolve e linka "Ver esse PC". Sem mudar a API.
- Por quê: de R$ 1.000 a R$ 2.000 o iniciante só vê kits com vendedor nota 2,7. O dado já existe e hoje fica escondido dentro da caixa de risco. Isso preserva a conversão do Econômico e dá a escolha informada.
- Esforço: P. Quem faz: código.
- Risco/contra: a alternativa estoura o orçamento, e alguém pode ler como "empurrar mais caro". O texto tem de dizer quanto passa.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1 — Camila se absteve (preferia o Seguro como padrão).

#### P05-04 — Checklist "antes de pagar" para vendedor parceiro e importado
- Tipo: ADICIONAR
- O quê: um bloco fixo de 5 itens (`features/catalog/BuyChecklist.tsx`), mostrado onde há `sold_by: partner`, kit ou botão de busca:
  1. nota do vendedor e número de vendas;
  2. "novo" escrito no anúncio;
  3. garantia por escrito e de quem é;
  4. prazo e imposto, se vier de fora;
  5. gravar a abertura da caixa e abrir disputa dentro do prazo da plataforma.
  Para Xeon/X99, um item extra: conferir no CPU-Z se o modelo bate e se não é amostra ES/QS. Repetir na página `/afiliados#compra`.
- Por quê: o site manda gente para marketplace por desenho (modo Econômico). Hoje o único conselho é "olhe a avaliação do vendedor" (`pickSummary.ts:156`). Marcos e Jorge: quase todo RMA perdido de kit chinês é falta de prova (vídeo) ou disputa aberta fora do prazo.
- Esforço: M. Quem faz: código (texto revisado pelo dono).
- Risco/contra: mais texto na folha. Por isso fica recolhido ("Antes de pagar: 5 coisas") com um toque.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1 — Lívia se absteve.

#### P05-05 — Texto do risco do i5-3470 com o fim do Windows 10
- Tipo: MUDAR
- O quê: em `data/catalog.json`, trocar "O Windows 11 não aceita esse processador" por: "O Windows 11 não aceita esse processador. O Windows 10 recebe atualização de segurança grátis só até 12/10/2027, com inscrição. Depois disso, o caminho é o Linux." No `risk_summary`, trocar "sem Windows 11" por "Windows só até out/2027".
- Por quê: para quem compra o primeiro PC, "sem Windows com suporte" é informação essencial, que muda a decisão (CDC art. 31). Fonte: anúncio de extensão do ESU (Tom's Hardware, Microsoft).
- Esforço: P. Quem faz: dono (catálogo), com teste.
- Risco/contra: datas de suporte mudam. Reler em out/2027.
- Votos do painel: SIM 9 / NÃO 1 / ABST 0 — Rosa votou NÃO (queria tirar o kit).

#### P05-06 — A nota do vendedor também envelhece
- Tipo: MUDAR
- O quê: dar aos kits (e a `seller` de parceiro) um campo `seller_checked_at`. Com mais de 14 dias, o texto vira "nota vista em 22/12"; com mais de 30, o kit sai das recomendações, como os preços. `tools/precos.py conferir` passa a perguntar a nota.
- Por quê: o risco "nota 2,7" é de 22/12/2026 e não tem validade. Vendedor de marketplace piora ou some em semanas. Recomendar com dado vencido é o mesmo problema que o site já resolveu para preço.
- Esforço: M. Quem faz: ambos.
- Risco/contra: mais uma coisa para conferir à mão. Se o dono não conferir, os kits somem em 21/01 junto com os preços.
- Votos do painel: SIM 8 / NÃO 1 / ABST 1 — Bruno votou NÃO (carga manual contra a decisão do dono de não garimpar). Rafael se absteve.

#### P05-07 — Imposto: Shopee, vários itens e CBS 2027
- Tipo: MUDAR
- O quê:
  - Em `storeSearch.ts`, estender o `importNote` à Shopee: "Na Shopee, olhe se o envio é do exterior: aí entram ICMS e prazo maior".
  - No `ofertas.py`, nomear a regra com data (`TAX_RULE = "2026-05-12"`) e falhar o teste depois de 31/01/2027 até alguém confirmar a alíquota da CBS.
  - Onde houver duas ou mais peças importadas, mostrar: "Num pedido só, o imposto conta pelo total: passar de US$ 50 cobra 60%".
- Por quê: a regra atual está certa (`ofertas.py:41-59`, InfoMoney). Mas a CBS deve alcançar compras de até US$ 50 em 2027 (Tecnoblog), e o cálculo é por item. Total menor que o cobrado gera reclamação de "site mentiu".
- Esforço: P. Quem faz: código. A alíquota final é do dono conferir em janeiro.
- Risco/contra: a CBS pode demorar a ser cobrada na prática. O teste com data pode quebrar o CI à toa; deixar a mensagem clara.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P05-08 — Regra de prioridade de loja escrita antes de valer
- Tipo: MUDAR
- O quê: antes de qualquer código que prefira loja com comissão, reescrever `pages/Affiliates.tsx` e `docs/ROADMAP.md`. Regra: "Para a mesma peça, quando duas lojas têm preço até 2% ou R$ 10 de diferença (o que for menor), mostramos a que paga comissão. Isso nunca muda nota, compatibilidade, peça escolhida nem ordem das montagens." Trocar a frase "Ele não sabe quais lojas pagam comissão", que fica falsa.
- Por quê: concilia a decisão do dono com o princípio do ROADMAP. Sem isso, a página atual vira afirmação falsa (CDC art. 37 §1º) e quebra a confiança que é o diferencial do site.
- Esforço: P. Quem faz: ambos (o dono decide os números).
- Risco/contra: 2% de R$ 900 são R$ 18. Algum usuário vai achar que foi enganado mesmo assim; por isso o limite também em reais.
- Votos do painel: SIM 8 / NÃO 1 / ABST 1 — Rosa votou NÃO (qualquer preço maior para o usuário por comissão é ruim). Lívia se absteve.

#### P05-09 — Página /termos de escopo, sem cláusula exculpatória
- Tipo: ADICIONAR
- O quê: uma página curta em `pages/Terms.tsx`, com link no rodapé. Diz que o Montaê:
  - recomenda e não vende;
  - confere o que está em "Como funciona" e mais nada;
  - mostra preço com data, que pode mudar;
  - recebe comissão;
  - pede que erros sejam reportados por e-mail;
  - corrige erros num prazo informado.
  A página também tem foro e lei brasileira. Sem "não nos responsabilizamos".
- Por quê: delimitar o escopo é a defesa real (AREsp 1.225.274: o buscador não intermedeia). Cláusula que exonera seria nula (CDC art. 51, I) e é sinal de site suspeito para quem pesquisa confiança.
- Esforço: P. Quem faz: código (texto pelo dono, de preferência revisado por advogado).
- Risco/contra: nenhum relevante. Exige manter atualizada junto com "Como funciona".
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P05-10 — E-mail no domínio e um "Quem faz" mínimo
- Tipo: MUDAR
- O quê: trocar `lib/contact.ts` por `contato@montae.site`, com encaminhamento de e-mail grátis do provedor de DNS (conta, não dependência de código). Na página de contato, acrescentar 2 linhas: quem mantém (nome ou apelido público, cidade/estado, link do GitHub do projeto) e prazo de resposta.
- Por quê: Gmail pessoal e "responsável é uma pessoa física" sem nome são dois dos sinais de site desconhecido que mais derrubam a confiança (Camila). A LGPD também pede canal identificável do controlador (art. 9º, II e III; art. 41).
- Esforço: P. Quem faz: dono (DNS e decisão de quanto expor).
- Risco/contra: expor o nome traz exposição pessoal. O apelido público mais a cidade já resolvem a maior parte.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1 — Rafael se absteve (prefere decisão do dono sobre exposição).

#### P05-11 — Limite de taxa no `/r/` para proteger as contas de afiliado
- Tipo: ADICIONAR
- O quê: em `nginx.conf`, uma segunda zona `limit_req` para `GET /r/` por IP (ex.: 3 r/s, burst 15), respondendo 429.
- Por quê: hoje qualquer script gera milhares de cliques de afiliado, e o log sem IP não deixa separá-los (`offer.rs`). Programas de afiliado cancelam contas por tráfego inválido. Para um site cuja renda é só afiliado, perder a conta Shopee/Amazon é o pior cenário.
- Esforço: P. Quem faz: código.
- Risco/contra: atrás de NAT/4G muita gente compartilha IP. O burst generoso cobre.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1 — Rosa se absteve.

#### P05-12 — HSTS e Permissions-Policy
- Tipo: ADICIONAR
- O quê: acrescentar `Strict-Transport-Security: max-age=31536000` (sem `preload` por enquanto) e `Permissions-Policy: camera=(), microphone=(), geolocation=()` em `nginx.conf:64-67` e na tabela de headers de `DEPLOY_ESTATICO.md`.
- Por quê: fecha o downgrade para HTTP no primeiro acesso por wi-fi público e completa um conjunto de headers que já é bom. Custo zero.
- Esforço: P. Quem faz: código.
- Risco/contra: HSTS com subdomínio sem TLS quebra esse subdomínio. Por isso sem `includeSubDomains` até conferir.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P05-13 — "Achou um erro neste PC?" na folha, com página de correções
- Tipo: ADICIONAR
- O quê: um link no fim do `PickSheet` que abre um `mailto:` com assunto e corpo pré-preenchidos (endereço da página e nome da opção), sem backend. Mais uma seção "Correções" em `/como-funciona#correcoes`, com data e o que mudou (ex.: "22/12: Xeon saiu das recomendações").
- Por quê: corrigir rápido e em público é a melhor resposta a erro de informação técnica (boa-fé, CDC art. 4º, III) e o sinal de confiança mais barato que existe.
- Esforço: P. Quem faz: código, mais o dono respondendo.
- Risco/contra: caixa de entrada com spam. O `mailto` não expõe formulário a robô.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1 — Lívia se absteve.

### O que o painel NÃO promete
- Nada aqui é parecer jurídico. É a leitura de um painel simulado; antes de publicar a página de termos ou mudar a prioridade de lojas, vale meia hora com um advogado de verdade.
- Seguir tudo não zera o risco. Quem recomenda um kit de vendedor nota 2,7 pode ser processado; as propostas reduzem a chance de perder e, mais ainda, a de alguém sair prejudicado.
- Não sabemos quanto as propostas P05-01/02 custam em cliques: o site não tem dado de conversão por linha. Meça 2 a 4 semanas no GoatCounter (`ir-para-loja` e `procurar-na-loja`) antes e depois.
- As regras de imposto e de suporte do Windows mudam: CBS em 2027 e ESU até 12/10/2027. Os textos precisam de revisão com data.
