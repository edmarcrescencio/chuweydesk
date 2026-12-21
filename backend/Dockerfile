# ChuweyDesk backend image: builds the React landing page with Vite, then packages
# FrankenPHP (Caddy + PHP 8.4) to serve the API, landing page, and Reverb proxy.
# The same image runs Reverb and the scheduler. Used by deploy/docker-compose.yml.
FROM node:22-alpine AS frontend

WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY vite.config.js ./
COPY resources ./resources
COPY public ./public
RUN npm run build

FROM dunglas/frankenphp:1-php8.4-alpine AS base

RUN install-php-extensions pdo_mysql pcntl opcache zip \
    && cp "$PHP_INI_DIR/php.ini-production" "$PHP_INI_DIR/php.ini" \
    && printf 'expose_php=Off\nopcache.enable_cli=1\nopcache.validate_timestamps=0\nmemory_limit=256M\n' > "$PHP_INI_DIR/conf.d/zz-chuweydesk.ini"

COPY --from=composer:2 /usr/bin/composer /usr/bin/composer

WORKDIR /app

# Dependencies first (cached unless composer files change).
COPY composer.json composer.lock ./
RUN composer install --no-dev --no-scripts --no-autoloader --prefer-dist --no-interaction --no-progress

COPY . .
COPY --from=frontend /app/public/build ./public/build
RUN composer dump-autoload --no-dev --optimize --classmap-authoritative \
    && php artisan package:discover --ansi \
    && mkdir -p storage/app/private/updates storage/app/updates storage/framework/cache/data storage/framework/sessions storage/framework/views storage/logs bootstrap/cache \
    && chown -R www-data:www-data storage bootstrap/cache \
    && rm -f /usr/bin/composer

COPY docker/Caddyfile /etc/frankenphp/Caddyfile

# The web server needs to bind 80/443; everything else runs unprivileged.
RUN setcap CAP_NET_BIND_SERVICE=+eip /usr/local/bin/frankenphp \
    && mkdir -p /config/caddy /data/caddy \
    && chown -R www-data:www-data /config/caddy /data/caddy
USER www-data

EXPOSE 80 443 443/udp 8080
CMD ["frankenphp", "run", "--config", "/etc/frankenphp/Caddyfile"]
