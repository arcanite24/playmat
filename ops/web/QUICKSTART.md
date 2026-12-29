# Quickstart

Two ways to run Playmat with Docker. Both use the pure-Rust server and require zero Java setup.

## Option 1: Single container (fastest for local/LAN or behind your own proxy)

If you just want to try Playmat on your computer, on a LAN, or behind an existing reverse proxy (SWAG, Nginx Proxy Manager, Traefik, Caddy, or Cloudflare Tunnel):

```bash
docker run -d \
  --name playmat \
  --restart unless-stopped \
  -p 8080:8080 \
  -v playmat-data:/data \
  ghcr.io/arcanite24/playmat:latest
```

Open `http://localhost:8080` (or `http://<HOST_IP>:8080` on your LAN). All data is persisted in the `playmat-data` volume under `/data`.

## Option 2: Full Docker Compose stack (automatic HTTPS, image cache, nightly backups)

Requirements: Docker Engine and Docker Compose.

1. Clone the repository and enter `ops/web`:

   ```bash
   git clone https://github.com/arcanite24/playmat.git
   cd playmat
   cp ops/web/.env.example ops/web/.env
   ```

2. Edit `ops/web/.env` to match your setup. At minimum, review:
   - `DOMAIN` (your public hostname or local domain)
   - `XMAGE_AUTH` (`false` for private/LAN play, `true` for a public server)
   - `XMAGE_OWNER` (your account name)
   - `XMAGE_ADMIN_PASSWORD` (enables `/admin`)

3. Start the stack:

   ```bash
   docker compose -f ops/web/docker-compose.yml --env-file ops/web/.env up -d
   ```

4. Check logs if needed:

   ```bash
   docker compose -f ops/web/docker-compose.yml logs -f
   ```

By default Caddy serves HTTPS on ports 80 and 443 (`TLS_MODE=https`).

## Next steps

- For local or LAN HTTPS using `mkcert` and nginx, see [MKCERT.md](./MKCERT.md) and [nginx.conf.sample](./nginx.conf.sample).
- For every environment variable, SSO/OIDC, mail, Turnstile, backups, and the updater, see [README.md](./README.md).
