# UI nova do Montaê: o que os 50 especialistas de UI/UX decidiram

Rodada de 30/12/2026, feita em cima do consenso dos 100 especialistas (`docs/CONSENSO.md`). Cinco painéis de dez
(direção visual; fluxo e microcopy; celular e acessibilidade; engenharia de frontend; conversão e confiança) leram o
código, o CSS e os textos, sem navegador, e votaram 69 propostas. Os arquivos brutos estão em `docs/especialistas/ui-0N.md`.
São personas de IA: ninguém viu a tela rodando, e nenhuma pessoa real testou.

## Direção em uma frase
Uma bancada escura e calada onde a única coisa clara é o orçamento em papel; nele, o risco vem antes do preço, e o preço
antes do botão.

## Regras para quem implementa
1. O risco nunca vem depois de um botão de compra (C31).
2. Todo botão diz o que faz: "Procurar na Amazon", não "Amazon" (C45).
3. Depois do total, só ações e um bloco recolhido "Antes de pagar" (C33, C47). Nada de contagem gigante.
4. Valores de exemplo do tamanho do público: R$ 1.000 a 3.000 (C43).
5. Sem dependência nova, sem campo novo na API; tokens só em `tokens.css`; WCAG 2.2 AA a 360 px e com fonte em 200%.

## O que entrou neste PR (convergência dos 5 painéis)
| Mudança | Painéis que propuseram | Item do consenso |
| --- | --- | --- |
| Formulário da Home com uso (jogos/estudo) e modo (Econômico/Seguro) visíveis; atalhos R$ 1.000, 1.500, 2.000, 3.000; teclado numérico | UI-01, 02, 03, 04 | C43, C44 |
| Exemplo da Home em R$ 3.000 no Seguro, e menor no celular | UI-01, 02, 04 | C43 |
| Home chama `/health` ao abrir, para o servidor já estar acordado no envio | UI-03 | C05 (parte de UI) |
| Frase curta do risco (`kit.risk_summary`) logo abaixo do título da folha, antes das linhas | UI-01, 02, 03, 05 | C31 |
| Abas das opções com a diferença em reais e o risco escrito | UI-01, 02, 03, 05 | C31, C46 |
| Quando todas as opções têm kit de risco, uma linha "PC sem risco" acima das abas | UI-01, 02, 05 | C32 |
| Botões com verbo visível ("Procurar na Amazon") e link do preço de referência legível, com alvo de 44 px | todos | C45 |
| Depois do total: ações primeiro; "Antes de pagar" recolhido, com checklist de kit, vendedor parceiro e importado | UI-01, 02, 03, 05 | C33, C47 |
| "Sem Windows 11" explicado: Windows 10 com atualização grátis até 12/10/2027 com inscrição, Linux, Valorant | UI-02, 03, 05 | C35 |
| "Mandar no WhatsApp" com o link fixo da lista; "Copiar lista" leva o que fica fora da conta e a data dos preços | UI-02, 03, 04, 05 | C48, C49 |
| Fim das contagens gigantes ("43.669 montagens") nos títulos e avisos | UI-01, 02, 03, 04 | C47 |
| Próximo passo com um salto só e o valor original sempre visível (`&de=`) | UI-04, 05 | C41 (parte de UI) |
| Cliques de saída medidos por loja, tela e posição; `sub_id` da Shopee por tela | UI-02, 04, 05 | C06, C07 |
| Página de afiliados sem a frase "não sabe quais lojas pagam comissão" | UI-01, 02, 05 | C18 |
| Tokens: borda de campo com 3:1, `--ink-accent` para texto laranja sobre o papel, tipografia por token, `scroll-padding` para o cabeçalho fixo | UI-01, 03 | WCAG |
| Guias estáticos: botão com verbo e contraste do CTA corrigido | UI-05 | C45 |

## O que ficou para depois (e por quê)
- **Salvar imagem da montagem (canvas):** passou por 7 a 2 e 8 a 1, mas quem votou contra quer medir o WhatsApp antes.
- **Teto de 20% ou R$ 400 no próximo passo:** é regra do motor (`backend/crates/core/src/mounting/picks.rs`), não da UI.
- **Botão que leva ao anúncio (C13) e desempate de loja (C14):** dependem de existir `affiliate_url` no catálogo.
- **Bancada como folha inferior com `dvh` e `inert` (U03-05), barra do total no resultado (U03-06, 6 a 3):** mudança
  grande de interação sem poder testar no celular daqui.
- **Carimbo "Conferido pelo Montaê":** rejeitado (3 a 6), passaria ideia de garantia.
