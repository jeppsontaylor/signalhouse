# Multi-stage: vite build → nginx:alpine.

FROM node:22-alpine AS builder
WORKDIR /app

# The VITE_API_URL must be baked in at build time because Vite replaces
# `import.meta.env.*` references during compilation.
ARG VITE_API_URL
ENV VITE_API_URL=${VITE_API_URL}

# Install deps first so layer cache survives source changes.
COPY package.json package-lock.json* ./
RUN npm ci --no-audit --no-fund

COPY . .
RUN npm run build

# ── Serve with nginx ──────────────────────────────────────────────────────────────
FROM nginx:1.27-alpine AS runtime

RUN rm -rf /usr/share/nginx/html/*
COPY --from=builder /app/dist /usr/share/nginx/html
COPY nginx.conf /etc/nginx/conf.d/default.conf

EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=3s --start-period=10s --retries=3 \
    CMD wget -q -O - http://127.0.0.1:8080/ > /dev/null || exit 1
