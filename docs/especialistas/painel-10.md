## Painel 10 — Usuários reais e uso no celular

### Especialistas
- Kauã Ribeiro — 16 anos, Recife, Moto G de entrada no 4G, juntando R$ 1.500 pra jogar Valorant e Fortnite; compra na Shopee.
- Rosângela Matos — 44 anos, auxiliar administrativa, quer o primeiro PC do filho de 12; nunca abriu um gabinete.
- Diego Fontes — 22 anos, tem uma placa de vídeo (comprou uma RTX 3060 usada; o primo tem uma GTX 1660 Super) e quer o resto com até R$ 1.500.
- Bruna Andrade — 19 anos, streamer iniciante na Twitch, R$ 3.000 pra jogar e transmitir ao mesmo tempo.
- Matheus Lira — estudante de ADS, R$ 2.000, quer VS Code, Docker e Linux.
- Fernanda Okabe — pesquisadora de UX mobile no Brasil (Android barato, 4G instável, tela de 6").
- Rafael Nunes — pesquisador de acessibilidade, com baixa visão; testa com zoom de 200%, TalkBack e NVDA.
- Lúcia Barreto — pesquisadora de linguagem simples e letramento digital.
- Edson Carvalho — técnico de bairro, monta de 6 a 10 PCs por mês pra clientes.
- Tainá Moura — pesquisadora de testes de usabilidade remotos (não moderados, por WhatsApp).

### Achados (fatos)
- **O formulário da Home não deixa escolher o modo, e cai no Econômico**: `Home.tsx:76` manda só `?orcamento=` e `DEFAULT_BUYING` é `safe:false` (`lib/url.ts:36`). Mas o exemplo da própria Home é do modo Seguro (`Home.tsx:22`). Pela API, com R$ 2.000 ou R$ 3.000 a primeira coisa que a Rosângela vê é o kit i5-3470 com o risco "peças de 2012, sem Windows 11, medidas não informadas e vendedor nota 2,7".
- **Os atalhos de valor são R$ 2.000, 3.000, 4.000 e 8.000** (`BudgetForm.tsx:19`). Os guias vão de `pc-ate-2000-reais` a `pc-ate-8000-reais` (`frontend/dist/*.html`). Não existe atalho nem guia de R$ 1.000 ou R$ 1.500, que são as faixas do público do dossiê.
- **R$ 1.500 no Econômico, pagando no cartão (API)**: a opção "Melhor" sai por R$ 1.184,95 e é o kit i5-3470 **sem placa de vídeo**. No Seguro não cabe nada (o mais barato custa R$ 1.877,80). Só pagando no PIX entra uma RX 550 4 GB (R$ 1.491,06). O próximo passo sugerido pede R$ 741 a mais pela RX 580.
- **Não há nenhum jogo específico no site**. Um grep por "valorant" no repositório volta vazio. Só há FPS medido para RX 580, RTX 3060, RX 7600, RTX 4060 e RTX 5060 (`lib/fps.ts:61-80`), e a linha de FPS some no modo trabalho (`PickSheet.tsx:170`). Resultado: quem tem de R$ 1.000 a R$ 1.500 (vídeo integrado ou RX 550) nunca vê FPS nenhum.
- **"Sem Windows 11" aparece, mas ninguém explica o que significa**. O i5-3470 está fora da lista do Windows 11 (`data/catalog.json:1307`). O Valorant exige TPM 2.0 e Secure Boot no Windows 11, e no Windows 10 não ([TechSpot](https://www.techspot.com/news/91138-valorant-anti-cheat-system-requires-tpm-20-secure.html)). A atualização de segurança grátis do Windows 10 foi estendida até outubro de 2027 ([Tom's Hardware](https://tomshardware.com/software/windows/microsoft-extends-free-windows-10-security-updates-for-a-second-year)).
- **"Já tenho placa de vídeo" quase não funciona**. O catálogo tem 9 GPUs (RX 550 ×2, RX 580 ×2, RTX 3060 ×2, RTX 4060, RX 7600 e RTX 5060, pela API); GTX 1650, GTX 1660 e RX 6600 não estão lá. O contrato diz que peça "já tenho" não precisa de preço (`docs/API_CONTRACT.md:183`). O caminho leva 5 passos:
  1. `/montar/pecas` abre na aba de processador (`Parts.tsx:29`).
  2. Ir até a aba de placa de vídeo.
  3. Tocar em "Adicionar à bancada".
  4. Virar "Vou comprar" para "Já tenho" na bancada (`BuildPanel.tsx:113-116`).
  5. Abrir o "Completar o resto por um valor", que fica recolhido (`Parts.tsx:45`).
- **Com a RTX 3060 marcada como "já tenho" e R$ 1.500 (API)**: a API recomenda o kit i5-3470 com `gpu_outpaces_cpu=true` e o vendedor nota 2,7. Ou seja, o processador segura a placa do Diego.
- **Streamer**: só existem os usos `games` e `work` (`API_CONTRACT.md:187`). Com R$ 3.000 no Seguro, a "Melhor" é um i3-12100 **sem placa de vídeo**. No Econômico, é um Ryzen 5 5500F + RX 580 com **8 GB** de RAM.
- **ADS com R$ 2.000, modo trabalho, Econômico**: a "Melhor" é o i5-3470 com 8 GB DDR3 por R$ 1.184,95 e sobram R$ 815. O aviso de pouca RAM só aparece quando há placa de vídeo (`lib/notices.ts:61`). O Linux só aparece numa linha (`lib/extras.ts:52`).
- **No celular, o link que leva ao preço exibido é o menor da linha**. "visto na KaBuM!" tem 12 px (`--text-xs`) e 24 px de altura (`PickSheet.module.css:137-142`). Os botões Amazon/Shopee têm 44 px no celular e abrem uma **busca**, com outro preço (`storeSearch.ts:69-71`). A busca do kit ("Kit Core i5-3470 Placa H61…") não leva ao anúncio que deu o preço.
- **O Brasil está meio a meio entre celular e PC**: em novembro de 2026, 50,24% celular e 49,37% desktop ([StatCounter](https://gs.statcounter.com/platform-market-share/desktop-mobile-tablet/brazil)).
- **Peso da primeira visita, lido no `dist`**: index 80,7 KB gzip, jsx-runtime 34 KB, Budget 11,7 KB, PickSheet 8,7 KB e a fonte Archivo 90 KB (woff2, já comprimida). Somado ao Render, que leva "até um minuto" para acordar (`WakingNotice.tsx`).
- **O exemplo da Home vende pouco**: "O melhor PC até R$ 5.000" sai por R$ 3.630,52, com uma PCYES RX 550 4 GB. Pra um gamer, uma placa de entrada em PC de 5 mil derruba a confiança no primeiro olhar.
- **Medição**: só existem 4 eventos (`montagem`, `montagem-sem-resultado`, `ir-para-loja`, `procurar-na-loja`, em `lib/analytics.ts:28`). Não dá para saber modo, faixa de valor, qual opção a pessoa escolheu, nem quem copiou ou compartilhou.
- **Já está bom, e o painel não mexe**:
  - Contraste: `--ink-soft` sobre `--paper` dá 7,4:1.
  - O campo de valor abre o teclado numérico (`inputMode="decimal"`).
  - Os resultados são anunciados por `role=status`.
  - A bancada vazia some do pé da tela no resultado (`BuildPanel.tsx:162`).

### Debate (resumo)
1. **Qual modo deve ser o padrão na Home?**
   - Rosângela e Lúcia queriam o Seguro: "mãe não sabe o que é parceiro de loja".
   - Kauã e Edson rebateram: no Seguro, com R$ 1.500, não cabe nada, e essa é a faixa mais comum. Começar com "não dá" faz a pessoa ir embora.
   - Fechamento: o padrão não muda. A Home passa a **mostrar** a escolha (P10-01), e a folha de risco já oferece "Sem esse risco, sai por R$ X" (`without_risk`).
2. **Pedir "quais jogos?" no formulário?**
   - Kauã e Diego queriam.
   - Fernanda e Lúcia foram contra: é mais um passo no celular.
   - Edson disse que, com FPS de só 5 placas, um seletor de jogos ia mentir.
   - Fechamento: nada de seletor. Entra um bloco "Roda o quê?" na folha, só com teste publicado (P10-03). Edson votou contra porque o teste usa um processador forte e o i5-3470 vai render menos. Ficou combinado que a frase diz isso.
3. **O botão principal da linha: preço real ou busca afiliada?**
   - Edson e Rafael: o número na tela é da KaBuM!, então o link dela tem que ser o fácil de tocar. A busca na Amazon abre o app com outro preço e a pessoa acha que o site errou.
   - Kauã e Bruna: compram na Shopee por causa do cupom, e a busca precisa continuar visível. O painel lembrou que é de lá que vem a renda do dono.
   - Fechamento: os dois botões com o mesmo tamanho e com nomes honestos (P10-07). Quando houver `affiliate_url` de verdade no produto, o botão do preço passa a ser o afiliado, e as duas coisas se juntam.
4. **"Jogos e live" como terceiro uso?**
   - Bruna defendeu.
   - Fernanda, Edson e Tainá foram contra: o catálogo não tem placa com bom codificador de vídeo abaixo de R$ 3.000 (a 3060 e a 4060 custam R$ 3.600 ou mais), então o modo ia recomendar coisa ruim.
   - Fechamento: **não entra agora**. Fica registrado como pedido para quando o catálogo crescer.
5. **Trocar "Bancada" por "Sua lista"?**
   - Lúcia propôs.
   - Matheus lembrou que a bancada é o elemento central do design (`docs/design/DESIGN_BRIEF_MONTAE.md:23`).
   - Fechamento: mantém o nome, com o subtítulo "sua lista de peças" (P10-09).

### Propostas

#### P10-01 — Mostrar uso e modo no formulário da Home
- Tipo: MUDAR
- O quê: passar `onBuying` ao `BudgetForm` da Home (`Home.tsx:76`) e levar `uso/modo/pagar` para a URL. Os rótulos mudam para "Mais barato (avisamos os riscos)" e "Só o que a própria loja vende (mais caro)".
- Por quê: hoje, quem chega pela Home cai no Econômico sem saber. A primeira lista que vê traz um vendedor nota 2,7, enquanto o exemplo ao lado é do Seguro. Essa incoerência custa confiança.
- Esforço: P. Quem faz: código.
- Risco/contra: o formulário fica mais longo no celular. Dá para usar o modo `compact`, que já existe.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1 (Tainá quer testar antes).

#### P10-02 — Atalhos de valor que batem com o público
- Tipo: MUDAR
- O quê: `PRESETS` passa a ser R$ 1.500, R$ 2.000, R$ 3.000 e R$ 4.000; sai o R$ 8.000 (`BudgetForm.tsx:19`). Criar o guia `pc-ate-1500-reais` no mesmo gerador dos outros.
- Por quê: o R$ 1.500 é o valor do Kauã e não tem atalho. Com R$ 8.000, o melhor PC sai por R$ 6.778 e mostra um catálogo que o público não compra.
- Esforço: P. Quem faz: código.
- Risco/contra: o guia de R$ 1.500 hoje só tem kit de 2012 ou PC sem placa. O texto precisa ser franco.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P10-03 — Bloco "Roda o quê?" em cada PC
- Tipo: ADICIONAR
- O quê: no padrão de `lib/fps.ts`, uma tabela curta com 6 jogos (Valorant, Fortnite, CS2, Roblox, Minecraft, LoL), com FPS ou "não testado". Inclui o vídeo integrado (HD 2500, Vega 8, UHD 730) e a RX 550, só com fonte publicada. Aparece na folha antes do total, também quando o PC não tem placa de vídeo.
- Por quê: "roda Valorant?" é a pergunta do Kauã e da Rosângela. Hoje, de R$ 1.000 a R$ 1.500, a resposta é silêncio (`fps.ts` não cobre essas placas).
- Esforço: M. Quem faz: ambos (o dono confere as fontes uma vez; depois o código só lê).
- Risco/contra: os testes usam processador mais forte. A frase precisa dizer "com o i5-3470, espere menos".
- Votos do painel: SIM 8 / NÃO 1 / ABST 1 (Edson: número de teste com CPU forte engana quem tem processador de 2012).

#### P10-04 — Explicar "sem Windows 11" em língua de gente
- Tipo: ADICIONAR
- O quê: quando o kit tem o risco "sem Windows 11", acrescentar em `notices.ts` ou no `risks` do kit: "Roda Windows 10, que recebe atualização de segurança grátis até out/2027, ou Linux. O Valorant funciona no 10; no 11 ele exige recursos que este PC não tem."
- Por quê: o risco hoje assusta sem informar. Pro Kauã, a pergunta real é "dá pra jogar e por quanto tempo?". Fontes: Tom's Hardware e TechSpot (acima).
- Esforço: P. Quem faz: código.
- Risco/contra: a data da Microsoft pode mudar. Guardar a data numa constante com a fonte.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1 (Tainá).

#### P10-05 — Atalho "Já tenho placa de vídeo" com placas comuns sem preço
- Tipo: ADICIONAR
- O quê: um link na Home ao lado de "Já tem alguma peça?" abre uma escolha de placa e o valor, e cai em `/montar/orcamento?ja_tenho=…`. O catálogo ganha de 6 a 8 GPUs comuns de segunda mão (GTX 1650, GTX 1660 Super, RTX 2060, RX 5500 XT, RX 6600, GTX 1050 Ti), com TDP, comprimento e nota de desempenho, marcadas como "só para já tenho".
- Por quê: o contrato já aceita peça "já tenho" sem preço (`API_CONTRACT.md:183`). Quem já tem placa é o público que mais compra processador e placa-mãe, ou seja, mais cliques por visita.
- Esforço: M a G. Quem faz: código (motor e catálogo).
- Risco/contra:
  - É preciso conferir se o motor aceita uma peça sem nenhuma oferta (`build_status`).
  - O comprimento varia por modelo, então o aviso de medir a placa (`lengthNotice`) continua.
- Votos do painel: SIM 8 / NÃO 0 / ABST 2 (Bruna e Matheus: não é o caso deles).

#### P10-06 — "Já tenho" em um toque no catálogo
- Tipo: MUDAR
- O quê: ao lado de "Adicionar à bancada" (`BenchAction.tsx:32`), um botão "Já tenho" que adiciona a peça já marcada como sua. Em `/montar/pecas`, o "Completar o resto por um valor" passa a vir aberto quando a bancada tem peças.
- Por quê: são 5 passos hoje, e o principal é um botão escondido dentro da bancada. No celular, a bancada é uma gaveta no pé da tela.
- Esforço: P. Quem faz: código.
- Risco/contra: dois botões por cartão pesam a lista. Usar um botão secundário pequeno.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1 (Tainá).

#### P10-07 — Linha da peça: preço real e busca com o mesmo peso e nomes honestos
- Tipo: MUDAR
- O quê: no celular, "visto na KaBuM!" vira um botão de 44 px, "Ver na KaBuM! R$ 999", e sai do texto de 12 px. Os botões de busca passam a dizer "Procurar na Shopee (preço pode ser outro)". `buttonsNote` passa de `--text-xs` para `--text-sm`. Quando a peça ganhar `affiliate_url`, o botão do preço passa a usá-la.
- Por quê: o número na tela é da KaBuM!, mas o toque fácil leva a uma busca com outro preço. No 4G, a Amazon abre o app e a pessoa conclui que o site errou. Com zoom de 200%, o texto de 12 px some.
- Esforço: P. Quem faz: código.
- Risco/contra: pode tirar cliques das buscas afiliadas, que são a renda de hoje. Medir com P10-11 antes e depois.
- Votos do painel: SIM 7 / NÃO 2 / ABST 1 (NÃO: Kauã e Bruna, que compram pela Shopee por causa do cupom e querem a busca em destaque).

#### P10-08 — Exemplo da Home honesto e menor no celular
- Tipo: MUDAR
- O quê: o título do exemplo deixa de ser "O melhor PC até R$ 5.000" e vira "Exemplo: com R$ 5.000 no modo Seguro, a lista sai por R$ 3.630". No celular (menos de 768 px), o exemplo fica atrás de um "Ver um exemplo de lista", e o formulário, o "Já tem peça?" e o "Por que confiar" sobem.
- Por quê: um PC de 5 mil com RX 550 4 GB derruba a confiança do gamer. Além disso, no celular a folha inteira empurra o resto para baixo e pede uma chamada extra à API, que pode estar dormindo.
- Esforço: P. Quem faz: código.
- Risco/contra: sem a folha, a Home perde a "prova" visual. No desktop, ela continua.
- Votos do painel: SIM 7 / NÃO 2 / ABST 1 (NÃO: Edson e Matheus acham que o exemplo mostra o produto de cara).

#### P10-09 — Uma passada de linguagem simples nos termos que travam
- Tipo: MUDAR
- O quê:
  - "Com ressalva" vira "Não recomendadas (veja o motivo)", sem os contadores de 43.669 e de 3.923 montagens.
  - "parceiros das lojas" vira "vendedores de fora dentro da loja".
  - "Bancada" ganha o subtítulo "sua lista de peças".
  - "dual channel" fica entre parênteses, depois da explicação.
- Por quê: Lúcia e Rosângela pararam nesses termos. Números de cinco dígitos dão a sensação de que o site não escolheu.
- Esforço: P. Quem faz: código.
- Risco/contra: quebra testes de texto (`*.test.tsx`). É só atualizar.
- Votos do painel: SIM 8 / NÃO 1 / ABST 1 (NÃO: Edson, porque técnico gosta de ver o total de combinações).

#### P10-10 — Aviso de RAM e dica de Linux para quem programa
- Tipo: ADICIONAR
- O quê:
  - No modo trabalho com 8 GB, avisar: "Pra programar com Docker ou máquina virtual, 16 GB fazem diferença." Hoje `ramNotice` só avisa quando há placa de vídeo.
  - Em "Sistema" (`extras.ts:52`), uma linha sobre o Linux: vídeo AMD e Intel funcionam sem instalar driver; NVIDIA pede driver próprio.
- Por quê: o Matheus recebeu 8 GB DDR3 e sobraram R$ 815 sem nenhum aviso.
- Esforço: P. Quem faz: código.
- Risco/contra: a frase sobre drivers precisa de uma fonte nas notas.
- Votos do painel: SIM 7 / NÃO 1 / ABST 2 (NÃO: Fernanda, que quer menos avisos na folha).

#### P10-11 — Medir o funil por faixa e por modo, sem dado pessoal
- Tipo: ADICIONAR
- O quê: novos eventos no GoatCounter: `montagem-seguro` ou `montagem-economico`, faixa de valor (`ate-1500`, `1500-3000`, `3000+`), `ja-tenho`, `copiar-lista`, `compartilhar`, `abrir-opcao-{kind}`. Tudo vai em `CountedEvent` (`analytics.ts:28`).
- Por quê: hoje não dá para saber se o Seguro dá zero clique, nem se quem compartilha volta. Sem esses números, as propostas P10-07 e P10-08 viram palpite.
- Esforço: P. Quem faz: código.
- Risco/contra: nenhum relevante. Continua sem cookie nem endereço da página.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P10-12 — Cinco testes remotos pelo celular, antes e depois
- Tipo: ADICIONAR (processo)
- O quê:
  - O dono manda 4 tarefas por WhatsApp a 5 pessoas reais (um adolescente com R$ 1.500, uma mãe com R$ 3.000, quem já tem placa, um estudante com Linux, um técnico).
  - Cada um grava a tela do celular (gravador nativo do Android) e diz em voz alta onde parou.
  - Roteiro e planilha de 1 página; repetir depois de P10-01 a P10-08.
- Por quê: o painel são personas. Cinco pessoas reais acham os bloqueios grandes e custam zero.
- Esforço: P a M (2 noites). Quem faz: dono.
- Risco/contra: amostra de amigos é enviesada. Escolher gente de fora da área de TI.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1 (Edson: "eu já sei o que travam").

### O que o painel NÃO promete
- Nenhuma dessas mudanças resolve o essencial. Com R$ 1.500, o catálogo de hoje oferece um kit de 2012 de um vendedor nota 2,7, ou um PC sem placa. A experiência do Kauã só melhora de verdade com mais peças e preços frescos, que são assunto de outros painéis.
- As personas são simuladas. Os números de fricção (passos e toques) foram contados no código, não medidos em gente. Só P10-12 mede de verdade.
- "Jogos e live" e um seletor de jogos ficaram de fora de propósito. Com 9 placas no catálogo, eles prometeriam o que o site não entrega.
