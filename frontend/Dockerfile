# Frontend do Montaê para produção: build estático servido por Nginx sem root.
# VITE_API_BASE fica vazia de propósito: o navegador chama a própria origem, e o Nginx encaminha para a API.

FROM node:22.23.2-alpine AS build
WORKDIR /src
COPY package.json package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY . .
# Analytics fica desligado sem as duas variáveis.
ARG VITE_ANALYTICS_SRC=
ARG VITE_ANALYTICS_WEBSITE_ID=
ARG VITE_SITE_URL=
RUN npm run build

FROM nginx:1.31.5-alpine
RUN rm /etc/nginx/conf.d/default.conf
COPY nginx.conf /etc/nginx/nginx.conf
COPY --from=build /src/dist /usr/share/nginx/html

USER nginx
EXPOSE 8080
