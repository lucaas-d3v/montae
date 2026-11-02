# Montaê — Roadmap técnico e comercial

**Direção aprovada:** produto generalista + motor de recomendações totalmente dinâmico.

> **02/11/2026 — especificação oficial (C-13):** `docs/PRODUCT_SPEC.md` prevalece onde este roadmap colidir com ela: validade das ofertas (RF-02), contas, histórico e alertas ao usuário (RF-10 a 31). O restante deste roadmap continua valendo: motor dinâmico, ranking, diversidade, neutralidade, afiliados e páginas institucionais. Validade: 6 horas após falha da coleta automática (RF-02); o dado de coleta manual, exceção temporária de C-02, vence em 7 dias.

**Objetivo:** transformar o Montaê em uma plataforma confiável para montar, comparar e encontrar componentes de PCs, com monetização inicial por afiliados.

---

## 1. Diretrizes fundamentais

### Público

O Montaê deverá atender usuários interessados em:

- PCs básicos para estudo, trabalho e uso cotidiano.
- PCs gamer de entrada, intermediários e avançados.
- Workstations para programação, edição, renderização e outras cargas profissionais.
- Plataformas Intel.
- Plataformas AMD.
- Plataformas Xeon/X99 e hardware de servidor adaptado.

Não será necessário oferecer cobertura completa de todas as plataformas no primeiro lançamento comercial. Porém, a arquitetura deverá suportá-las sem depender de regras exclusivas de Xeon/X99.

### Recomendações

O motor deverá ser totalmente dinâmico.

Não utilizar:
- Configurações fixas cadastradas manualmente como recomendações.
- Builds patrocinadas misturadas ao ranking.
- GPU escolhida pela posição no catálogo.
- Limites arbitrários que escondam configurações válidas.
- Dados fictícios de desempenho ou compatibilidade.

O resultado deverá ser calculado usando o catálogo, as regras de compatibilidade, os preços e as preferências fornecidas pelo usuário.

### Princípio comercial

A comissão de afiliado jamais poderá influenciar a compatibilidade, a pontuação ou a posição de uma configuração.

O ranking deverá permanecer idêntico com ou sem informações de afiliados.

---

## 2. Fase zero — Continuidade operacional

**Prioridade: imediata.**

Antes de expandir o produto, garantir que a versão atual continue funcionando.

### Tarefas

1. Recoletar os preços antes de 24/11/2026.
2. Definir uma pessoa responsável pela atualização dos preços.
3. Criar validação de idade dos preços.
4. Impedir recomendações com ofertas vencidas.
5. Tratar disponibilidade de estoque.
6. Corrigir o estado de saúde da aplicação para detectar catálogo ausente ou inválido.
7. Implementar limites de concorrência e proteção contra excesso de requisições.
8. Confirmar o domínio personalizado e manter `montae.onrender.com` como endereço temporário.
9. Preservar o comportamento da produção enquanto o desenvolvimento continua localmente.

### Critérios de conclusão

- Nenhuma recomendação utiliza preço vencido.
- Nenhuma oferta indisponível é apresentada como disponível.
- A ausência do catálogo não é confundida com aplicação saudável.
- A aplicação suporta a carga prevista sem exceder a memória disponível.
- O endereço público permanece funcional.

**Não iniciar expansão comercial enquanto os preços não tiverem uma rotina operacional definida.**

---

## 3. Fase um — Reformulação do catálogo

**Prioridade: crítica.**

O catálogo é a matéria-prima do motor. Ampliar o algoritmo sem melhorar os dados produzirá mais combinações, não necessariamente melhores recomendações.

### 3.1 Estrutura de componentes

Preparar os modelos para múltiplas plataformas:

- CPUs Intel e AMD.
- Placas-mãe Intel e AMD.
- Memórias DDR3, DDR4 e DDR5, conforme os produtos cadastrados.
- GPUs AMD e NVIDIA.
- SSDs SATA e NVMe.
- Fontes.
- Coolers.
- Gabinetes.

Considerar expansão futura para periféricos, monitores e outros acessórios, mas não incluir isso no escopo inicial.

### 3.2 Normalização técnica

Padronizar atributos utilizados nas regras:

- Socket.
- Plataforma.
- Chipset.
- Tipo de memória.
- Frequência e capacidade.
- Formato da placa-mãe.
- Formato do gabinete.
- Interfaces de armazenamento.
- Potência e conectores da fonte.
- Dimensões e compatibilidade física, quando disponíveis.

A informação desconhecida deverá continuar desconhecida. Não inferir uma especificação apenas porque um produto costuma possuir determinada característica.

### 3.3 Estrutura comercial das ofertas

Separar o componente da oferta comercial.

Um mesmo componente poderá ter várias ofertas, contendo:

- Loja.
- Vendedor.
- Preço.
- Moeda.
- Condição do produto.
- Disponibilidade observada.
- Data da última verificação.
- URL da oferta.
- Tipo de vendedor: loja principal ou marketplace.
- Informação de importação, quando conhecida.

O preço total da configuração deverá deixar explícito que o frete não está incluído, enquanto não houver cálculo confiável de entrega.

### 3.4 Cobertura inicial

A primeira expansão deve priorizar componentes que permitem montar configurações completas e variadas.

Metas propostas:

- Pelo menos duas opções de CPU com preço em cada plataforma priorizada.
- Pelo menos duas GPUs com preço.
- Mais de uma alternativa de motherboard e memória.
- Fontes, coolers e gabinetes suficientes para combinações válidas.
- Preços recentes em todas as peças usadas em recomendações.

Não perseguir quantidade total de produtos. Perseguir cobertura funcional das combinações.

### Critério de conclusão

O catálogo permite construir configurações Intel, AMD e Xeon sem depender de especificações inventadas ou de preços ausentes.

---

## 4. Fase dois — Novo motor dinâmico de recomendações

**Prioridade: crítica. É o núcleo do produto.**

### 4.1 Formação dos candidatos

Eliminar a dependência da posição dos registros no catálogo.

O motor deverá considerar todas as CPUs e GPUs elegíveis, além das demais categorias necessárias à montagem.

Uma GPU sem preço não poderá interromper a busca por outras GPUs que tenham ofertas válidas.

### 4.2 Estratégia de busca

O limite atual de 50.000 combinações não pode simplesmente ser removido sem planejamento: a busca cresce rapidamente com o número de componentes.

Investigar uma estratégia de busca com:

- Filtragem antecipada de combinações comprovadamente incompatíveis.
- Poda de ramos que não podem produzir resultados válidos.
- Limites explícitos de recursos computacionais.
- Busca determinística.
- Seleção dos melhores resultados sem perder a garantia de correção.
- Paginação ou retorno limitado de resultados.
- Métricas de combinações examinadas, descartadas e avaliadas.

Uma implementação otimizada deverá ser comparada com uma busca exaustiva em catálogos pequenos de teste.

### 4.3 Estados do motor

Manter separação rigorosa entre:

**Compatibilidade técnica**
- Compatível.
- Incompatível.
- Desconhecida.

**Situação financeira**
- Dentro do orçamento.
- Acima do orçamento.
- Indeterminada por preço ausente ou não comparável.

**Disponibilidade**
- Disponível na última verificação.
- Indisponível.
- Desconhecida ou desatualizada.

Uma configuração tecnicamente válida não será automaticamente financeiramente elegível.

### 4.4 Ranking

O ranking deve ser determinístico e baseado em critérios públicos.

O usuário precisa conseguir entender por que uma configuração aparece antes de outra.

Não implementar uma pontuação genérica de desempenho sem dados confiáveis de benchmark.

A evolução deverá permitir critérios diferentes conforme o objetivo informado pelo usuário, como:

- Uso cotidiano.
- Jogos.
- Programação e produtividade.
- Edição e criação de conteúdo.
- Renderização e processamento.

A implementação desses critérios dependerá de dados de desempenho rastreáveis.

### 4.5 Diversidade dos resultados

O motor deve evitar apresentar dezenas de configurações praticamente iguais.

A diversidade deverá surgir da comparação objetiva entre configurações e seus componentes, sem criar builds manuais.

Investigar uma estratégia baseada em fronteiras de Pareto, permitindo comparar custo, desempenho e outros critérios mensuráveis.

### 4.6 Orçamento mínimo

O menor orçamento recomendável deverá ser calculado pelo backend usando os mesmos critérios de elegibilidade da busca normal.

Os atalhos da interface deverão ser derivados de valores efetivamente encontrados no catálogo, nunca de números arbitrários.

### Critérios de conclusão

- Todas as GPUs elegíveis são consideradas.
- O algoritmo não esconde resultados válidos silenciosamente.
- A busca otimizada concorda com a busca exaustiva em fixtures de teste.
- Orçamento mínimo é calculado pelo backend.
- Resultados são determinísticos.
- Nenhum preço ausente vira zero.
- Nenhuma recomendação utiliza oferta indisponível ou vencida.
- O aumento do orçamento pode revelar configurações objetivamente superiores, quando existirem dados para demonstrá-lo.

---

## 5. Fase três — Experiência do usuário

**Prioridade: alta.**

A interface deverá refletir corretamente a capacidade do novo motor.

### Correções prioritárias

1. Corrigir paginação e restauração de rolagem.
2. Corrigir os atalhos de orçamento.
3. Exibir motivos de rejeição em português natural.
4. Remover identificadores internos dos textos principais.
5. Corrigir estados de foco e navegação por teclado.
6. Corrigir overflow em 320 px.
7. Reduzir a altura excessiva das listas do catálogo.
8. Corrigir filtros e contagens inconsistentes.
9. Restaurar posição ao voltar do detalhe.

### Evoluções comerciais da interface

- Lista de compra visível.
- Agrupamento de peças por loja.
- Identificação dos vendedores.
- Preço e data de observação por oferta.
- Aviso de frete não incluído.
- Condição do produto claramente indicada.
- Comparação de configurações com diferenças relevantes.
- Explicação de compatibilidade compreensível.

A interface não deve esconder a ação principal de compra dentro de painéis secundários.

### Critério de conclusão

Uma pessoa sem conhecimento técnico consegue gerar uma configuração, entender suas limitações, identificar quanto custa e encontrar onde comprar cada componente.

---

## 6. Fase quatro — Infraestrutura comercial

**Prioridade: alta, depois dos bloqueadores técnicos.**

### 6.1 Programa de afiliados

Começar com KaBuM! via Awin, condicionado à aprovação formal.

Antes da ativação:

- Confirmar que o modelo de comparador é permitido.
- Confirmar as regras para links e atribuição.
- Confirmar as condições de pessoa física ou jurídica.
- Guardar as condições comerciais vigentes.
- Não utilizar preços ou imagens de lojas sem autorização adequada.

### 6.2 Links de compra

Implementar:

- URL afiliada por oferta.
- Link direto para a loja.
- Aviso de afiliado próximo ao link.
- Identificação da loja e vendedor.
- Evento próprio de clique.
- Separação entre dados comerciais e algoritmo de recomendação.

Não modificar a ordem das recomendações para favorecer ofertas com comissão maior.

### 6.3 Páginas institucionais

Adicionar:

- Política de privacidade.
- Termos de uso.
- Identificação do responsável.
- Divulgação de links de afiliados.
- Página explicando o funcionamento do motor.

Revisar os documentos com orientação jurídica e contábil adequada.

### 6.4 Monitoramento

Implementar eventos agregados e sem identificação pessoal desnecessária:

- Entrada na página.
- Início de montagem.
- Consulta sem resultados.
- Resultado gerado.
- Abertura da lista de compra.
- Clique em loja.
- Cliques por loja e componente.

A conversão deverá ser confrontada com os relatórios do programa de afiliados.

### Critério de conclusão

O Montaê consegue encaminhar o usuário para uma oferta autorizada, registrar a intenção de compra e medir o resultado sem comprometer a neutralidade do ranking.

---

## 7. Fase cinco — Aquisição e crescimento

**Prioridade: depois da validação comercial.**

### Funcionalidades

- Configurações compartilháveis por URL.
- Páginas de orçamento indexáveis.
- SEO técnico.
- Conteúdo educativo sobre hardware.
- Alternativas para ofertas indisponíveis.
- Ampliação de lojas e ofertas.
- Integrações autorizadas com feeds de produtos.

### Fora do escopo inicial

- Contas de usuário.
- Assinatura premium.
- Histórico visual de preços.
- Alertas por e-mail.
- Aplicativo mobile.
- Destaques patrocinados.
- Venda de leads.

Essas funcionalidades só deverão entrar quando houver evidência de demanda ou valor recorrente.

---

## 8. Estratégia de testes e qualidade

Toda fase deverá terminar com validação.

### Backend

- Testes unitários das regras.
- Testes de regressão do motor.
- Testes de valores monetários.
- Testes com preços ausentes e moedas diferentes.
- Comparação contra busca exaustiva em catálogos pequenos.
- Testes de carga e concorrência.
- Testes dos contratos HTTP.

### Frontend

- Testes unitários.
- Testes E2E.
- Playwright em navegador real.
- Desktop, tablet e mobile.
- Navegação por teclado.
- Acessibilidade.
- Testes de estados de erro e carregamento.

### Integração

- Testar a mesma montagem no backend e na interface.
- Conferir todos os totais.
- Conferir os links de compra.
- Testar catálogo indisponível.
- Testar preços vencidos.
- Testar estoque indisponível.
- Testar aumento e redução de orçamento.

Nenhum teste será considerado aprovado sem verificar as asserções relevantes.

---

## 9. Indicadores do produto

Os seguintes indicadores devem orientar as decisões:

| Indicador | O que revela |
|---|---|
| Cobertura de preço por categoria | Se o catálogo consegue gerar montagens |
| Idade média dos preços | Confiabilidade comercial |
| Percentual de ofertas disponíveis | Possibilidade real de compra |
| Consultas sem recomendação | Falhas de cobertura ou busca |
| Diversidade das recomendações | Qualidade do motor |
| Montagens concluídas | Efetividade da jornada |
| Aberturas da lista de compra | Intenção de compra |
| Cliques de saída | Conversão para lojas |
| Receita por clique | Eficiência da monetização |
| Receita por hora de operação | Sustentabilidade do projeto |

Não tomar decisões de crescimento apenas pela quantidade de componentes ou de combinações.

---

## 10. Critérios de lançamento comercial

O Montaê estará pronto para monetização quando:

1. O endereço público estiver estável.
2. Os preços das peças recomendadas tiverem até sete dias.
3. As ofertas recomendadas estiverem disponíveis na última observação.
4. Os links tiverem sido verificados.
5. O motor não truncar combinações válidas silenciosamente.
6. Os atalhos de orçamento produzirem recomendações reais.
7. O conjunto recomendado contemplar pelo menos duas opções de GPU e diferentes plataformas suportadas.
8. Não houver textos internos ou estados técnicos incompreensíveis na interface.
9. O custo exibir aviso de frete e quantidade de vendedores.
10. O aviso de afiliado estiver próximo dos links.
11. A ordem do ranking for neutra em relação à comissão.
12. O programa de afiliados tiver aprovado o Montaê.
13. As páginas institucionais estiverem disponíveis.
14. O funil de eventos estiver validado.
15. Os testes de carga não demonstrarem risco de queda.
16. Usuários reais conseguirem completar a jornada sem assistência.

Esses critérios são metas de produto propostas, não resultados já alcançados.

---

## 11. Ordem de execução

| Ordem | Entrega | Prioridade |
|---|---|---|
| 0 | Continuidade dos preços e domínio | Imediata |
| 1 | Catálogo generalista e normalização | Crítica |
| 2 | Motor dinâmico sem truncamento incorreto | Crítica |
| 3 | Ranking e diversidade real | Crítica |
| 4 | Correções funcionais e visuais | Alta |
| 5 | Lista de compra e transparência | Alta |
| 6 | Afiliados e instrumentação | Alta |
| 7 | SEO e compartilhamento | Média |
| 8 | Ampliação de lojas e funcionalidades futuras | Posterior |

---

## 12. Decisões ainda pendentes

- Quais plataformas serão priorizadas na primeira expansão do catálogo?
- Quais perfis de uso serão oferecidos na interface?
- ~~Qual será a fonte autorizada de preços?~~ Só API ou feed oficial (RF-32). A coleta manual atual é exceção temporária (C-02, 02/11/2026).
- ~~Quem será responsável por manter os preços atualizados?~~ Lucas, decidido na revisão da Fase Zero (01/11/2026).
- ~~Qual orçamento mensal poderá ser destinado à hospedagem?~~ R$ 50/mês para toda a infraestrutura antes de haver receita (C-10, 02/11/2026).
- O catálogo inicial aceitará marketplace, produtos usados e importados?
- Qual será a política de ordenação quando houver ofertas equivalentes?
- Qual será o nível de diversidade exigido entre recomendações?

---

## Resultado esperado

O Montaê deverá ser capaz de receber um orçamento e preferências de uso, pesquisar dinamicamente as configurações possíveis, descartar apenas aquilo que não atende aos critérios, explicar suas decisões e apresentar alternativas reais de compra.

O algoritmo será o centro do produto.

O catálogo fornecerá os dados. O backend será responsável pela verdade técnica e financeira. O frontend apresentará essa verdade de maneira compreensível. A monetização será uma consequência da confiança e da intenção de compra.
