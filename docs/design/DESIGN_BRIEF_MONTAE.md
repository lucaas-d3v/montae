# Montaê — Design Brief

## Identidade
- Nome: Montaê
- Endereço: <https://montae.onrender.com> (ainda sem domínio próprio)
- Mercado: Brasil
- Categoria: Plataforma de planejamento, montagem e recomendação de PCs
- Proposta: Ajudar pessoas a montar o PC certo para o orçamento, entender a compatibilidade e encontrar ofertas em lojas brasileiras.

## Paleta oficial
- Fundo principal: `#0F1115`
- Superfícies: `#171A21`
- Bordas: `#2A2D34`
- Laranja do logo, cor principal: `#FF6A1F` (substituiu o cobre `#B87333` em 22/12/2026)
- Texto principal: `#F5F5F5`
- Texto secundário: `#A7ADB8`
- Sucesso: `#35C979`; atenção: `#F2C14E`; erro: `#F0616A`; informação: `#6AA9F4`

A lista completa de tokens está em `DESIGN_TOKENS.md`, e o arquivo de referência é `frontend/src/styles/tokens.css`.

## Direção estética
- Identidade escura e industrial, de ferramenta profissional de montagem, não de dashboard administrativo nem de loja.
- A bancada de montagem é o elemento central: oito slots que acompanham o usuário em montagem e catálogo.
- A montagem recomendada aparece como um orçamento impresso em formulário contínuo. É a única peça decorativa.
- Laranja para ações primárias, identidade e foco; estados têm cores próprias.
- Boa densidade de informação, com detalhes técnicos revelados progressivamente.

## Logo
- Arquivo original: `assets/logo.png` (1254x1254, RGBA). Preservar sem distorção nem filtros.
- Derivados em `frontend/public/` e `frontend/src/assets/logo-64.png`: só recorte de margem e redimensionamento.
- O logo e a interface usam o mesmo laranja.

## Regras visuais
- Evitar gradientes gratuitos, brilho excessivo, glassmorphism, sombras pesadas e cartões para tudo.
- Verde só para estados positivos comprovados. Desconhecido nunca é verde.
- Todo estado tem texto e ícone, não só cor.
- Contraste WCAG 2.2 AA, verificado por teste em `frontend/static-checks/`.
- Sem emojis como ícones. Ícones são SVGs locais em `frontend/src/components/ui/Icon.tsx`.
- Fotos de produto só com autorização comprovada; até lá, ilustrações por categoria.
