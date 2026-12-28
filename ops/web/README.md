# Web deployment

Runs the XMage server and the web client together:

- **xmage**: the XMage server. Its WebSocket bridge listens on 17172 inside the network, and only the proxy can reach it.
- **web**: Caddy serves the built client with automatic HTTPS (or plain HTTP on its port 80 behind [your own reverse proxy](#behind-your-own-reverse-proxy)), forwards `/ws` to the server and `/img` to the image cache. It also sets the security headers and per-address rate limits.
- **imgcache**: nginx caching proxy for Scryfall card pictures and lookups (see [Card image cache](#card-image-cache)).
- **backup**: dumps the user databases every night into the `xmage-backups` volume.

Under HTTPS, the client connects to `wss://<your domain>/ws` by default, so players never type a server address.

## Run

```bash
cp ops/web/.env.example ops/web/.env      # set DOMAIN, XMAGE_AUTH, XMAGE_OWNER, XMAGE_ADMIN_PASSWORD, mail
docker compose -f ops/web/docker-compose.yml --env-file ops/web/.env up -d
```

The short version, for people setting up their first server, is on the site: [Run a server](https://arcanite24.github.io/playmat/docs/server.html).

Before you start:

- Point `DOMAIN` at the machine first; Caddy fetches the certificate on first start.
- `.env.example` names the published images (`:master`), so `up -d` pulls them. To run your own changes, empty `XMAGE_SERVER_IMAGE` and `XMAGE_WEB_IMAGE` and use `up -d --build`: the first server image build compiles the whole card database (expect tens of minutes), and later builds reuse the Maven cache.
- The web container waits until the server is healthy, so the site comes up a little after the server.

## Private server on a LAN

For a group on one home network, with no public domain:

```bash
DOMAIN=multivac.local            # the host's mDNS name
LAN_IP=192.168.1.156             # the host's address, for devices that can't resolve .local names
HTTPS_PORT=8443                  # when another proxy already owns 443
HTTP_PORT=8088
XMAGE_ALLOWED_ORIGINS=https://multivac.local:8443,https://192.168.1.156:8443
COMPOSE_PROJECT_NAME=xmage
```

Caddy can't get a public certificate for a `.local` name, so it signs one with its own local CA. Each player accepts the browser warning once, or installs Caddy's root certificate (`docker compose cp web:/data/caddy/pki/authorities/local/root.crt .`). Players then open `https://multivac.local:8443`, or `https://192.168.1.156:8443` on devices that don't resolve `.local` names (Android, some Windows setups); typing `http://` or leaving the scheme out redirects to HTTPS. Reserve the address for the host in the router's DHCP settings so it doesn't change. Nothing is reachable from the internet unless the router forwards the port.

## Behind your own reverse proxy

When the host already runs a reverse proxy that holds the certificates (Traefik, nginx, Nginx Proxy Manager, Caddy, SWAG), set `TLS_MODE=external`. The `web` container stays (it serves the client and does the routing: `/ws`, `/img`, `/hooks`, the security headers and rate limits), but Caddy serves only plain HTTP on **port 80 inside the container**. It never requests certificates, and with the proxy override it publishes nothing on the host, so your proxy keeps ports 80 and 443.

```bash
# ops/web/.env
DOMAIN=play.example.com          # the public name your proxy serves
TLS_MODE=external
PROXY_NETWORK=proxy              # the Docker network your proxy is on
```

```bash
docker network create proxy      # only if your proxy doesn't have one yet
docker compose -f ops/web/docker-compose.yml -f ops/web/docker-compose.proxy.yml --env-file ops/web/.env up -d
```

[`docker-compose.proxy.yml`](docker-compose.proxy.yml) removes the host ports (`ports: !reset []`, Compose 2.24 or later), puts `web` on `PROXY_NETWORK` under the name `playmat`, and carries Traefik labels. Point your proxy at `http://playmat:80` and make sure it forwards WebSocket upgrades on `/ws`.

- `DOMAIN` is the public name. `XMAGE_ALLOWED_ORIGINS` and `XMAGE_PUBLIC_URL` default to `https://$DOMAIN`, which is right when the proxy serves it on 443. If players use another port or more than one name, set both: the server refuses game connections whose browser origin isn't in `XMAGE_ALLOWED_ORIGINS`, and `XMAGE_PUBLIC_URL` goes into join links, emails and the GitHub sign-in callback.
- Caddy believes `X-Forwarded-For` from any private address (`UPSTREAM_PROXIES` defaults to `private_ranges` in this mode), so rate limits and the server's per-address caps see each player. Set `UPSTREAM_PROXIES` to your proxy network's subnet to narrow it (`docker network inspect proxy -f '{{(index .IPAM.Config 0).Subnet}}'`).
- Caddy answers any `Host` on port 80, so a proxy that rewrites the host name still works.
- Keep `TLS_MODE=external` in `.env`, not only in your command line: the [Update button](#update-button) and the [image-based deploy](deploy/) add `docker-compose.proxy.yml` when `.env` says so. They use the stock files only, so put your own changes in `.env` (the variables below) rather than in a third compose file.
- A proxy on the host itself, not in Docker (a distro nginx): skip the network and proxy to Caddy's address on the compose network, `http://10.89.17.10:80` (`CADDY_IP`; Linux only). Use the override anyway, or 80/443 stay published.
- **Plain HTTP without a TLS proxy in front** (a private LAN or Tailscale-only server): set `TLS_MODE=external` and `HTTP_PORT` (for example `8088`) without `docker-compose.proxy.yml`, and set `XMAGE_ALLOWED_ORIGINS` (and `XMAGE_PUBLIC_URL` if needed) to the `http://` origin players open (e.g. `http://myserver.local:8088`). The published `web` image defaults its game connection to `ws://<page host>/ws` on the same origin, which Caddy proxies to the server.

**Traefik.** The override's labels route `Host(DOMAIN)` on `TRAEFIK_ENTRYPOINT` (default `websecure`) with the certificate resolver `TRAEFIK_CERTRESOLVER` (empty: Traefik's default certificate) to port 80:

```bash
TRAEFIK_ENTRYPOINT=websecure
TRAEFIK_CERTRESOLVER=letsencrypt
```

Traefik proxies WebSockets without extra settings.

**nginx (or SWAG).** On the same Docker network:

```nginx
server {
    listen 443 ssl;
    http2 on;
    server_name play.example.com;
    # ssl_certificate ... (SWAG: include /config/nginx/ssl.conf;)

    location / {
        resolver 127.0.0.11 valid=30s;          # Docker's DNS, so nginx starts before Playmat does
        set $playmat http://playmat:80;
        proxy_pass $playmat;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
        # /ws is the game connection: WebSocket upgrade, and games stay idle for minutes
        proxy_http_version 1.1;
        proxy_set_header Upgrade $http_upgrade;
        proxy_set_header Connection $connection_upgrade;
        proxy_read_timeout 1h;
        proxy_send_timeout 1h;
        client_max_body_size 2m;
    }
}

# in the http block, once
map $http_upgrade $connection_upgrade {
    default upgrade;
    ''      close;
}
```

SWAG users can save this as `/config/nginx/proxy-confs/playmat.subdomain.conf` and put SWAG's container on `PROXY_NETWORK`.

**Nginx Proxy Manager.** Put NPM's container on `PROXY_NETWORK`, then add a proxy host: domain `play.example.com`, scheme `http`, forward hostname `playmat`, port `80`, **Websockets Support** on, and an SSL certificate on the SSL tab (Force SSL on). In Advanced, add `proxy_read_timeout 1h;` so idle games aren't cut off after a minute.

**Caddy.** On the same network:

```caddyfile
play.example.com {
	reverse_proxy playmat:80
}
```

Check it from any container on the proxy network: `curl -H 'Host: play.example.com' http://playmat/` returns the client's page.

### Reverse proxy on another host (external-host)

Use this mode when your reverse proxy runs on another machine and reaches Playmat over the LAN, where no shared Docker network is available.

Set these values in `ops/web/.env`:

```bash
DOMAIN=play.example.com
TLS_MODE=external-host
HTTP_PORT=8088
UPSTREAM_PROXIES=192.0.2.23/32  # replace with your proxy source IP
```

Start Playmat with the external-host override (requires Compose 2.24 or later for `ports: !override`):

```bash
docker compose -f ops/web/docker-compose.yml -f ops/web/docker-compose.external-host.yml --env-file ops/web/.env up -d
```

[`docker-compose.external-host.yml`](docker-compose.external-host.yml) publishes only `HTTP_PORT` to container port 80. Caddy serves plain HTTP; your reverse proxy holds the public certificate and forwards requests to `http://PLAYMAT_HOST:8088`. Allow WebSocket upgrades on `/ws` and use a long read timeout. Restrict the published port to the proxy IP in your host firewall, and set `UPSTREAM_PROXIES` to that proxy's exact IP or CIDR.

Keep `TLS_MODE=external-host` in `.env` so the [Update button](#update-button) and the [image-based deploy](deploy/) select this override.

### Next to Caddy's own HTTPS (PROXIED_HOST)

To keep Caddy's HTTPS on its own ports (the LAN name, say) and also serve one public name through a proxy in front, leave `TLS_MODE` at `https` and use `PROXIED_HOST`: that name is served over plain HTTP on the stack's `HTTP_PORT`. Multivac's main Caddy serves `playmat.multivac.club` this way:

```bash
PROXIED_HOST=playmat.multivac.club
UPSTREAM_PROXIES=172.17.0.1/32     # where that proxy's requests come from (Docker Desktop's bridge gateway)
XMAGE_ALLOWED_ORIGINS=https://multivac.local:8443,https://192.168.1.156:8443,https://playmat.multivac.club
XMAGE_PUBLIC_URL=https://playmat.multivac.club
```

```caddyfile
playmat.multivac.club {
	reverse_proxy host.docker.internal:8088
}
```

The front proxy replaces `X-Forwarded-For` with the visitor's address, and this stack believes it only from `UPSTREAM_PROXIES`, so rate limits and the server's per-address caps see each player. Only forward ports 80 and 443 to the front proxy: `HTTP_PORT` must not be reachable from the internet. A publicly trusted certificate also makes the app installable on Android, which refuses to install from the local CA.

**Cloudflare's proxy.** To put the public server behind Cloudflare's orange cloud (DDoS protection), see [CLOUDFLARE.md](CLOUDFLARE.md). It covers the origin certificate, SSL mode Full (strict), setting `UPSTREAM_PROXIES` to Cloudflare's ranges, limiting the firewall to Cloudflare, and switching back to DNS only.

## Settings

Set these in `ops/web/.env` (Compose reads it automatically) or in the environment. An empty value uses the default. The server renders `config/config.xml` from the shipped config and these variables on every start, so removing a variable restores its default. You never edit `config.xml` and you don't need to rebuild to change settings: `docker compose -f ops/web/docker-compose.yml up -d` applies them.

| Variable | Default | Meaning |
|---|---|---|
| `DOMAIN` | required | Public host name. It becomes the only allowed browser origin. |
| `TLS_MODE` | `https` | `https`: Caddy owns ports 80/443 and gets the certificates. `external`: a reverse proxy on the same Docker network holds the certificate; use `docker-compose.proxy.yml`. `external-host`: a reverse proxy on another host holds the certificate; use `docker-compose.external-host.yml`, which publishes only `HTTP_PORT`. See [Behind your own reverse proxy](#behind-your-own-reverse-proxy) and [Reverse proxy on another host](#reverse-proxy-on-another-host-external-host). |
| `PROXY_NETWORK`, `TRAEFIK_ENTRYPOINT`, `TRAEFIK_CERTRESOLVER` | `proxy`, `websecure`, empty | With `TLS_MODE=external` and `docker-compose.proxy.yml`: your proxy's Docker network, and the Traefik entrypoint and certificate resolver its labels use. |
| `PROXIED_HOST`, `UPSTREAM_PROXIES` | none (a name that matches nothing), `127.0.0.1/32` | A public name served over plain HTTP on `HTTP_PORT` for a reverse proxy in front that holds its certificate, and the range that proxy connects from, whose `X-Forwarded-For` names the client. See [Next to Caddy's own HTTPS](#next-to-caddys-own-https-proxied_host), and [CLOUDFLARE.md](CLOUDFLARE.md) for Cloudflare's proxy (several ranges, separated by spaces). |
| `LAN_IP` | empty | The host's LAN address, served too (Caddy signs a certificate for it) for devices that can't resolve `DOMAIN`. Add `https://<LAN_IP>:<HTTPS_PORT>` to `XMAGE_ALLOWED_ORIGINS`. |
| `XMAGE_ADMIN_PASSWORD` | unset | Admin password (`-Dxmage.adminPassword`). Unset: admin login is disabled. |
| `XMAGE_AUTH` | `false` | `authenticationActivated`. `true` makes players register and log in with a password. Use it on a public server. |
| `APP_NAME` | `Playmat` | Product name shown in the web client and its page title. A build argument: rebuild the `web` image (`up -d --build web`) after changing it. |
| `XMAGE_SAVE_GAMES` | `false` | `saveGameActivated`. Upstream marks game saving as unreliable. |
| `XMAGE_REPLAYS` | `true` | Record finished games with at least one human player for the web client's replays (`-Dxmage.replays`). |
| `XMAGE_REPLAY_DAYS` | `30` | Replays older than this many days are deleted. |
| `XMAGE_REPLAY_MAX` | `300` | At most this many replays are kept; the oldest go first. A replay is gzipped, about 10 kB per turn (a six-turn duel was 59 kB), so 300 replays usually take tens of megabytes. |
| `XMAGE_DISK_MIN_FREE_MB` | `3072` | Free space threshold on the `db/` disk in MB (or 5% of the disk, whichever is more). Below it, `/healthz`, the admin Overview and the staff Discord channel (at most every 6 hours) warn that the disk is nearly full. |
| `XMAGE_MEMORY` | sized to the machine | Java heap, e.g. `2g`. Empty: `XMAGE_HEAP_PERCENT` of the memory the container sees (its limit, else the host's), between 256 MB and 1 GB. The server logs the size it chose at start. |
| `XMAGE_HEAP_PERCENT` | `40` | Share of the machine's memory the heap gets when `XMAGE_MEMORY` is empty. The rest is the JVM's own memory (classes, threads, code; about 400 MB) and the system's. |
| `XMAGE_EXIT_ON_OOM` | `true` | Stop the server when the heap runs out, so Docker restarts it (in about 15 s) instead of leaving it running broken. Games in progress end either way. `false` keeps it running. |
| `XMAGE_HEAP_DUMP` | `false` | When the heap runs out, write it to `logs/heap-oom.hprof` in the logs volume (as big as the heap) to see what filled it, e.g. with Eclipse MAT. The previous dump is kept as `.old`. |
| `XMAGE_GC` | `auto` | Garbage collector: `serial` on one or two CPUs (less CPU per game there), else `g1`, which hands unused memory back while the server idles. Or `serial`, `g1`, `parallel`. |
| `XMAGE_METASPACE` | `512m` | Cap on the JVM's class memory (`-XX:MaxMetaspaceSize`). The card classes take about 260 MB. |
| `XMAGE_CDS` | `true` | `false` stops using the class archive recorded when the image was built (it makes starts faster and shares class memory). |
| `XMAGE_BASE64_INTRINSICS` | `off` | The JVM's hand-written Base64 decoder (`-XX:-UseBASE64Intrinsics` while off). Off because of Java4Shell (CVE-2026-114938), a bug in it on x86-64 CPUs with AVX-512; the server barely uses Base64, so it costs nothing measurable. `on` puts it back, for a JRE with the fix. |
| `XMAGE_COMPACT_HEADERS` | `true` | Only for an image built on JDK 25 (`--build-arg JAVA_RUNTIME=25 --build-arg JAVA_IMAGE=eclipse-temurin:25-jre`): 8-byte object headers instead of 12 (JEP 519). `false` turns them off (the class archive then goes unused). The default image runs on JDK 17, which used less memory on a 1 GB box. |
| `XMAGE_MAX_GAME_THREADS` | `4` | `maxGameThreads`: games that run at the same time. |
| `XMAGE_MAX_AI_OPPONENTS` | `4` | `maxAiOpponents`: AI players in use at once (draft bots don't count). |
| `XMAGE_MAX_SECONDS_IDLE` | `600` (shipped) | `maxSecondsIdle`: an idle player concedes after this many seconds. |
| `XMAGE_SERVER_NAME` | `mage-server` | `serverName`. |
| `XMAGE_MONTE_CARLO` | `true` | `false` takes the Monte Carlo AI off the server (and out of the web client's AI choices). It keeps every core busy for its whole think time. |
| `XMAGE_AI_THREADS` | `5`, or the CPUs when fewer | AI searches running at once for all AI players (`-Dxmage.ai.threads`). A search waiting for a thread doesn't lose think time. |
| `XMAGE_AI_NODE_SCALE` | `1` | Scales every AI skill's search budget (`-Dxmage.ai.nodeScale`), e.g. `0.5` on a slow server: faster turns, slightly weaker play. |
| `XMAGE_DB_CACHE` | an eighth of the heap, 16–150 MB | Card database cache in MB (`-Dxmage.db.cacheSizeKB`). It lives in the heap. |
| `XMAGE_GATEWAY` | `off` | `on` runs the Rust gateway in front of the bridge and sends game connections through it. Set it in `.env`: both the server and Caddy read it. See [Rust gateway](#rust-gateway). |
| `XMAGE_TRUSTED_PROXIES` | `CADDY_IP` | IPs and CIDR ranges, comma separated, whose `X-Forwarded-For` / `X-Real-IP` the bridge believes (`-Dxmage.web.trustedProxies`). The default is Caddy's fixed address on the Compose network, so no other container can claim a client address. Without it, every player appears to come from Caddy's address, and per-address login limits would hit everyone at once. |
| `XMAGE_SUBNET` | `10.89.17.0/24` | Subnet of the stack's Compose network. Change it if it overlaps another Docker network on the host (`docker network inspect`). |
| `CADDY_IP` | `10.89.17.10` | Caddy's fixed address inside `XMAGE_SUBNET`. |
| `HTTP_PORT` / `HTTPS_PORT` | `80` / `443` | Host ports Caddy publishes. Change them when another web server already owns 80/443. |
| `XMAGE_ALLOWED_ORIGINS` | `https://$DOMAIN` | Browser origins the bridge accepts. Include the port when `HTTPS_PORT` isn't 443. |
| `XMAGE_ALLOWED_ORIGINS` | `https://$DOMAIN` | Set by Compose. Browser origins allowed to open a game connection. |
| `XMAGE_MAILGUN_API_KEY`, `XMAGE_MAILGUN_DOMAIN` | empty | Mailgun account for registration and password-reset mail. |
| `XMAGE_MAILGUN_BASE_URL` | `https://api.mailgun.net/v3` | Mailgun's API address. `https://api.eu.mailgun.net/v3` for a domain in Mailgun's EU region. |
| `XMAGE_MAIL_SMTP_HOST`, `XMAGE_MAIL_SMTP_PORT`, `XMAGE_MAIL_USER`, `XMAGE_MAIL_PASSWORD`, `XMAGE_MAIL_FROM` | empty | SMTP instead of Mailgun. The server uses SMTP when `XMAGE_MAIL_USER` is set. Port 465 speaks TLS from the start; port 587 upgrades with STARTTLS. `XMAGE_MAIL_FROM` defaults to the user. For Purelymail: `smtp.purelymail.com`, port `587`, the mailbox's full address as user. A mail server that doesn't answer is given up on after 10 seconds. |
| `XMAGE_MAIL_SMTP_STARTTLS` | `false` | `true` uses STARTTLS on any port (and refuses to log in if the server can't upgrade). Port 587 always uses it. |
| `XMAGE_TURNSTILE_SITE_KEY`, `XMAGE_TURNSTILE_SECRET` | empty | [Cloudflare Turnstile](https://developers.cloudflare.com/turnstile/) on registration and access requests (`-Dxmage.turnstile.*`). Both set: the web client shows the widget and the server checks each token with Cloudflare (5 s timeout); a missing or failed token, or Cloudflare not answering, refuses the registration. Create the widget for `DOMAIN` (and `localhost`, for the Android app). The secret is a secret. Independently, the server allows 3 new accounts an hour and 10 a day per client address, and the same for access requests. |
| `XMAGE_DISCORD_WEBHOOK` | empty | Discord webhook address (`-Dxmage.discordWebhook`). Set: public tables, events starting and matches starting are posted to that channel (see [Discord notifications](#discord-notifications)). A secret: anyone with it can post to the channel. |
| `XMAGE_DISCORD_STAFF_WEBHOOK` | empty | A second webhook for staff news: access requests, player reports and staff role changes (`-Dxmage.discordStaffWebhook`). Empty: those go to `XMAGE_DISCORD_WEBHOOK`. A secret. |
| `XMAGE_CAREER` | `on` | `off` turns the optional single-player Career off. It needs accounts either way: without them nobody's collection would be safe. Progress is kept in `career.db`. |
| `XMAGE_SEASON_START` | `2026-11-01` | The first Ranked and League season's start, a date (UTC). Seasons follow one another from it. |
| `XMAGE_SEASON_MONTHS` | `2` | Each season's length in months, 1 to 24. Changing either later never takes the ladder back a season. |
| `XMAGE_ACCESS` | `open` | Who may play (`-Dxmage.access`): `open`, or `allowlist` for a contributors server. Read on the first boot only, then switched in `/admin`. `allowlist` needs `XMAGE_AUTH=true`. See [Contributors server](#contributors-server). |
| `XMAGE_OWNER` | empty | The owner's account name (`-Dxmage.owner`), always let in. |
| `XMAGE_ALLOWLIST` | empty | The first boot's allowlist (`-Dxmage.allowlist`): account names and emails, comma separated, or `@/path` to a file in the container with one per line (`#` starts a comment). |
| `XMAGE_GITHUB_CLIENT_ID`, `XMAGE_GITHUB_CLIENT_SECRET` | empty | An OAuth app for Sign in with GitHub (`-Dxmage.github.*`). Its callback URL is `XMAGE_PUBLIC_URL/auth/github`. Both set: the sign-in screen offers GitHub. The secret is a secret. |
| `AUTH_TRUSTED_HEADER` | empty (off) | Single sign-on: the header a sign-on proxy in front sets to the signed-in user's name, such as `Remote-User` (`-Dxmage.auth.trustedHeader`). Needs `XMAGE_AUTH=true`. See [Single sign-on](#single-sign-on). |
| `AUTH_TRUSTED_PROXIES` | none (`255.255.255.255/32`) | The addresses (space separated) the sign-on proxy connects to Caddy from. Caddy keeps `AUTH_TRUSTED_HEADER` only on their requests and deletes it from all others. Set it with single sign-on; it doesn't follow `UPSTREAM_PROXIES`. Never Cloudflare's ranges. |
| `XMAGE_PASSWORD_SIGNIN` | `true` | `false` with single sign-on: it is the only way in. Password sign-in, registration, reset codes, remembered devices and Sign in with GitHub are off (`-Dxmage.auth.passwordSignIn`). The admin password still works. Refuses to start without `AUTH_TRUSTED_HEADER`. |
| `XMAGE_TRUSTED_HEADER_STRIP_DOMAIN` | `false` | `true`: a header value `alice@example.com` signs in as `alice` (Tailscale logins, proxies that send an email). Only safe when every user shares one domain. |
| `XMAGE_GITHUB_REPO`, `XMAGE_GITHUB_TOKEN` | empty | `owner/name` of a repository whose people get in to a contributors server by signing in with GitHub, fetched every 6 hours: its collaborators when the token can read them, its public contributors without a token. |
| `XMAGE_OIDC_DISCOVERY`, `XMAGE_OIDC_CLIENT_ID`, `XMAGE_OIDC_CLIENT_SECRET` | empty | An identity provider (OpenID Connect: Pocket ID, Keycloak, Authentik, ...) for passwordless sign-in (`-Dxmage.oidc.*`), addressed by its discovery document URL. Its callback URL is `XMAGE_PUBLIC_URL/auth/oidc`. All three set: the sign-in screen offers it, like GitHub. The secret is a secret. See [Sign in with an identity provider](#sign-in-with-an-identity-provider). |
| `XMAGE_OIDC_LABEL` | `OIDC` | The name on the sign-in button: "Sign in with Pocket ID". |
| `XMAGE_OIDC_ONLY` | `false` | `true` makes the identity provider the only sign-in method: typed-password sign-in, registration, password resets and GitHub are refused, while remembered devices, reconnections, access requests and the admin console keep working. Needs the provider set and `XMAGE_AUTH=true`. See [Sign in with the identity provider only](#sign-in-with-the-identity-provider-only). |
| `XMAGE_OIDC_ADMIN_GROUP` | empty | The name of a user group in the identity provider: players whose sign-in's ID token carries it open the admin console on their own session, with no password, for as long as that session lives. The sign-in asks for the provider's `groups` scope automatically. Don't restrict the client to that group in the provider (non-members would be refused sign-in). See [Sign in with an identity provider](#sign-in-with-an-identity-provider). |
| `XMAGE_OIDC_SCOPE` | `openid profile email` | The sign-in request's full scope. When `XMAGE_OIDC_ADMIN_GROUP` is set, `groups` is appended when it is not there yet. |
| `XMAGE_OIDC_GROUPS_CLAIM` | `groups` | The name of the ID token claim that carries the provider's groups (IdP-specific). |
| `XMAGE_PUBLIC_URL` | `https://$DOMAIN` | The web client's public address (`-Dxmage.publicUrl`), for join links in Discord posts. Include the port when `HTTPS_PORT` isn't 443. Empty: posts without links. |
| `XMAGE_KOFI_TOKEN` | empty | Ko-fi's webhook verification token (`-Dxmage.kofi.token`). Set: Ko-fi payments are taken at `https://DOMAIN/hooks/kofi`. A secret. See [Support and the monthly goal](#support-and-the-monthly-goal). |
| `XMAGE_GITHUB_SPONSORS_SECRET` | empty | The GitHub Sponsors webhook's secret (`-Dxmage.githubSponsors.secret`). Set: sponsorship events are taken at `https://DOMAIN/hooks/github-sponsors`. A secret. |
| `XMAGE_HOOKS_PORT` | `17174` | The server's listener for webhooks and players' card art (`-Dxmage.hooksPort`), reached by Caddy only (`/hooks/*`, `/public/*`, `/card-art/*`). `0` turns it off, and [card art](#card-art) with it unless the Rust gateway is on. Keep 17174: the Caddyfile forwards there. |
| `XMAGE_UPDATE_CHECK` | `on` | The admin console's Updates section (admins and the owner) asks the registry which build the published `master` (or, for a release image, `latest`) tag holds, and GitHub which commits it brings. It looks only when staff open it, keeps the answer for an hour, and makes no calls on its own. `off`: none of those calls are made. See [Updating your server](#updating-your-server). |
| `XMAGE_CONTACT_EMAIL` | empty | The address the privacy policy and terms (`/privacy`, `/terms`) give for questions about players' data. Empty: they point players to Feedback. |
| `XMAGE_JAVA_OPTS` | empty | Extra JVM flags. |
| `BACKUP_AT` | `03:30` | Time of the daily backup, as `HH:MM` in `TZ`. |
| `BACKUP_KEEP` | `14` | Number of backups to keep. |
| `BACKUP_MIN_FREE_MB` | `1024` | A backup that would leave less than this free on the backups disk fails before it starts (and staff are told, as for any failed backup). |
| `TZ` | `UTC` | Time zone for `BACKUP_AT`. |
| `WS_RATE_LIMIT` / `WS_RATE_WINDOW` | `30` / `1m` | New game connections (`/ws` requests) Caddy lets one client address open per window. Over it: `429` with `Retry-After`. |
| `IMG_API_RATE_LIMIT` / `IMG_API_RATE_WINDOW` | `300` / `1m` | Scryfall lookups (`/img/api/*`) per client address per window. Pictures (`/img/cards/*`, `/img/backs/*`) are not limited. |
| `HOOKS_RATE_LIMIT` / `HOOKS_RATE_WINDOW` | `60` / `1m` | Payment webhooks and the public goal (`/hooks/*`, `/public/*`) per client address per window, at Caddy. The server allows 30 a minute per address on its own. |
| `IMGCACHE_IMAGES_MAX_SIZE` | `20g` | Disk cap of the picture cache. The least recently used files go first. |
| `IMGCACHE_API_MAX_SIZE` | `1g` | Disk cap of the lookup cache. |
| `IMGCACHE_API_RATE` / `IMGCACHE_API_BURST` | `10r/s` / `20` | Requests per second the image cache sends to `api.scryfall.com` for the whole site (cache misses only), and how many more may queue before it answers `429`. |
| `IMGCACHE_CARDS_UPSTREAM` / `IMGCACHE_BACKS_UPSTREAM` / `IMGCACHE_API_UPSTREAM` | `https://cards.scryfall.io` / `https://backs.scryfall.io` / `https://api.scryfall.com` | Where the image cache gets pictures, card backs and lookups. Point them at your own Scryfall mirror: see [Your own Scryfall mirror](#your-own-scryfall-mirror). |
| `IMGCACHE_FALLBACK` | `off` | `on`: what the mirror doesn't have (404) or can't answer (502/504) comes from Scryfall instead. |
| `IMGCACHE_UPSTREAM_TLS_VERIFY` | `on` | `off` accepts a mirror's self-signed certificate. Plain `http://` mirrors don't need it. |

Secrets can also come from files: `XMAGE_ADMIN_PASSWORD_FILE`, `XMAGE_MAIL_PASSWORD_FILE`, `XMAGE_MAILGUN_API_KEY_FILE`, `XMAGE_DISCORD_WEBHOOK_FILE`, `XMAGE_DISCORD_STAFF_WEBHOOK_FILE`, `XMAGE_GITHUB_CLIENT_SECRET_FILE`, `XMAGE_GITHUB_TOKEN_FILE`, `XMAGE_OIDC_CLIENT_SECRET_FILE`, `XMAGE_TURNSTILE_SECRET_FILE`, `XMAGE_KOFI_TOKEN_FILE` and `XMAGE_GITHUB_SPONSORS_SECRET_FILE` take precedence over the plain variables. To use them, mount the file and add the variable to the `xmage` service. The JVM gets its flags through a private argument file, so the admin password and the webhook address don't show up in `ps`.

Invalid values (for example `XMAGE_AUTH=yes`) stop the server at start with a message that names the variable.

**Why these defaults.** They target a small box, 2 vCPU and 2–4 GB RAM. Every running game and every AI opponent takes CPU, and AI turns can spike it, so 4 games and 4 AI players at once keep the server responsive. The heap follows the machine's memory on its own. Raise the game and AI limits on bigger hardware.

### Rust gateway

The server is moving to Rust a piece at a time ([docs/RustMigration.md](../../docs/RustMigration.md)). The first
piece is a gateway that takes the browsers' game connections in front of the Java bridge. It makes the game-state
patches itself, so Java no longer has to, and it can later send each kind of call to Rust or to Java.

`XMAGE_GATEWAY=on` in `.env` turns it on. The server container then also runs `playmat-gateway` on port 17180, and
Caddy sends `/ws` there. If the gateway stops answering, Caddy sends new connections straight to the bridge for 30 s
and the container restarts the gateway. `off`, the default, leaves things as they were.

| Variable | Default | Meaning |
|---|---|---|
| `XMAGE_GATEWAY_STATE_DIFFS` | `true` | `false` lets Java make the state patches again. |
| `XMAGE_GATEWAY_MAX_OUTGOING_BYTES` | `16777216` | Bytes waiting for one slow client before it is disconnected. |
| `XMAGE_ROUTE_CATALOG` | `java` | Where the card catalog's calls go: `java`, `rust` or `shadow` (both run, Java answers, differences are counted and logged). Rust answers `lookupCards`, `searchCards`, `deckValidate` (the constructed formats), `getExpansionSets` and `getBasicLandSets` from the card catalog the server exports ([docs/rust/Catalog.md](../../docs/rust/Catalog.md)); the group's other calls stay with Java, and so do the searches and formats Rust doesn't cover yet (`playmat_gateway_declined_total` counts them, and `playmat_gateway_declined_method_total` by method). |
| `XMAGE_ROUTE_ACCOUNT` | `java` | The same for the account calls. Rust answers deck sync (`deckSyncList`, `deckSyncGet`, `deckSyncPut`, `deckSyncDelete`) on the bridge's own `db/web_decks.db`, so either side reads what the other wrote ([docs/rust/Decks.md](../../docs/rust/Decks.md)). In `shadow`, Rust's change is rolled back and Java stores it. |
| `XMAGE_SHADOW_USERS` | everyone | Comma-separated user names (any case). When set, `shadow` routes run Rust only for these users; everyone else's calls go to Java alone. A way to try a group on a few accounts first. |
| `XMAGE_ROUTE_DECKIMPORT` | `java` | The same for importing decks by link (`deckImportFromUrl`, `deckImportSources`) from Archidekt, TCGplayer, MTGTop8, Scryfall and ManaBox ([docs/rust/DeckImport.md](../../docs/rust/DeckImport.md)). In `shadow`, both sides fetch the deck. |
| `XMAGE_ROUTE_ACCESS`, `XMAGE_ROUTE_STAFF`, `XMAGE_ROUTE_ADMIN` | `java` | The same for the staff console. Rust answers the calls that live in the bridge's `db/web_admin.db` and `db/web_reports.db` and nowhere in Java's memory: `staffMe`, `adminStaff`, `adminAudit`, `adminGetReports`, `adminCloseReport`, `adminClientErrors`, `adminClientErrorResolve`, `adminAllowAdd`, `adminInviteCreate`, `adminInviteRevoke` and `inviteCheck` ([docs/rust/Admin.md](../../docs/rust/Admin.md)). The groups' other calls stay with Java. In `shadow`, Rust's change is rolled back and Java makes it. |
| `XMAGE_ROUTE_ACCOUNTS`, `XMAGE_ROUTE_SUPPORT` | `java` | The same for staff's feedback inbox (`adminFeedback`, `adminFeedbackMark`) and support's records: `supportPerks`, `supportNoticeSeen`, `supportSetWall`, `adminSupportLedger`, `adminSupportLink`, `adminSupportRevoke`, `adminSupportGrant` and `adminContributorGrant` ([docs/rust/Support.md](../../docs/rust/Support.md)). The support status, players' looks and the Ko-fi and GitHub hooks stay with Java. |
| `XMAGE_ROUTE_CAREER`, `XMAGE_ROUTE_CAREERPROGRESS` | `java` | The same for the Career's records in `db/career.db`: `careerCollection`, `careerDeck`, `careerGameResult`, `careerShowProgress`, `careerLevels`, and `careerStarters`, `careerCosmetics`, `careerOpponents`, `careerAchievements`, `careerQuests`, `careerRerollQuest`, the capsule shop (`careerMachines`, `careerBuyTokens`, `careerPull`), `careerEquipStyle`, `careerCraft` (with the card catalog), `careerStart` and `careerSaveDeck` from the views Java writes to `XMAGE_CAREER_EXPORT` (`db/career-views.json`) ([docs/rust/Career.md](../../docs/rust/Career.md)). Quests and pulls roll the same seeded dice on both sides (career.db's secret), so `shadow` compares them. Everything else in the Career, packs, drafts, the modes and the games it starts, stays with Java. |
| `XMAGE_ROUTE_CAREERPAYOUTS` | `java` | Who pays a finished game in the Career (coins, XP, quests, achievements, masteries, the nemesis): `java`, `shadow` (Java pays and keeps the rows before and after in `payout_events`; the gateway replays each payout on a copy and counts differences as `matchEnded`/`gameEnded` in the shadow metrics) or `rust` (Java stores the payout and the gateway pays it, for roster duels and games outside Career tables; the modes stay with Java). Needs `XMAGE_GATEWAY=on`; never set by `XMAGE_ROUTE_DEFAULT` or rollouts. Switching back to `java` pays what's left pending at the next start ([docs/rust/Payouts.md](../../docs/rust/Payouts.md)). |
| `XMAGE_ROUTE_CARDART` | `java` | The same for players' card art: `cardArtUpload`, `cardArtRemove`, `cardArtOf`, `adminCardArt`, `adminCardArtRemove`, on the same `db/card_art.db` ([docs/rust/CardArt.md](../../docs/rust/CardArt.md)). The pictures themselves always come from the gateway while it is on. |
| `XMAGE_ROUTE_DEFAULT`, `XMAGE_ROUTES_FILE` | `java` | The route for every other group, and a file with routes by group, by method and rollout percentages (`rust/crates/playmat-protocol/src/routes.rs`). |
| `XMAGE_GATEWAY_TOTALS` | `saved/gateway-totals.json` | A file where the gateway keeps its shadow counters (by method), declined calls and hosted games (started, and ended by how) across restarts and deploys, with what each day added (UTC, the last 90 days). Written every 30 seconds and when the gateway stops; `/metrics` counts on from it. Each shadow difference is also appended to `differences.log` in the same folder (time, method, where it differed), which starts again past 2 MB (the previous file is kept as `differences.log.1`). |
| `XMAGE_GATEWAY_LOG` | `info` | Log level, e.g. `debug`. |

The gateway trusts `X-Forwarded-For` from `XMAGE_TRUSTED_PROXIES` only, and passes the bridge nothing else that
sets who a client is. Its counters (connections, calls by route, patches and the bytes they saved) are at `/metrics` on
port 17180, which only the Compose network reaches. `docker compose exec xmage playmat-gateway health` checks it.

`/metrics` starts again from zero only for the counters that don't matter across a restart. The shadow comparisons,
declined calls and hosted games count on from `XMAGE_GATEWAY_TOTALS`, and `/totals` gives that file as JSON: `since`
(when counting started), `total`, `days` (what each day added) and `last7` (the last seven days, today's included). A
group is ready for `rust` after a week of `shadow` with no difference, which is `last7.shadow` with `0` as every
method's second number:

```bash
docker compose exec xmage sh -c 'wget -qO- localhost:17180/totals' | jq '.last7'
```

### Rust AI

A new AI written in Rust ([docs/rust/Ai.md](../../docs/rust/Ai.md)) can play the AI's seat in one-on-one games. It
decides in milliseconds where the Java AI can take seconds. Java still runs the game: the Rust AI keeps a copy of it in
step, and whenever the copy differs from Java's game, the Java AI takes the seat back for the rest of that game.

| Variable | Default | Meaning |
|---|---|---|
| `XMAGE_AI_BACKEND` | `java` | `rust` lets the Rust AI play. |
| `XMAGE_RUST_AI_USERS` | none | Comma-separated user names (any case), or `*` for everyone: whose games against the AI it plays. Empty: nobody's. |
| `XMAGE_RUST_VIEWS_EVERY` | `10` | Every n-th question to the player, the Rust copy also renders the player's view and compares it with the one Java sent ([docs/rust/Views.md](../../docs/rust/Views.md)). `0` turns it off. It never changes the game. |
| `XMAGE_RUST_PROMPTS` | `1` | The Rust copy also renders the player's prompts (the question's message, buttons and choices) and writes the game log, and compares both with Java's ([docs/rust/Views.md](../../docs/rust/Views.md#prompts-and-the-game-log)). `0` turns it off. It never changes the game. |
| `PLAYMAT_AI_POLICY` | `playouts` | Who answers the Rust AI's decisions, here and in Rust-hosted games: `playouts` (the default search), `mcts` (Monte Carlo tree search on up to 4 threads, `PLAYMAT_AI_THREADS`: as strong in the benchmarks, far more CPU), `quick` (no search, weakest), `random`, `net` (the trained network alone: fast, weaker than the search), `netsearch` (the network with a search that never sees hidden cards: about skill 2's strength), `gumbel` (the same with Gumbel candidate selection, slightly weaker) or `ismcts` (the same with a tree search over both seats' answers: about as strong as `netsearch` in our tests). See [docs/rust/Ai.md](../../docs/rust/Ai.md#one-decision-at-a-time-policies). |
| `XMAGE_ENGINE` | | `java` turns every Rust part off. |

It plays a game when it's one player against one AI from opening hands, and every card in both decks is verified for
the Rust engine (for now, the Pioneer and Standard Career school decks' cards and a few Pioneer decks more,
[docs/rust/Engine.md](../../docs/rust/Engine.md)). The log says `Rust AI plays seat …` when it starts, `Rust AI stops
in …` with the reason when it hands a game back, and, for a listed player's game that doesn't qualify, which cards
aren't verified. At the end of each game it logs `Rust views in …: n compared, m differ` with the fields that differed
and an example of each; the admin console's Overview adds up the games and views since the server started. Try it on
staff first, e.g.
`XMAGE_AI_BACKEND=rust` and `XMAGE_RUST_AI_USERS=neri`, then `up -d`.

### Rust-hosted games

The Rust engine can also play a whole game, against the AI or between two people, with no Java game behind it
([docs/rust/GameHost.md](../../docs/rust/GameHost.md), step D). Java still makes the table and the match; when the game
starts, it hands the game to the gateway, which plays it and reports the result back. It needs the gateway
(`XMAGE_GATEWAY=on`); it's off by default and still being tried.

| Variable | Default | Meaning |
|---|---|---|
| `XMAGE_RUST_HOST_USERS` | none | Comma-separated user names (any case), or `*` for everyone: whose qualifying games the Rust engine hosts. Empty: nobody's. Setting it also turns hosting on in the gateway (`XMAGE_RUST_HOST=on`). |
| `XMAGE_RUST_OPT_IN` | off | `on`: every player can turn the Rust engine on for themselves in Settings → Gameplay ("Play on the Rust engine", marked beta). Their qualifying games are then hosted as a listed player's are. The board shows a "Rust engine" chip, and the first view of each such game a short note. Setting it also turns hosting on in the gateway. |
| `XMAGE_RUST_HOST_RECORDS_KEEP` | `500` | How many hosted games' records the gateway keeps in `saved/host-games` (the `xmage-saved` volume); the oldest go first. |
| `XMAGE_ENGINE` | | `java` keeps every game on Java. |

A game qualifies when it's one player against one AI, or two people, not a Career game, a tournament or a draft, and
not a setup game, every human player is listed or opted in and connected through the gateway (both through the same
one, for a game between people), and every card in both decks is verified for the Rust engine. A game resumed from a save made on
the Rust engine carries on there. In a match of more than one game
(best-of-three), each game is checked and hosted on its own: Java keeps the score and runs sideboarding, the last
game's loser chooses who plays first, and a game whose deck gains a card that isn't verified after sideboarding plays on
Java.
The log says `Rust host: plays …'s game` when it hosts one, `Rust host: game … ended after n turns` at its end, and,
for a listed player's game that doesn't qualify, why. The table's priority timer and buffer time work as on Java: a
player whose time runs out loses the match, and each game of a match keeps the time left from the earlier ones. The
table's options are played too (starting life, free mulligans, the AI's skill, rollbacks); a table the host can't
play as set (another game type or mulligan, a hand size other than 7, a companion) stays on Java. Hosted games pay
the Career as Java's do (XP, quests, stats), have replays in History when `XMAGE_REPLAYS` is on, the default (the gateway writes them to
`saved/replays`, `XMAGE_RUST_HOST_REPLAYS`), and take undo, rollbacks, pass-after-cast and the mana payment modes.
Spectators can watch them, and a player can have the game open in more than one tab. Against the AI the solo tools
work too: each turn's start is saved (Java stores the game's calls so far, which the host plays again silently to
carry the game on), so saves, "Try this turn again" and what-ifs work, and so do advice and the practice tools. A
save made on the Rust engine can only be resumed while hosting is on. Between people, a rollback asks the other
player first, as on Java. Not there yet: the Career's assists (Career tables stay on Java), tournaments and drafts. If the host fails mid-game, the
client shows the error and the game ends as a draw. Conceding a game ends that game; leaving the match, or no answer for 30
minutes, ends the match. If a player stays away (or the gateway is gone) for 35 minutes, the game ends as their loss
and they leave the match.

The gateway's `/metrics` counts the hosted games: `playmat_gateway_host_games_open`,
`playmat_gateway_host_games_started_total`, and `playmat_gateway_host_games_ended_total` by `how`: `over` (played
out), `conceded` (the game or the match), `timed out` (a player's priority timer ran out, which loses the match),
`stopped`, `error` and `panic`. The last two are games the host lost, which end as draws; step E widens hosting after a week without them.
These counters survive deploys (`XMAGE_GATEWAY_TOTALS`), and `/totals` has them by day: `last7.host_games_ended` is step
E's week.

Each hosted game leaves a record in `saved/host-games/<game id>.jsonl`: its start, the player's answers, the game log
and the end. It holds the player's name, decks and plays, and stays on the server. The game log alone is often
enough to see what happened. `host-replay` plays the game again exactly
([docs/rust/GameHost.md, "Game records"](../../docs/rust/GameHost.md#game-records)):

```bash
sudo docker cp xmage-xmage-1:/opt/xmage/saved/host-games/<game id>.jsonl .
cargo run --release -p playmat-host --bin host-replay -- <game id>.jsonl
```

### Small VPS (1 vCPU, 1 GB)

The server runs a group's evening on a 1 vCPU / 1 GB VPS. Start from the preset, which lowers the limits to what one CPU keeps responsive and shrinks the picture cache to fit a small disk:

```bash
cat ops/web/small-vps.env >> ops/web/.env
```

- The image ships its card database and a class archive, so the first start takes seconds and no memory goes to building the database.
- The heap comes out at about 400 MB and the GC at Serial; the server uses about 700 MB in all.
- Add 1 GB of swap as a cushion (`fallocate -l 1G /swapfile && chmod 600 /swapfile && mkswap /swapfile && swapon /swapfile`, plus a line in `/etc/fstab`). The server shouldn't need it, but a Docker build on the same box does.
- Build the images on another machine and push them, or build with nothing else running. A build needs more than 1 GB.
- When every game slot is busy, a new game waits for one, and its players are told so in the game chat. The web client's home screen says when the server is full.

### Building on another machine (ARM boxes)

The card build takes minutes and gigabytes even on a fast machine, so a small box is better off receiving built images. Both Dockerfiles build for another architecture with their heavy stages native (`--platform=$BUILDPLATFORM`): the jars, the card database and the web client are the same everywhere, and Go cross-compiles Caddy. An Apple Silicon Mac builds ARM images (an Oracle Cloud Ampere box) natively; an x86 machine with `docker buildx` emulates only the runtime stage.

From a clean clone (the build context is the whole tree, so a working copy with build output sends gigabytes):

```bash
git clone --depth 1 https://github.com/arcanite24/playmat build-src && cd build-src
podman build --platform linux/arm64 -f ops/web/Dockerfile.server -t xmage-web-server:local .
podman build --platform linux/arm64 -f ops/web/Dockerfile.web -t xmage-web:local .
ops/web/ship-images.sh <ssh-host> podman
```

`ship-images.sh` loads both images on the host over SSH and restarts it with `up -d --no-build`. The host keeps a checkout of the repository with its `.env` in `~/xmage-server`. A host set up for image-based deploys (`ops/web/deploy/setup-deploy-user.sh`) runs from `/srv/playmat` instead. Don't ship images to it: deploy a release or a `sha-<7>` build (see [Upgrade](#upgrade)).

## Accounts and moderation

With `XMAGE_AUTH=true`, players register in the web client with a name, an email address and a password they choose. A forgotten password is reset with a six-digit code sent by mail: it works for 30 minutes and 5 tries. Configure Mailgun or SMTP (above), or players can't reset passwords. The web client asks the server (`serverInfo`) whether accounts and mail are on and shows only the forms that work. With GitHub or the identity provider set up, the sign-in screen offers them too, as passwordless sign-ins; the provider's setup is in [Sign in with an identity provider](#sign-in-with-an-identity-provider).

With mail on, the welcome mail carries a six-digit code that confirms the player's email address; Home and Settings, Account let them type it or ask for a new one (once a minute, five an hour). A password reset by mailed code, and Sign in with GitHub or the identity provider, confirm the address too. Confirmed addresses are kept in `web_admin.db`, and the admin console marks them. Unconfirmed accounts play everything. When someone registers with an address held by an account that never confirmed it, was registered more than 48 hours ago and hasn't signed in for 48 hours, the address moves to the new account and the audit log records it (`user.email.release`), so a squatter can't keep an owner out.

Accounts are kept in `db/authorized_user.db` (SQLite). Servers from before Nov 2026 kept them in `db/authorized_user.h2`: the first start after updating copies every account and remembered device to SQLite and logs `Accounts: N accounts copied from H2`. The H2 file stays as it was. To go back, set `XMAGE_ACCOUNTS_DB=h2` and restart: the SQLite accounts are copied into the H2 file, so nothing made since is lost, and the SQLite file is renamed `authorized_user.db.rolled-back-<time>`. Removing the setting later copies them to SQLite again.

Signed-in players' decks sync to their account (`web_decks.db`), so they follow the player to another browser. Without accounts, decks stay in each browser.

The admin console is at `https://DOMAIN/admin`. Sign in with `XMAGE_ADMIN_PASSWORD`. It shows players online, tables and games, CPU, memory and the size of messages sent to web clients, and lets you mute, lock out, deactivate or disconnect a player, remove a table and send a message to everyone. Players report each other from the lobby's player menu or a profile. Reports wait in the console's Reports tab until an admin closes them. Every admin action is recorded in the Audit tab (`db/web_admin.db`). Web client crashes appear under Client errors and in the server log (logger `mage.web.clientErrors`).

## Contributors server

A contributors server lets in only the people on its allowlist: for builds from `master` that aren't ready for everyone. Start one closed, so it is never open by accident:

```sh
XMAGE_AUTH=true
XMAGE_ACCESS=allowlist
XMAGE_OWNER=yourname
XMAGE_ALLOWLIST=alice,bob@example.com
```

The mode and the starting list are read on the very first boot only (they live in `db/web_admin.db` after that), so editing `.env` later changes nothing: use the console's Access tab. There you can:

- switch between open and allowlist. Switching to allowlist lists who would be signed out first, and asks for a reason.
- add people by account name or by email (any account registered with that address), with a note such as a GitHub handle. Taking someone off signs them out.
- make invite links (`https://DOMAIN/join?invite=...`) with a number of uses and an expiry. An invite registers the account and puts it on the list. Invites can be revoked.
- approve or decline requests. Without an invite, people ask from the sign-in screen with a name, an email and a note, three times an hour per address at most. Each request is posted to the staff Discord channel (`XMAGE_DISCORD_STAFF_WEBHOOK`, or `XMAGE_DISCORD_WEBHOOK` without one). Approving allowlists the email address and, when mail is set up, tells the person.
- set a notice shown on sign-in and Home, such as "builds from master, data may be reset".

With Sign in with GitHub set up (`XMAGE_GITHUB_CLIENT_ID` and `XMAGE_GITHUB_CLIENT_SECRET`, an OAuth app made at github.com/settings/developers with the callback URL `https://DOMAIN/auth/github`), players can sign in with their GitHub account instead of a password. The first time, the server makes them an account named after their GitHub login (or one they pick when that name is taken), with their verified GitHub email; an existing account with that email is used instead, but only once that account has confirmed the address here (an unconfirmed one is refused with a message to confirm it in Settings first, so nobody can pre-register an address and wait for its owner). The sign-in only finishes in the browser tab that started it. With `XMAGE_GITHUB_REPO` set too, the repository's people are let in without being listed. The Access tab shows when that list was last fetched.

The owner and the admin console are always let in. The check runs at registration, sign-in, on a remembered device and on a restored session. Every change is in the console's Audit tab.

To run a contributors server next to an open one on the same host, give it its own Compose project and ports, for example `docker compose -p playmat-dev -f ops/web/docker-compose.yml --env-file ops/web/.env.dev up -d` with a different `DOMAIN`, `HTTP_PORT`/`HTTPS_PORT`, `XMAGE_SUBNET` and `CADDY_IP`. The volumes are named after the project, so the two servers don't share accounts or data.

## Single sign-on

Behind a sign-on proxy (Authelia, Authentik's proxy outpost, oauth2-proxy, `tailscale serve`), players can sign in with it instead of a Playmat password. The proxy names the signed-in user in a header; Playmat believes it. The design and threat model are in [docs/TrustedHeaderAuth.md](../../docs/TrustedHeaderAuth.md); the site's [Single sign-on](https://arcanite24.github.io/playmat/docs/sso.html) guide is the short version.

1. Put the stack behind the proxy as in [Behind another reverse proxy](#behind-another-reverse-proxy), with the sign-on check on every path, `/ws` included.
2. Set `XMAGE_AUTH=true` and `AUTH_TRUSTED_HEADER` to the proxy's header: Authelia `Remote-User`, Authentik `X-authentik-username`, oauth2-proxy `X-Forwarded-Preferred-Username` (or `X-Forwarded-User`), Tailscale `Tailscale-User-Login` with `XMAGE_TRUSTED_HEADER_STRIP_DOMAIN=true`. Set `AUTH_TRUSTED_PROXIES` to the address the sign-on proxy connects from, usually the same as `UPSTREAM_PROXIES` here. It has to be set: it defaults to trusting nobody, so that widening `UPSTREAM_PROXIES` (to a CDN's ranges, say) never lets anyone else send the header.
3. `up -d`. The sign-in screen of a player who came through the proxy says **Continue as <name>**, and signs in by itself on later visits until they sign out.

How the header is trusted:

- Caddy deletes `AUTH_TRUSTED_HEADER` from every request whose TCP peer isn't in `AUTH_TRUSTED_PROXIES` (`remote_ip`, never a forwarded address), before any route.
- The server reads it only in the WebSocket handshake, and only when the peer is in `XMAGE_TRUSTED_PROXIES` (Caddy). The name is fixed for the connection: a login on it as any other name is refused, and no call can change it. Reconnects carry the header again.
- The sign-on proxy must replace a client's own copy of its header. The ones above do; a hand-written nginx `auth_request` must use `proxy_set_header`.

Accounts:

- The first sign-in uses the account with that name in any case, or makes one (3 to 14 letters, digits or underscores) with a random password and no email. New accounts pass the same gates as registration: a contributors server's allowlist and the admin console's closed registration. The audit log records them (`access.sso.register`).
- Roles, bans, locks and deactivation stay in the admin console. Groups from the sign-on aren't mapped to roles.
- Accounts link by name, so whoever controls a name in the sign-on controls that account, `XMAGE_OWNER` included. Use a sign-on where the admin, not the players, picks user names.
- Existing accounts keep everything when the sign-on names match. Playmat has no rename, so change the name on the sign-on side where they differ. Start with `XMAGE_PASSWORD_SIGNIN=true` (both work), then turn passwords off once everyone has signed in once.
- Turning single sign-on off later: the accounts it made have no known password. Players add an email in Settings, Account and reset it, or staff make a reset code in the console.

With `XMAGE_PASSWORD_SIGNIN=false`, every account login needs the header: passwords, remembered devices and restore tokens alone are refused. The admin password (`XMAGE_ADMIN_PASSWORD`) still opens the console.

**Check it.** From a machine that reaches Playmat without the proxy, send the header and ask who you are; the answer must have no `signOn`:

```sh
echo '{"jsonrpc":"2.0","id":1,"method":"serverInfo","params":[]}' | websocat -n1 -H 'Remote-User: owner' wss://DOMAIN/ws
```

Docker can make every client look like the bridge gateway (rootless Docker, the userland proxy). If `AUTH_TRUSTED_PROXIES` is that gateway, everyone who reaches the stack's ports directly counts as the proxy. Keep `HTTP_PORT` and `HTTPS_PORT` reachable only by the proxy (bind them to `127.0.0.1`, or firewall them).

**The Android app** opens its game connection itself, without the sign-on's cookie, so the proxy turns it away and it can't use single sign-on. For the app, keep `XMAGE_PASSWORD_SIGNIN=true` and a route to Caddy that skips the proxy; the header is absent there and players use passwords.
## Sign in with an identity provider

With `XMAGE_OIDC_DISCOVERY`, `XMAGE_OIDC_CLIENT_ID` and `XMAGE_OIDC_CLIENT_SECRET` set, players can sign in through an identity provider instead of a password, the same as with GitHub. Any OpenID Connect provider works, addressed by its discovery document; Pocket ID is the one most selfhosters run. The first sign-in makes the player an account named after the provider's display name (or one they pick when that name is taken), with the provider's verified email; an account that already has that email is used instead, but only once that account has confirmed the address here (an unconfirmed one is refused with a message to confirm it in Settings first, so nobody can pre-register an address and wait for its owner), and the sign-in gives a remembered device. A provider email that isn't verified yet never matches or creates an account, and the player is told to verify it in the provider. The sign-in only finishes in the browser tab that started it.

**Pocket ID, from its console.** Administration → OIDC Clients → Add a client: a *confidential* client, with the callback URL `https://DOMAIN/auth/oidc` and no group restriction (or "All Users"). Copy the client ID, the client secret and the discovery URL it shows (`https://<the IdP's address>/.well-known/openid-configuration`) into `XMAGE_OIDC_CLIENT_ID`, `XMAGE_OIDC_CLIENT_SECRET` and `XMAGE_OIDC_DISCOVERY`, add `https://DOMAIN/` to the client's *logout callback URLs* (so a sign-out can bounce the browser back to the sign-in screen), set `XMAGE_OIDC_LABEL=Pocket ID` for the button, and `up -d`.

- **Passkeys.** Pocket ID has no passwords: a player signs in with a passkey on their own device. A player who has no passkey yet gets one by signing in once with a one-time login code an admin makes for them in Pocket ID.
- **Sign-out.** When a player signs out, the provider's session ends too (RP-initiated logout, RFC 7063): the browser is sent to the provider's end-session endpoint with the sign-in's ID token, or - for a session that holds no token of its own (after a reload, a remembered device, a mid-game reattach) - with the account's last verified one, so a sign-out of any kind ends the provider session and the next "Sign in with Pocket ID" asks for the passkey again instead of silently re-creating the person. It needs the provider to advertise `end_session_endpoint` in its discovery document, and, where the provider requires it, the web client's address registered as the client's post-logout redirect. Without either, or for an account that never signed in through the provider, the sign-out is exactly what it is today.
- **Reachability.** The server fetches the provider's endpoints itself, so the container must be able to reach the discovery URL — not only the players' browsers. When the IdP sits behind a proxy, the address it uses for servers can differ from the players' one (Pocket ID's `INTERNAL_APP_URL` exists for exactly this).
- **Allowlist servers.** The provider runs the same checks as every other sign-in: a player whose account is off the allowlist is refused, and a player without an account here needs their provider email on the list before the first sign-in can create one (with it listed, the sign-in creates the account and adds it, as an approved request does). Restricting the client to Pocket ID groups adds a gate on the provider's side, one level earlier.
- **The admin console.** Create a user group in the provider (Pocket ID: Administration → User Groups) and add the accounts that should run your server, then set `XMAGE_OIDC_ADMIN_GROUP` to the group's name. When one of them signs in, the ID token carries the group and the sign-in opens the console on their own session, with no password, for as long as that session lives; it returns only when they sign out (a warm provider session makes a re-sign-in immediate, so a removed member loses it with their next sign-in). While it holds the console the member is a full owner, the same envelope the shared admin password's console already is: the trust source moves from a secret to group membership, which you control. `XMAGE_ADMIN_PASSWORD` stays the break-glass for when nobody in the group is around. Don't restrict the client to that group in the provider — that would deny sign-in to everyone else.
- **Key rotation.** `pocket-id key-rotate` makes a new signing key, and Pocket ID needs a restart to load it. The Playmat server needs no restart: it refetches the provider's keys when it sees a token signed with a key it doesn't have, and the next sign-in succeeds.
- **EdDSA.** The server can't verify EdDSA ID tokens (the library that does won't run on its Java 8 baseline), and it refuses them with a message. Pocket ID's default is RS256, and its key-rotate supports RS384/512 and ES256/384/512, which all work; keep it on one of those.

## Sign in with the identity provider only

`XMAGE_OIDC_ONLY=true` makes the provider the only way to sign in: the sign-in screen shows only its button, and every path that would create or repair a password is refused. What a player already holds keeps working, so the mode never strands an existing player.

- **What stops.** Typed-password sign-in (in the web client and in desktop clients alike), creating an account (including through an invite), resetting a forgotten password, and Sign in with GitHub. Each gives the player the same message, "This server signs in with {label} only.", so none of it leaks anything about the account.
- **What keeps working.** Signing in with the provider, a remembered device, reconnecting a game in progress, asking for access on a contributors server, confirming an email address, and the admin console (staff are never locked out). The staff's reset-code tool still makes codes, but a code is only redeemable under Forgot password while the mode is off.
- **While the provider is down.** No *new* sign-in works; players with a remembered device, and games in progress, are unaffected. The sign-in button re-checks the provider before sending players off, so a click while it is down shows a readable "can't be reached" error on the sign-in screen instead of sending them somewhere that can't answer; when it recovers the button works again without a restart.
- **Locked-out players.** A player who can't reach the provider and has no remembered device contacts you. Make them a reset code in the console (with no mail it is shown once, for you to pass on), let them redeem it under Forgot password while the mode is off, and they're back in with a password and a remembered device — or turn the flag off until they're in.
- **Desktop clients.** The classic XMage desktop client can't sign in on such a server: the desktop protocol has no provider flow, and passwords are refused. The released Playmat desktop app is unaffected — it ships the web client. If you keep `XMAGE_DESKTOP=true` for existing desktop players, they play on with their remembered devices, but a new desktop player can't get in; set `XMAGE_DESKTOP=false` for a web-only server.
- **Android.** The sideloaded Android app can't complete the sign-in, so its players use the web client in a browser (install it to the home screen).

The entrypoint refuses the combinations that would leave players with no door at all: `XMAGE_OIDC_ONLY=true` without the provider, or without `XMAGE_AUTH=true`, stops the server at start with a message that names the variables.

## Staff

Staff sign in with their own player accounts and find **Admin** in the account menu. Each account has a role, and each role can do what the ones below it can:

| Role | Can |
|---|---|
| moderator | see who is online, mute and sign players out, watch any running game, work through reports and client errors, read the audit log and server stats |
| admin | also lock and deactivate accounts, remove tables, broadcast, run Access (mode, allowlist, invites, requests, notice) and change Settings |
| owner | also give and take staff roles, and plan maintenance |

`XMAGE_OWNER` is always an owner and can't be changed from the console; give roles from the console's Staff tab. Roles need accounts (`XMAGE_AUTH=true`). A role is checked on every action, so taking it away works at once. Staff are always let in on a contributors server.

The shared admin password (`XMAGE_ADMIN_PASSWORD`) still opens the console as an owner, for when no owner can sign in: use **Console sign-in** at the bottom of `/admin`. It is a break-glass key; once staff have roles, it can be left unset. Admin sign-in is refused when no password is set, and the password file the entrypoint writes for the JVM is deleted 20 seconds after start.

Every staff action that changes something is in the Audit tab, with the staff member's name and the reason they gave.

The Accounts tab lists every registered account (search by name or email). An account's page shows its sessions, stats, reports by and about it, the feedback it sent and what staff did to it; moderators see neither email nor IP addresses. From there admins can mute, lock and deactivate offline accounts, make a **reset code** (a one-time code the player enters under Forgot password; emailed too when mail works, otherwise shown once for you to pass on, valid 24 hours), **export** everything the server keeps about the account as JSON, and **delete** it with its decks, Career, reports, stats and feedback. The audit log keeps the record of the deletion.

Players send feedback from the account menu (five an hour each); it lands in the Feedback tab to mark seen or done, with a note.

Password sign-ins are throttled per address and per account name: after five failures each further try waits longer, doubling up to five minutes. Remembered devices don't count.

**Watch** in the Tables tab opens any running game for staff on their own player session, whatever its spectator settings and the players' ignore lists; the game chat says who started watching, and the audit log records it.

**Client errors** groups crash reports from web clients by kind (message, source and top stack frame), with how often and how recently each happened. Mark one resolved when it is fixed; it opens again by itself if it comes back. Each address sends at most 20 reports a minute, and visitors who aren't signed in share 60 a minute between them.

### Settings

The Settings tab (admins) changes these at once, without a restart; they are kept in `web_admin.db` and survive restarts. Back to config returns one to what the environment and `config.xml` say.

| Setting | Values |
|---|---|
| New accounts | anyone can register, or invite only: an invite link, a place on the allowlist, or an approved access request |
| Career | on or off; `XMAGE_CAREER=off` turns it off for good |
| Shared decks | on (the default) or off: players can share decks with everyone on the server, to copy or give to the AI (`deckShareSet`, `deckSharedList`, `deckSharedGet`; up to 50 per account, kept in `web_deck_share` in `db/web_decks.db`). Off hides sharing and keeps the shares |
| Card art | on (the default) or off: players can upload their own pictures for cards (see [Card art](#card-art)). Off hides uploads and the pictures, and keeps them |
| Progression XP / coins | 0 to 500 percent (default 100): scales the XP and coins every game pays (see [Progression](#progression)) |
| AI opponents per table | 0 to 15, or empty for the config's `maxAiOpponents` |
| Time to answer | 30 to 3600 seconds, or the config's `maxSecondsIdle` |
| Batch games at once | 0 to 16 AI-against-AI games running together for players' batches (default 1); 0 stops the runner |
| Batch games per player a day | 0 to 100000 (default 200) |
| Player directory | on (default) or off: the lobby's Find tab, every account's name, level and whether it's online, for signed-in players (see [Player directory and presence](#player-directory-and-presence)); always off without accounts |
| Discord posts | tables, events, matches and staff news, each on or off; players joining tables, off until turned on |
| Support (owner only) | on or off; the monthly goal in cents (default 4000, $40); the Ko-fi page; the GitHub Sponsors page; what support pays for; whether the Discord thank-you says the amount. See [Support and the monthly goal](#support-and-the-monthly-goal) |

The Discord part also says whether each webhook is set (the address stays on the server) and posts a test message on request.

### Card art

On a server with accounts, a player can give any card a picture of their own: in the deck builder, **More** on a card, then **Use your own art…**. Everyone at the table sees it on that player's cards, in every deck and printing. Each player chooses whose art they see under **Card styles** in Settings (everyone's, only their own, or off), and holding Alt shows the printed card.

- **What is kept.** The browser cuts the picture to a card's shape and packs it to WebP or JPEG before sending it. The server takes only those two, checked by their bytes: at most 512 KB, 100 to 1600 pixels a side, no animations, 200 cards per account. So one account can fill 100 MB at most.
- **Where.** `db/card_art.db`, in the nightly backup, so each kept backup grows with it. An account's export lists its pictures, and deleting the account deletes them.
- **Who can see them.** The files are at `/card-art/<id>`, open to anyone who has the address. The id is a hash of the picture, so it can't be guessed.
- **Taking one down.** `/admin`, **Card art** (moderators and up): the newest uploads, by account if you like, each with a Remove button that asks for a reason for the audit log. The picture goes from the server at once; a browser that already loaded it can keep its own copy, but cards stop showing it within a minute.
- **Turning it off.** **Card art** in Settings.
- **Your own proxy.** If you wrote your own Caddyfile or nginx config, send `/card-art/*` where `/public/*` goes. A server without `XMAGE_AUTH=true` has no uploads.

### Progression

Every counted game outside Career's own tables gives each human seat XP, once: against the AI (more for stronger AI),
against people, in a pod (more for more players) and in events. A game that ends before turn 3 pays nothing, and two
people stop paying each other after five games together in a UTC day (events aren't capped). Coins come from the daily
wins ladder, and the first win and the first game against a person each day pay extra XP. The numbers live in
`Mage.Server/src/main/resources/career/rewards.json`; the two Settings percentages scale them. Practice tools, goldfish,
puzzles and test mode never pay. Progress, the Career deck and each player's **Show progression** choice are kept per
account in `career.db`, and Career tables survive a restart for a day.

Beyond each game: three daily quests and a weekly one (`career/quests.json`, about 90, each naming which games count),
a weekly goal of 5, 10 and 15 wins of any kind (a pack and XP each), mastery tracks for each color and format (ten
ranks from games played, `masteryRankGames` in `rewards.json`), a level track to 100 (`career/levels.json`) and Renown
past it (a pack every `renownXp` XP). Finishing an event pays Career packs by match wins, but only when at least one
other person played; events against the AI pay XP only. `ProgressionBalanceTest` plays 90 days for a casual, regular
and heavy player through all of it; run it with `-Dxmage.progressionReport=true` to print the sheet after changing the
numbers.

Cosmetics and achievements. `career/cosmetics.json` is the one catalog of what progression can give (about 250 items:
avatars, titles, plate frames, sleeves, playmats, companions, emote sets, attack-arrow colours, hit sparks, victory
stamps and basic land styles), each with its English and Spanish name, rarity and how it looks; the app reads it with
`careerCosmetics`. Where an item comes from is read from the content that gives it (`levels.json`, `achievements.json`,
the campaigns), or from its own `mastery` and `rank` for mastery rewards; a test fails when an item comes from nowhere
or the content gives an item the catalog lacks. The supporters' thank-you set stays outside it. Painted pictures come
from the art pipeline (`Mage.Web.Client/art`, `node art/generate.mjs <type>`). A basic land style with a `set` swaps
in that set's full-art basics (the printings are listed in `src/app/ui/landStyles.ts`); a style without one is painted
by Playmat (`art/specs/land.json`, one card per basic at `public/career-art/land/<style>-<basic>.webp`, with the name
printed by the app). Illustrated sleeves (`art/specs/sleeve-scene.json`) are ordinary sleeves with a fuller back.
Achievements (`achievements.json`) are
single or tiered: a tiered row has bronze, silver, gold and mythic targets, each with its own pay and points, stored as
`<id>:<tier>`. Points add up to named ranks, and anyone can see how many players have each tier in the achievement
hall. On the first start after this update, the server credits each player's games from the table records it already
keeps (games and wins by kind and format, best-of-three matches won, events and days played) so achievements don't
start from zero; it runs once (the `history_credit` key in `career.db`'s `meta` table) and only ever raises counters.
Quick emotes in a match (`gameEmote`) go to everyone at the table, at most one every 2.5 seconds per player, and only
from sets the account owns; players can mute their opponents' emotes in Settings.

An account's page under Accounts shows its progression: level, XP, coins, the last 50 counted games with kind, pay and
why, and who it hit the daily pair cap with in the last 14 days. Admins can take back what a game paid (XP and coins,
never below zero coins); it goes in the audit log as `career.revoke`.

### Capsule machines

Capsules are Career's gachapon (`career/machines/`): a player spends a **capsule token** on a machine and gets a
random cosmetic from it that they don't own yet, so a machine of 50 takes exactly 50 tokens to finish and never gives a
duplicate. Machines come in waves. `machines/index.json` lists each machine file with its wave, and the shop shows the
newest wave first, with how many capsules each machine has left for the player.

A machine is ten sets of five. Finishing a set gives that set's sleeve, and finishing the machine gives its reward and
title (`reward` and `title`, which must be in `cosmetics.json`). Wave 1 is **Full Art**: card styles, painted whole-card
art for a staple with no frame and no text. A player wears one style per card name from the locker's Card styles tab,
and everyone at the table sees it unless they choose otherwise under Settings, Display (all styles, only mine, or none).
Players can hold Alt, or use the card detail's button, to see the printed card. Styles are kept in `career.db`
(`card_styles`), along with the token log (`token_log`) and the pulls (`pulls`), and they travel with Career's
export and import.

Tokens come from the first win of the day, each weekly goal step, every fifth level and an achievement's gold and
mythic tiers. Players can also buy them for coins (120 each, in bundles of 1, 5 and 10). They have no cap and don't
expire. The numbers are the `capsules` block in `rewards.json`. `ProgressionBalanceTest` prints tokens with the rest
of the sheet: a regular player earns about 47 in the first month, roughly one machine every four to five weeks before
spending coins.

To add a machine:

1. Write `career/machines/<id>.json` like `full-art.json`. For each set give its id, English and Spanish names, a capsule
   colour, a style line for the painter, and five items (`<set>-<slug>` ids, each naming a real single-faced card).
   Every card appears once.
2. Add it to `index.json` with the next wave number.
3. List two to four real Magic paintings per set in `art/style-refs.json` (`<set code>/<collector number>`). They steer
   the medium and finish. `art/.refs` keeps them git-ignored, and they never ship.
4. Paint it: `node art/machine-specs.mjs <id>` writes one spec per set (`art/specs/style-<set>.json`, five cards and the set
   sleeve). Then `WAVESPEED_API_KEY=... node art/wavespeed.mjs style-<set>` draws each picture with Nano Banana 2.1 into
   `public/career-art/cardstyle/<set>/` and `public/career-art/sleeve/set-<set>.webp`. The set's first card is a
   reference for the rest. Answers and prompts are kept in `art/.wavespeed/`. Redraw one with `--only <id> --force`.
5. Paint its cabinet: `node art/cabinet.mjs <id>` draws three parts on magenta with the same model, the machine in its
   `cabinet` colours with an empty globe and no crank, the crank wheel, and a capsule (shared by every machine; skip it
   with `--only body,crank`). Cut each one with `python3 art/cabinet_cut.py <answer.png> <out.webp> <width>` (`--wheel`
   for the crank, `--grey` for the capsule) into `public/career-art/cabinet/`. Then measure the cut body and add the
   globe's centre, radius and floor, the crank mount, the coin slot and the chute's opening to `CABINETS` in
   `src/app/career/capsules/cabinetArt.ts`. The client fills the globe with live capsules, turns the wheel and rolls
   capsules out of the chute at those spots. Without an entry the shop draws a plain SVG cabinet.
6. Run `CareerCapsulesTest`. It checks the content: ten sets of five, real cards, no repeats, every picture present and
   every reward in the catalog.

The `cardstyle` kind is the only one the shop deals in today. A machine of another kind (sleeves, playmats) needs the
client to know how to show its items.

### Ladder bots

The ranked ladder (#429) plays against **bots**: a school deck (`career/campaigns/decks/<format>/`) at one of the AI
skills the Rust host plays (1 quick answers, 3 a fifth of the search, 5 half, 7 the full search), with a persona (a
name and cosmetics from `cosmetics.json`). They are listed in `Mage.Server/src/main/resources/ladder/bots.json`, one
rating scale per format (Standard, Pioneer and Modern), each anchored so the format's starter at skill 1 is 1000.

- **Modern** (#435) has no League, so its bots play in the Open and Bo3 queues only. The Rust host doesn't play every
  card of the Modern school decks yet (#187), so the bots play `modern/ladder-*.dck`: copies of the school decks that
  miss at most three different cards, with those swapped for the closest Modern-legal cards it plays (any rarity) and
  missing lands for basics, written by
  `mvn -o -pl Mage.Server test -Dtest=LadderFormatDecksTest -Dxmage.writeLadderDecks=true`. `LadderFormatDecksTest`
  checks every close deck has its copy and that there are at least eight. **Pauper** stays off the ladder: only
  3 of its 23 school decks miss three cards or fewer (129 different cards missing in all);
  `pauperIsNotCoveredYet` fails when the host catches up.

- **Generations** (#435). Every bot is pinned to the search settings it was rated with: `ai`, an `entrants::label`
  (`"quick"` for the quick answers alone), and `generation`. Ranked tables send the pin to the Rust host as the table's
  `aiPin`, so a later build plays the bot as it was measured. A Java-engine game still plays the bot's `skill`. A pin
  freezes settings, not code: a change to the evaluation, the built-in net or the engine moves pinned bots too, and
  needs a full calibration. When the Rust AI gets stronger, `ladder-calibrate`'s test
  `the_newest_generation_plays_this_build` fails. Then:
  1. Add `GENERATIONS[n]` in `roster.py`, with the build's labels (`calibration.skills` after any run, or the test's
     message) and the bands it fields.
  2. Run `roster.py`. The new bots get ids ending in `-g<n>`. A bot's id is its live rating row in `ladder.db`, which
     ignores later changes to `bots.json`, so a bot never changes generation or gets re-rated in place.
  3. Run `ladder-calibrate --fixed`. It plays only pairs with a new bot in them and fits only the new bots, with every
     calibrated bot held at its rating, so the old scale and the players' ratings stay meaningful. The run is added to
     `calibration.runs`.
  4. To stop fielding old bots, list their ids in `RETIRED`. They stay in the file with `retired: true`, so past games
     still name them, but they are never picked.

  `--fit-only` refits from the log without playing and leaves an unchanged roster byte for byte.
- `python3 Mage.Server/ladder-src/roster.py` makes the list from the school decks. Bots that keep their id keep their
  persona and rating; new ones start at a guessed `prior`, uncalibrated.
- `cargo run --release -p playmat-ai --bin ladder-calibrate` (in `rust/`) plays the bots against each other on the
  Rust engine and writes each one's `rating`, `rd` (the fit's standard error) and record back into `bots.json`, with a
  `calibration` block saying which build and search settings measured them. Options: `--format standard|pioneer|modern|all`,
  `--rounds` (default 2), `--near` and `--far` (opponents per bot: closest by rating, and spread over the scale),
  `--deals` (deals per pair, each played twice with the seats swapped), `--jobs` (threads, default 3), `--fit-only`,
  `--fixed` (new generation only, see Generations).
  Games go to `Mage.Server/ladder-src/calibration/games.jsonl` as they finish, so a run can stop and continue; a game
  counts only while both bots' search settings are the ones the build plays, so a change to the AI makes it stale.
  The run in `bots.json` (3 rounds, `--near 8 --far 3 --deals 6`: 30,756 games with the League's budget bots) took
  about 20 minutes on 3 threads for the new bots' games, on top of the 40 for the first 18,276.
- Recalibrate after changing the AI's search, the skills, or a school deck. `PLAYMAT_AI_POLICY` must be what the
  server runs (default `playouts`); the calibration block records it.
- A bot's `queues` lists where it plays (`open`, `league`; none listed: both). `budget-*.dck` bots play only in the
  League, and meta lists at skill 5 only in the Open queue, so the League meets full meta lists only at the full
  search. The League's matchmaking is by rating like Ranked's, and the budget lists measured well below their full
  lists (Standard 725 to 1238, Pioneer 536 to 1098), so they mix in with the starters and the school's decks rather
  than forming a tier above them. The budget decks are
  each meta list with its rares and mythics swapped for the closest commons and uncommons of the format that the Rust
  host plays (`rust/crates/playmat-engine/cards/verified.txt`), and rare lands for basics. `LeagueBudgetDecksTest`
  writes them (only when asked, so the shipped decks stay the ones their ratings measured) and checks that each meta
  list has one without rares or mythics; after changing a meta list, write them again with
  `mvn -o -pl Mage.Server test -Dtest=LeagueBudgetDecksTest -Dxmage.writeBudgetDecks=true`, then run `roster.py` and
  the calibration. The same test checks that every bot's deck is legal and all on the Rust host.

Ratings change with play: `db/ladder.db` keeps each player's and bot's Glicko-2 rating per format and queue (players
start at 1200; a bot starts at its calibrated rating and moves slowly). Deleting the file resets everyone to those
starting points.

### Ranked

Ranked (#431, **Career › Ranked**, `/career/ranked`) is the Open queue: best of one against the ladder bots, one
ladder per format. It is on wherever Career is, for signed-in accounts, with no setting of its own.

- **Rank.** Bronze to Diamond have four tiers of four pips each; Mythic is the top. A win is a pip, and a third win in a
  row is two up to Gold. Losses cost nothing in Bronze. From Silver up a loss costs a pip, but never drops below the
  tier floor (Silver) or the rank floor (Gold and up). Draws change nothing and end the streak.
- **Matchmaking.** It picks from the bots rated between 100 below and 50 above the player's hidden Glicko-2 rating
  (about a 54% expected win), widening by 50 until there are three. It avoids the last three bots met. The pick holds
  until it is played.
- **Rules.** Ranked games refuse hints, take-backs, practice tools, saves, puzzle exports and what-ifs. Conceding or
  leaving is a loss. On startup, a game still marked `playing` from before a restart is voided.
- **Rewards.** The first time a rank is reached, the player gets the catalog items with that `ladder` (a title, a sleeve
  and a frame, once per account). Gold, Diamond and Mythic also pay a capsule token, once per format and account,
  whatever the season. Career XP,
  quests and the daily ladder pay as for any game, and qualifying games play on the Rust host as usual.
- **Bo3.** The `bo3` queue (#435, the Bo3 switch on the Ranked screen, `ladderPlay(format, deck, "bo3")`) is best of
  three against the Open queue's bots, sideboarding between games as any match does. It keeps its own standing and
  Glicko-2 rating per format (bots get a `bo3` rating of their own too, starting from their calibrated one), counts
  once when the match ends, and its first reaches pay through the Open queue's reward keys, so a rank pays once for
  Bo1 and Bo3 together.
- **Limited.** The `limited` format (#435) is a rank without bots or a queue: Career's sealed, draft and cube runs move
  it once each when they end (`RankedService.limitedRun`, from `CareerLimited.finished`). A run is worth its wins less
  its losses in pips (at most one pip lost), applied as that many wins with no streak bonus, under the same floors.
  Abandoning a run after its first game counts it with the rest lost (classic to two losses, Arena to three, a
  league's games left), so leaving can't dodge a loss. A cube drafted from a deck the player sent (`cubeCards`) doesn't
  count. Each run is a `ladder_games` row (`limited-<run id>`, bot `limited:<kind>-<shape>`), so it counts once. It has its own
  seasons, peak and climb boards and rank rewards (tokens per format, cosmetics once per account), but no rating or
  Mythic board. `ladderState("limited")` reads it; `ladderPlay` and `ladderOpponent` refuse it. A failure in
  `ladder.db` is logged and costs the run nothing. The client shows it on **Sealed & draft**, in All ranks once played,
  and as a Rank widget choice.
- **Data.** `db/ladder.db` adds `ladder_standing`, `ladder_games` (with which engine played each game) and
  `ladder_rewards`. They are part of the account export (`ranked`) and are deleted with the account. The server log
  has a `Ranked <format>:` line for every result.

### Seasons

Ranked and the League run in seasons (#434): the same calendar for every format, `XMAGE_SEASON_MONTHS` (2) long from
`XMAGE_SEASON_START` (2026-11-01, UTC). Seasons are counted from 0 in `ladder.db` and shown as Season 1, 2, …; the
ladder never goes back to a season below one already played, so changing the calendar later only moves the next
season's start.

- **A game counts for the season it started in**, even when it ends after midnight on the last day.
- **Soft reset.** A player's first ranked game, or first look at a ladder, in a new season places them from where they
  ended their last season there: Mythic and Diamond to Platinum 4, Platinum to Gold 4, Gold to Silver 4, Silver to
  Bronze 1. Bronze stays where it was. A player who skipped seasons is placed from the last one played. The placement
  is the new season's peak, so the ranks and tiers below it don't pay again. Hidden ratings carry over.
- **Rewards.** Rank cosmetics and capsule tokens pay once per account. The League's tier packs and rank wildcards pay
  once per season. A League season's end pays by its peak rank (`seasonEnd` in `league.json`: Bronze 1 pack, Silver 2,
  Gold 3, Platinum 4, Diamond 5, Mythic 6 and 2 mythic wildcards), when the player next plays or opens that League.
- **Client.** The standing card shows the season, the days left and past seasons' peaks (S1 Gold 2). A new season shows
  a moment once per format and queue in each browser: the last season's best, where the new one starts and what its
  end paid. Home has a Season widget.
- `ladderState` returns `season`, `seasonEnds`, `seasonDaysLeft`, `seasons` (earlier seasons, newest first) and
  `lastSeason`. The server log has a `Ladder <format> <queue>:` line for each placement.
- **Boards.** Each format, queue and season has three boards, served by `leaderboard` like the solo boards with
  board `queue.format.season` (`league.standard.0`; `queue.format` is the season now): `ladder-peak` (peak rank, fewer
  games first on a tie), `ladder-mythic` (the rating after the season's last game, Mythic players only) and
  `ladder-climb` (played games to first reach Mythic). They are read from `ladder.db`, not copied, so past seasons,
  exports and account deletion follow the ladder's tables. Players placed by a reset who haven't played the season
  aren't on them. The climb counts from wherever the reset placed the player.

### League

The Career League (#433, **Career › League**, `/career/league`) is the ladder played with the Career collection. It is
on wherever Career is.

- **Start.** `leagueStart(format, starters)` takes two of the format's starters from
  `Mage.Server/src/main/resources/league/league.json` (school decks under `campaigns/decks/`, each tested legal). Their
  cards join the collection up to a playset of each name, with no coins or wildcards for the overlap, and each becomes
  a League deck. The format's packs (6) are added. The account's first League also adds the `startWildcards`
  (4 common, 3 uncommon, 1 rare). A format starts once per account.
- **Packs.** `leagueSets(format)` is the shop's sets that the format's validator allows, newest first. Formats with
  `mixed` (Pioneer) also offer `mixed`, a pack of a random set of the format. `leagueOpen` pays with the format's League
  packs, then a Career pack token, then `PACK_PRICE` coins. Campaign set locks don't apply. The wildcard track
  (`packWildcards` in `league.json`) counts every League pack an account opens: every `rareEvery`-th (4) adds a rare
  wildcard and every `mythicEvery`-th (12) a mythic one instead; the pack's `wildcard` says which, and the reveal shows
  it.
- **Decks.** League decks are stored per account by id (`leagueDecks`, `leagueSaveDeck`, `leagueDeleteDeck`, at most
  40), each returned with its missing cards and the format's objections. `leaguePlay(format, deckId)` plays the
  server's copy and refuses a deck that isn't owned and legal.
- **Builder.** `/career/league/deck/:id` is the deck builder with a League mode: owned cards or every card the format
  allows, up to a playset each, owned or not. Each saved `LeagueDeck` has `craft`: the missing copies and what crafting
  them takes (wildcards by rarity, then coins for commons and uncommons once their wildcards run out, as Career crafting
  spends them). `leagueCraftMissing(id)` crafts all of it in one transaction or refuses with what's short.
- **Ladder.** League games are ranked games in the `league` queue: `ladderState` and `ladderOpponent` take
  `queue: "league"`. The rules are Ranked's. Players start at a rating of 1000 instead of 1200, so the first opponents
  are the starter bots. League tables start like Ranked ones and aren't Career tables, so the Rust host takes them as it takes Ranked games.
- **Rewards.** Each tier entered for the first time pays a League pack of the format (keyed `tier-N` in
  `ladder_rewards`). Each rank pays its cosmetics and a rare wildcard (mythic at Gold, none at Bronze). Every fifth
  League win pays an uncommon wildcard. The League pays no capsule tokens.
- **Pace.** `ProgressionBalanceTest` plays a League player through the real ladder and reward code (6 games a day,
  winning as a player rated 1350 would, opening every pack and keeping the coins crafting needs) until Craft missing
  completes a Standard meta list, three runs per list, and checks that the median is 21 to 42 days. Measured
  2026-11-19: median 27 days (20 to 50); 37 at strength 1200, 30 at 1500; at 2 games a day about 88, many runs
  unfinished after 90 days. About 60% of the packs in those runs are bought with Career coins, which the League
  shares with Career crafting. Without the wildcard track it was 75 days to more than 120. Retune
  `packWildcards` or the rewards against it; `-Dxmage.progressionReport=true -Dxmage.leagueSheet=true` prints the
  sheet at three strengths and two paces.
- **Data.** `career.db` adds `league`, `league_tokens` and `league_decks` (schema 8). They are in the account export
  (`league`) and deleted with the account, and the queue's standings and games are in `ladder.db` as for Ranked. The
  server log has a `League <format>:` line for each start.

### Home widgets

Home widgets (#432) sit under the deck and Play on Home. **Customize Home** moves them (drag or arrow keys), sizes them
(S, M, L, wide), removes and adds them, or starts from a preset (Competitor, Collector, Casual, Minimal). There is no
setting: Career and Ranked widgets show only where Career is on, and are kept, not dropped, in a layout opened on a
server without it.

- **Data.** The layout (`{v:1, preset, items}`, at most 24 widgets) is saved on Done with `homeLayoutSet` into the
  account's `user_state` in `solo.db` (key `home.layout`), with a copy in the browser. The server checks it against
  `Mage.Server/src/main/resources/home/widgets.json`, which the client's registry test matches. An account that never
  saved a layout gets the Casual preset and nothing is stored for it. The layout is in the account export
  (`homeLayout`) and is deleted with the account.
- **Activity.** `homeActivity` gives the last 14 days of games, the streak and the recent games from Career's
  `progress_games`, for the Streak and Recent games widgets.

### Single player

The Single player tab shows the batch runner (games playing now, each player's daily quota, the queue; staff can cancel a batch) and the content packs.

A content pack adds campaigns, puzzles, weekly challenges and roster opponents without a new build: a zip holding `pack.json` and the `.dck` decks it names under `decks/`. Owners upload one from the tab, or anyone with the server's files drops the folder into `db/content-packs/<pack id>/` and presses **Reload**. A pack with problems (a missing deck, an unknown card) stays out and the tab says why. Packs live on the `xmage-db` volume and are in the nightly backup.

### Maintenance

Owners announce maintenance from Settings: now or in up to a day, with an optional message. From the announcement on, no new tables can start, everyone online is warned (again 30, 10, 5 and 1 minutes before), the sign-in screen and the app's top bar show it, and the staff channel hears about it. With **restart** checked, the server exits once the time has come and no game is running; `restart: unless-stopped` brings it back, on a new image if one was built (`docker compose build xmage` first). The plan is kept in memory, so a restart ends it. Calling it off opens tables again.

## Discord notifications

With `XMAGE_DISCORD_WEBHOOK` set (Discord: channel settings, Integrations, Webhooks, New Webhook, Copy Webhook URL), the server posts to that channel when:

- a table opens in the lobby, with its name, game, format, host, seats and a join link (`https://DOMAIN/join/<table>`; events link to the Events screen),
- an event (tournament) starts,
- a standalone match starts: the players are seated and the first game is dealt. An event's own matches are not posted.

- someone sits down at a public table in the lobby that someone else hosts ("Bob joined Ann's table", with the seats taken and a join link while seats are left). Off until staff turn **Players joining tables** on in Settings, since a busy server would flood the channel; players who appear offline are never posted.

Only tables with at least two human seats are posted: AI-only tables and one player against the AI are practice, not news. Password-protected tables are never posted. Posts never mention anyone (`allowed_mentions` is empty), and player-chosen names are shown as typed, without Discord formatting.

Posting never holds up a game: posts wait in a small queue (20) for one background thread, with a 5-second timeout each. At most 30 go out per minute, Discord's limit for one webhook; anything over the limit or the queue is dropped with a warning in the server log (logger `mage.server.notify.DiscordNotifier`). The log never contains the webhook address.

## Player directory and presence

**Directory.** On a server with accounts, signed-in players find every account that can sign in in the lobby's Find tab (`playerDirectory`), 50 at a time by name: the name, the Career level when Career is on, and whether the player is online. The search matches names only, never emails, and nothing else about an account is listed. Deactivated accounts are left out. Turn it off with **Player directory** in Settings. Friends stay a list kept in each browser; there are no server-side friend requests.

**Appear offline.** A player picks Online, Looking to play or Appear offline above the lobby's player list (`presenceSet`); the choice is kept per account in `db/web_presence.db` until they change it. A hidden player is left out of `roomGetUsers` for everyone but themselves and staff (staff see them marked hidden, in the directory too), so friends see them offline; their joining and leaving the lobby chat isn't announced; whispers to them are refused like whispers to someone offline, except from players they whispered first in that session; and their table joins are never posted to Discord. What they do in public still shows: their seat at a table, their lobby chat. Looking to play shows beside the name in the player list. Deleting an account drops its status; the data download includes it.

## Support and the monthly goal

Players keep the lights on, and the game stays free: support never unlocks gameplay, formats, cards, queues or Career content. Supporters get a permanent thank-you set of cosmetics in Playmat's own art (a foil sleeve, the Patron playmat cloth, a ring around their avatar, the title Patron and a heart beside their name), shown to their opponents too. A payment reaches the server, goes in the ledger, links to an account and unlocks the perks within a minute; staff only handle payments nothing could link.

The goal is $40 a month by default, counted over the calendar month (UTC) in US dollars, and shown on Home, on the sign-in screen and on `/support` with what it pays for and the supporters who chose to appear there. Being ahead is shown as being ahead, never hidden.

**Ko-fi.** On ko-fi.com: set the page's currency to USD (Settings, Payments; other currencies are recorded but don't count toward the bar), then Settings, API, Webhooks: the URL is `https://DOMAIN/hooks/kofi`. Copy the verification token shown there into `.env` as `XMAGE_KOFI_TOKEN`, run `up -d`, and press **Send Single Donation Test** (it arrives as an unmatched payment in /admin, Support, which you can revoke). In /admin, Settings, Support, set the Ko-fi page (`https://ko-fi.com/<you>`); the support UI shows once a page is set.

**GitHub Sponsors.** In the sponsors dashboard (github.com/sponsors/<you>/dashboard), Webhooks, Add webhook: payload URL `https://DOMAIN/hooks/github-sponsors`, content type `application/json`, a long random secret (`openssl rand -hex 32`) that also goes in `.env` as `XMAGE_GITHUB_SPONSORS_SECRET`. GitHub's ping should answer 200. Optionally set the Sponsors page in /admin, Settings, Support. A sponsor links through Sign in with GitHub: right away when their GitHub account already signs in to Playmat, otherwise as soon as it does. Each month a sponsorship runs it adds its monthly amount to the ledger.

**How a payment finds its player.** In order: the player's support code (like `PM-7Q4K`, shown beside the Support button and on `/support`) anywhere in the Ko-fi message, with or without the dash; the payment's email, when it is the account's *confirmed* email (an unconfirmed one never links); an earlier linked payment from the same email (memberships' renewals follow the first). Anything else waits in /admin, Support, Unmatched, where an admin links it to an account.

**Routes.** Caddy forwards `POST /hooks/*` and `GET /public/*` to the server's webhook listener on port 17174 over the Compose network; nothing publishes that port on the host, and other methods get `405`. `GET /public/support.json` is the month's public status (goal, total, supporters, costs, public names) for the project's site: cached five minutes, open to any origin, no personal data beyond the names on the wall. Bodies are limited to 64 KB and 10 seconds; Ko-fi's token and GitHub's signature are checked in constant time; repeats are ignored (Ko-fi retries). The log has one line per payment with its kind and amount, never names or emails.

**Where it lives.** `db/support.db` (SQLite, in the nightly backup): the ledger, sponsorships, support codes, perks, looks and the wall choices. Emails are never stored, only a peppered SHA-256 of them (to follow renewals); the providers' raw payloads are kept 90 days, without the token and the email, then dropped. A player's data download includes their payments and perks; deleting an account keeps its payments' amounts for the months' totals and drops everything that names them.

**Staff.** /admin, Support (admins and the owner; moderators don't see payments): the month's ledger against the goal, payments in other currencies, the unmatched queue with Link to account, Revoke (a refund or chargeback; it stops counting, and only when chosen takes back the perks it granted, unless another payment stands for them) and Grant (perks for support that came another way), plus Give the contributors' pet (`adminContributorGrant`: the `pet:debug-duck` perk, never sold, for people who keep reporting bugs, asking for features or sending pull requests; no thank-you notice and no supporter status). Each is recorded in the audit log with its reason. Perks are otherwise never taken back.

**Public thanks.** With `XMAGE_DISCORD_WEBHOOK` set, a payment from someone who may be thanked in public (a public Ko-fi payment that isn't linked, or a player who chose to appear on the wall in Settings) posts "💚 *name* supported the server — thank you!" to the lobby channel; the amount only when the owner turns it on.

## Health

- `xmage` answers `GET /healthz` on `127.0.0.1:17173` inside its container (`-Dxmage.healthPort`, 0 turns it off): its version and commit, uptime, players online, games running (`activeGames`, Java's; `hostedGames`, the Rust host's; and `gamesRunning`, both, what a drain waits for), planned maintenance and any backup problem, as JSON.
- The same loopback listener takes `POST /maintenance?minutes=N&message=...` (announce maintenance, as the owner's Settings does, without restart-when-idle) and `POST /maintenance/cancel`. The image-based deploy (`ops/web/deploy/playmat-deploy`) drains the server with them through `docker compose exec`, so it needs no admin password. Only processes inside the container reach them. It is healthy once that answers, which is after the card database is loaded; the first start gets 15 minutes for that. `docker compose exec xmage bash -c 'exec 3<>/dev/tcp/127.0.0.1/17173; printf "GET /healthz HTTP/1.0\r\n\r\n" >&3; cat <&3'` shows it.
- The admin Overview shows the same version, the commit (the image build reads it from the checkout's `.git`), and the last backup.
- `web` checks Caddy's admin API on `localhost:2019`. It starts only after `xmage` and `imgcache` are healthy.
- `imgcache` answers `/healthz` on port 8080 inside the network.
- `docker compose -f ops/web/docker-compose.yml ps` shows both states.
- If `up` stops with "dependency failed to start: container ... is unhealthy" after a failed earlier start, the server usually becomes healthy a little later: run `up -d` again once `ps` shows `xmage` healthy.

## Capacity

Measured on 2026-10-09 on the LAN server (16 cores, Docker on Windows), using the web client's bot load test (`Mage.Web.Client/src/core/headless/loadTest.live.test.ts`).
- Each table was a scripted web client playing the server's AI at skill 2. The client answers as soon as it's asked, so games run faster than with people.
- 14 games running at once used about 11% of the CPU on average, with a peak of 19%.
- On that hardware, CPU is not the limit for a casual server. Games against the AI cost the most, because the AI thinks on the server's cores, and Hard or Expert AIs think longer.

Measured again on 2026-10-14 on the public server, a Hetzner CAX21 (4 ARM vCPU, 8 GB), with `ops/perf/vps-sim.sh` running a throwaway copy of the production image beside the live one (`--cpus=4 --memory=7g`, accounts off, replays on, AI skill 1):

| Games at once | Finished | Server CPU, share of all 4 cores (mean · p95 · max) | Heap max | Memory after |
|---|---|---|---|---|
| 4 | 4/4 | 16% · 28% · 62% | 244 MB | 457 MiB |
| 8 | 8/8 | 19% · 59% · 74% | 291 MB | 517 MiB |
| 12 | 12/12 | 24% · 85% · 87% | 465 MB | 752 MiB |
| 24 | 15/24 | 31% · 87% · 90% | 461 MB | 780 MiB |

The 24-game run lost nine bots to the server's limit of 16 connections per address (every bot came through one tunnel), not to load. The bots answer instantly, so each game lasts under a minute; people take ten to thirty times longer, so the same box carries several times as many human games. The public server runs with `XMAGE_MEMORY=2g`, `XMAGE_MAX_GAME_THREADS=20` and `XMAGE_MAX_AI_OPPONENTS=20`: memory stays far from the limit, and games over 20 queue with a notice (see Settings) instead of slowing everyone's AI turns. Raise both once the admin Overview shows games queueing while CPU is low.

To repeat the test against your own server:

```
cd Mage.Web.Client
MAGE_LOAD_TEST=1 MAGE_SERVER_URL=wss://your.host/ws MAGE_ADMIN_PASSWORD=... MAGE_LOAD_GAMES=14 MAGE_LOAD_WAVES=1 npx vitest run src/core/headless/loadTest --silent=false
```

Caddy allows one address 30 new `/ws` connections a minute (`WS_RATE_LIMIT`). A load test from a single machine therefore needs waves smaller than that, or a raised limit while it runs. Each scripted game opens one connection.

## Logs

- `docker compose -f ops/web/docker-compose.yml logs -f xmage` shows the server's console output.
- `mageserver.log` is also written to the `xmage-logs` volume (`/opt/xmage/logs`). It rotates at 20 MB and keeps 10 old files. To read it, run `docker compose -f ops/web/docker-compose.yml exec xmage tail -f /opt/xmage/logs/mageserver.log`.

## Data and volumes

| Volume | Mounted at | Holds | Back up? |
|---|---|---|---|
| `xmage-db` | `/opt/xmage/db` | `authorized_user.db` (accounts; `authorized_user.h2` before Nov 2026), `feedback.h2`, `user_stats.db` (player stats), `table_record.db` (finished tables), `web_decks.db` (decks synced to accounts), `web_reports.db` (player reports), `career.db` (Career collections and progress), `web_admin.db` (/admin), `support.db` (support ledger, perks, looks), `solo.db` (single player: saved games, ghosts, AI batches, scores), `web_presence.db` (players' chosen status), `ladder.db` (ladder ratings), `card_art.db` (pictures players uploaded for cards), `content-packs/` (packs staff added) | yes, nightly |
| `xmage-cards` | `/opt/xmage/cards-db` | `cards.h2`, the card database | no: a cache built from the image |
| `xmage-saved` | `/opt/xmage/saved` | saved games (`XMAGE_SAVE_GAMES`) and web client replays (`saved/replays`) | optional |
| `xmage-logs` | `/opt/xmage/logs` | `mageserver.log*` | no |
| `xmage-backups` | `/backups` (backup service) | nightly dumps | copy off the machine |
| `xmage-imgcache` | `/var/cache/nginx/scryfall` (imgcache) | cached Scryfall pictures and lookups | no: a cache |
| `caddy-data`, `caddy-config` | Caddy | certificates | optional |

XMage opens every database under `./db`. Only user data stays on `xmage-db`. The entrypoint replaces `db/cards.h2.*` with symlinks into `xmage-cards`. It wipes that volume whenever the image build changes, so a card database from an older image can't shadow the new card pool. An existing `xmage-db` volume from the earlier single-volume layout migrates on its own: the old card database files in it are deleted on first start.

## Backups and restore

The `backup` service runs daily at `BACKUP_AT` and writes `/backups/<UTC timestamp>/` into the `xmage-backups` volume:

- `authorized_user.h2.sql.gz` and `feedback.h2.sql.gz`: H2 SQL dumps. They're taken online by joining the running server's database through H2's auto-server mode, so each dump is consistent.
- `authorized_user.db` (the accounts, see [Accounts and moderation](#accounts-and-moderation)), `user_stats.db`, `table_record.db`, `web_decks.db`, `web_reports.db`, `career.db`, `web_admin.db`, `support.db`, `solo.db`, `web_presence.db`, `ladder.db` and `card_art.db`: SQLite copies made with SQLite's online backup API, then compacted with `VACUUM INTO` (the live files keep the pages of deleted rows; the copies leave them out).
- `content-packs.tar.gz`: the `db/content-packs` folder, when there is one.

Every run writes `db/backup-status.json` (when, whether it worked, its size and the last good one). The admin Overview shows it, and once an hour the server checks it: a failed run, or no good backup for 36 hours, is posted to the staff channel (once a day at most).

The newest `BACKUP_KEEP` backups are kept. The card database is not backed up because the image rebuilds it.

Before it copies anything, a run checks the backups disk has room for every database plus the biggest again and `BACKUP_MIN_FREE_MB` to spare; otherwise it fails, writes a failed status (so staff hear of it) and leaves the disk alone. A run that died half way leaves a `.partial-*` folder, which the next run removes. A backup's size is roughly the databases' size: watch the admin Overview's last backup size against the free disk when you choose `BACKUP_KEEP`.

### Database upkeep

`solo.db` keeps every turn of players' recent solo games (for what-if lines), about 3 MB a game, and `career.db` keeps every finished game as a payout event. Without upkeep they grew by about 200 MB a day between them in November 2026, and their nightly copies filled a 75 GB disk. Once an hour, starting 10 minutes after the server starts, the server:

- drops what-if lines past a player's newest 5 or older than 7 days, and saved games past a player's newest 20 or older than 30 days,
- drops paid payout events older than 30 days, and empties the rows-before-and-after copies of shadow events Rust's replay has checked (`same` or `skipped`; differences keep theirs),
- gives the freed pages back to the disk. The first pass converts each file with one full `VACUUM` (a few seconds per GB; it waits, and logs why, when the disk lacks twice the file's size), and from then on `PRAGMA incremental_vacuum` keeps them trimmed. The log says `solo.db: compacted in N ms, X MB -> Y MB`.

While the first `VACUUM` runs, the server's own writes to that file wait, and the Rust gateway's reads may time out once (it retries on its next pass).

```bash
C="docker compose -f ops/web/docker-compose.yml"
$C exec backup xmage-backup once          # take a backup now
$C exec backup xmage-backup list          # list backups
# copy one off the box
$C cp backup:/backups/20261007T033000Z ./xmage-backup-20261007
```

Restore (the server must be stopped; the script refuses otherwise):

```bash
$C stop xmage web
$C run --rm --no-deps backup restore 20261007T033000Z
$C up -d
```

The restore replaces the accounts and feedback databases (rebuilt from the dumps), the SQLite files and the content packs folder. Databases missing from the backup are left alone. To restore from a copy kept off the machine, first copy the directory back into the volume: `$C cp ./xmage-backup-20261007 backup:/backups/20261007T033000Z`.

### Off-site copies

Backups on the server's own disk don't survive the loss of the server. `ops/web/host/install.sh` (see Host tools below) installs `playmat-offsite`, which discovers the compose `xmage-backups` volume, packs the newest backup into `/var/backups/playmat/offsite/playmat-<name>.tar.gz` every day at 10:15 UTC (skipping loudly if the disk lacks twice the backup's size free), and keeps the newest pack (`KEEP_PACKS=1`). Two ways take them off the machine; use either or both:

- **Pulled by another machine** (what the public server does: Multivac pulls). The other machine gets an SSH key that the server only lets run the export, so that machine can fetch the newest pack and nothing else, and someone who takes over the server can't reach or delete the copies. On the server, add to `/root/.ssh/authorized_keys`:

  ```
  restrict,command="/usr/local/bin/playmat-offsite export" ssh-ed25519 AAAA... puller-name
  ```

  On a Windows puller, `ops/web/host/pull-backup.cmd` fetches the pack over an SSH alias (default `playmat-backup`) into `%USERPROFILE%\playmat-backups` and keeps the newest 30; run it daily from Task Scheduler, after 10:15 UTC. Anywhere else, `ssh <alias> > playmat-$(date -u +%Y%m%dT%H%M%SZ).tar.gz` does the same.
- **Pushed with restic** to S3-compatible storage (Cloudflare R2, Backblaze B2) or a Hetzner Storage Box: create `/etc/playmat/offsite.env` (mode 600) with `RESTIC_REPOSITORY`, `RESTIC_PASSWORD` and the store's keys (`AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` for S3). The next pack also goes there, encrypted, keeping 30 daily and 12 monthly snapshots. Keep `RESTIC_PASSWORD` somewhere else too: without it the copies can't be read.

To restore from a pack, unpack it into the backups volume and restore as above:

```bash
tar -C "$(docker volume inspect -f '{{.Mountpoint}}' <project>_xmage-backups)" -xzf playmat-20261014T025757Z.tar.gz
$C stop xmage web && $C run --rm --no-deps backup restore 20261014T025757Z && $C up -d
```

Practise it now and then on a scratch server or scratch volumes. The drill of 2026-10-14 restored a pack pulled to Multivac into a throwaway container on the public server and checked the accounts and SQLite integrity.

## Host tools

`ops/web/host/install.sh` (run as root on the Docker host; safe to rerun after updates) installs:

- `playmat-watchdog`, every 5 minutes (systemd timer): every compose service running and healthy, the root disk under 85%, at least 10% of memory available, the site answering over HTTPS, and more than 14 days left on its certificate. Problems go to the staff Discord webhook from `.env` when they start, every 6 hours while they last, and when they clear; always to the journal (`journalctl -t playmat-watchdog`). `playmat-watchdog test` posts a test message.
- `playmat-offsite`, daily (see Off-site copies).

Optional, separate from `install.sh`: `ops/web/host/rl-setup.sh '<trainer public key>'` installs the Rust AI's self-play worker, which plays training games while the server is idle. A timer runs `playmat-rl-worker` every 2 minutes, and each run plays one chunk of games (150 by default, about 75 s). It runs only when the server is idle: outside the backup window (10:00–10:45 UTC), no maintenance planned, at most `GAMES_MAX` games open, the server under `CPU_MAX`% of a core, memory and disk to spare. The chunk is killed and thrown away the moment any of that stops holding. The games run in a container with no network, a read-only file system, a 768 MB cap, at most 3 cores and the lowest CPU and I/O weight, from a `ghcr.io/arcanite24/playmat-selfplay` image named by digest. Nothing plays until the trainer sends a job. The trainer connects to the `playmat-rl` account, whose key can only run `playmat-rl-transfer` (send a job, list, fetch and delete chunks, stop); the server never connects out. Settings are in `/etc/playmat/rl.env`, `playmat-rl-worker check` prints the gate's answer, and the log is in `journalctl -u playmat-rl-worker`. `rl-setup.sh --remove` takes it all out. Admins follow it in the console's **Self-play** tab: the worker writes its state (`worker.json`), one line per chunk (`history.jsonl`) and the trainer's progress (`trainer.json`, which the trainer sends with `remote.py`'s `progress`) into the `xmage-selfplay` volume, which the server mounts at `/opt/xmage/selfplay` (`XMAGE_SELFPLAY_DIR`). The tab's Pause button and settings go back the same way, as `settings.json` in that volume; the worker checks each field and lays it over `rl.env` (quiet hours, `CPU_MAX`, `GAMES_MAX`, `JOBS`). A server started from an older compose file has no volume, and the worker then writes no panel files. The trainer's side is in [docs/rust/Ai.md](../../docs/rust/Ai.md#self-play-on-the-public-server).

Thresholds and the checkout path live in `/etc/playmat/host.env` (`PLAYMAT_DIR`, `DISK_MAX`, `MEM_MIN`, `CERT_DAYS`, `REPEAT_HOURS`). On a host set up for image deploys (`/etc/playmat-deploy.conf`, see [RELEASING.md](../../RELEASING.md)) the watchdog checks the stack `playmat-compose` runs and reads the webhook from `/srv/playmat/.env`; `PLAYMAT_DIR` no longer matters there.

The repository's `Uptime` workflow checks the public server from outside every 15 minutes (the site, the certificate and the game server behind `/ws`). A failing run is the alert: GitHub emails whoever last changed its schedule, and the `UPTIME_DISCORD_WEBHOOK` secret, when set, gets a message.

Also worth setting on a fresh host: Docker log rotation in `/etc/docker/daemon.json` (`"log-opts": {"max-size": "20m", "max-file": "5"}`, plus `"live-restore": true`), and a reboot window for unattended upgrades (`Unattended-Upgrade::Automatic-Reboot "true"` with a `Automatic-Reboot-Time` after the nightly backup).

## Upgrade

### Updating your server

The admin console's **Updates** section (Admin in the account menu, for admins and the owner) says whether a newer version is out, lists what changed, and shows the commands below with your image names filled in. With games running, announce maintenance in Settings first: the restart ends every game in progress.

If you built the images yourself (the `--build` in [Run](#run)), switch to the published ones once, so updates never need a build again. Add these two lines to `ops/web/.env`:

```bash
XMAGE_SERVER_IMAGE=ghcr.io/arcanite24/playmat-server:master
XMAGE_WEB_IMAGE=ghcr.io/arcanite24/playmat-web:master
```

Then, in the folder you cloned, and again for every update:

```bash
git pull
docker compose -f ops/web/docker-compose.yml --env-file ops/web/.env pull xmage web
docker compose -f ops/web/docker-compose.yml --env-file ops/web/.env up -d --no-build
```

Behind [your own reverse proxy](#behind-your-own-reverse-proxy), add the matching override after the first `-f` in both commands: `ops/web/docker-compose.proxy.yml` for `TLS_MODE=external`, or `ops/web/docker-compose.external-host.yml` for `TLS_MODE=external-host`.

The volumes (accounts, stats, backups, the image cache) and `.env` are kept. `master` is the newest build of master, rebuilt for every merged change; `:latest` follows releases instead, once a release has been published with images. To build from the checkout again, empty the two lines and run `up -d --build`.

### Update button

With the updater running, the owner updates from the Updates section instead: **Update to …** takes the newest version, and **Go back to …** returns to the one before the last update. Turn it on once, on a Linux host with Docker Engine (not Docker Desktop on Windows), from the folder you cloned:

```bash
git pull
echo COMPOSE_PROFILES=updater >> ops/web/.env
docker compose -f ops/web/docker-compose.yml --env-file ops/web/.env up -d
```

An update does what a careful hand would, and the section shows each step:

1. pulls the version's server and web images and pins them by digest in `.env`,
2. backs up the databases (the backup service's online dump, kept with the nightly ones),
3. warns players; with games running it announces maintenance and waits for them, up to `UPDATER_DRAIN_MINUTES` (15),
4. restarts the stack with the compose file the new server image carries (kept in `ops/web/deploy-kit.<version>-<digest>/`),
5. waits up to `UPDATER_HEALTH_TIMEOUT` seconds (600) for the server and web to be healthy, and otherwise goes back to what ran before by itself,
6. replaces the updater with the same version's, and tells the staff Discord channel how it went.

A self-built server switches to the published images on its first update; going back from that update returns to the local build. Running `up` by hand afterwards keeps working: `.env` names the pinned images.

**What it can do.** The updater is the only container with the Docker socket, which amounts to root on the host. It has no network and listens on nothing. The server asks it through files in the `xmage-updates` volume, and a request names only a version (`vX.Y.Z`, `sha-<hex>`, `master` or `latest`): the image names come from the updater's own image. Only the owner can ask, and each request goes in the audit log. Leave the profile off if that's more access than you want to give; the commands above do the same by hand.

The updater's log is under **Updater log** in the section, and `docker compose ... logs updater` shows what it saw at start. If a job is interrupted (the host rebooted), the section shows it as still running for as long as `status.json` says so: start the updater again and ask once more.

There are three ways to get a new version running. All of them keep the volumes, and settings stay in `.env`.

### Published images (production)

GitHub Actions builds both images for every master commit and every release (`.github/workflows/images.yml`), for amd64 and arm64, and pushes them to GHCR:

| Image | Tags |
|---|---|
| `ghcr.io/arcanite24/playmat-server` | `sha-<7>` for every build, `master` for master's newest, `vX.Y.Z` and `latest` for releases |
| `ghcr.io/arcanite24/playmat-web` | the same |

The compose file runs whatever `XMAGE_SERVER_IMAGE` and `XMAGE_WEB_IMAGE` in `.env` name, and falls back to the local build names when they're empty. To run a published version by hand:

```bash
XMAGE_SERVER_IMAGE=ghcr.io/arcanite24/playmat-server:v1.2.3
XMAGE_WEB_IMAGE=ghcr.io/arcanite24/playmat-web:v1.2.3
```

```bash
docker compose -f ops/web/docker-compose.yml --env-file ops/web/.env pull xmage web
docker compose -f ops/web/docker-compose.yml --env-file ops/web/.env up -d --no-build
```

Production doesn't do this by hand. A published GitHub release builds its images and deploys them after approval (`.github/workflows/deploy.yml`, see [RELEASING.md](../../RELEASING.md)). The workflow reaches the host as a `deploy` user whose key can only run `ops/web/deploy/playmat-deploy`. That script:

1. pulls both images and pins their digests,
2. snapshots the user databases into `/var/backups/playmat` (an online dump; the newest `SNAPSHOT_KEEP`, 5, are kept). The dump is packed there and removed from the backups volume, so deploys don't push nightly backups out. With less free disk than about twice the databases plus `SNAPSHOT_MIN_FREE_MB` (2048), the snapshot is refused, the deploy stops before changing anything, the staff channel is told, and the GitHub run fails,
3. drains the server: with games running it announces maintenance and waits up to 15 minutes for them to end,
4. writes the digests into `.env`,
5. runs `up -d --no-build` with the compose file the server image carries (`/opt/xmage/deploy-kit`), so a rollback also rolls back the compose file,
6. waits up to 5 minutes for `xmage` and `web` to be healthy and `https://DOMAIN/` to answer 200, and otherwise rolls back to the previous digests,
7. posts the result to the staff Discord channel, then removes images older than the previous version.

The workflow fails unless the host's output ends with `result: ok`, so a deploy stopped on the host (a failed snapshot, a rollback) never shows green. `playmat-deploy` is a host file: after changing `ops/web/deploy/playmat-deploy`, install it again (`sudo install -m 755 ops/web/deploy/playmat-deploy /usr/local/bin/`); a deploy doesn't update it.

On that host the stack lives in `/srv/playmat`: its `.env`, one compose kit per deployed version under `releases/`, and `current`. `ops/web/deploy/setup-deploy-user.sh` sets this up once, and the deploy user can't read a checkout under `/root`. From then on, use `playmat-compose` on the host in place of `docker compose -f ...`: for example `playmat-compose ps`, `playmat-compose logs -f xmage`, or `playmat-compose up -d --no-build` after editing `/srv/playmat/.env`. `playmat-deploy status` shows the current and previous versions.

### Multivac follows master (staging)

The group server on Windows runs master's newest images. `ops/web/pull-images.ps1` (Windows PowerShell 5.1) pulls `playmat-server:master` and `playmat-web:master` from GHCR and pins their digests in `ops\web\.env`. It then runs `up -d --no-build` with the compose kit from the server image, which it extracts to `ops\web\deploy-kit`. If the result isn't healthy within 5 minutes, it puts the previous `.env` back. When the digests haven't changed, it does nothing. The images are public, so it needs no secrets.

Docker Desktop's credential helper fails over SSH, so run the script from a scheduled task in the console session, the same way the build-based redeploy runs. Once, from the checkout (`git pull` first so the script is there):

```bat
schtasks /Create /TN playmat-pull /SC HOURLY /IT /F /TR "powershell -NoProfile -ExecutionPolicy Bypass -File C:\Users\neri\xmage-server\ops\web\pull-images.ps1"
schtasks /Run /TN playmat-pull
```

- The script finds the compose project from the running `xmage` container (`-Project` overrides it) and logs to `ops\web\pull-images.log`.
- `-Tag v1.2.3` runs a release instead of master. To build locally again, empty `XMAGE_SERVER_IMAGE` and `XMAGE_WEB_IMAGE` in `.env`.
- If an older task builds from the checkout (`up --build`), disable it: a build fails while `.env` names published images.

### Building on the host

```bash
git pull
docker compose -f ops/web/docker-compose.yml up -d --build
```

- This builds `xmage-web-server:local` and `xmage-web:local`. It works only while `XMAGE_SERVER_IMAGE` and `XMAGE_WEB_IMAGE` are empty. `ship-images.sh` sends images built elsewhere under the same names.
- The image ships its card database, so the first start after an upgrade takes seconds. The site comes up when the server reports healthy.
- Take a backup first (`xmage-backup once`) when the release notes mention database changes.

## Card image cache

The client shows card pictures from Scryfall. The `imgcache` service (nginx, `imgcache.conf.template`) keeps a copy, so
each picture and lookup leaves the box once instead of once per player:

| Path | Upstream | Cached for |
|---|---|---|
| `/img/cards/...` | `https://cards.scryfall.io/...` (pictures) | a year (404s: 1 day) |
| `/img/backs/...` | `https://backs.scryfall.io/...` (the classic card back setting) | a year (404s: 1 day) |
| `/img/api/...` (GET) | `https://api.scryfall.com/...` (per-card image links, which redirect to `/img/cards/...`) | 24 hours (404s: 1 hour) |
| `/img/api/cards/collection` (POST) | batch lookups of up to 75 printings, keyed on the request body | 24 hours |

- The web image is built with `VITE_IMAGE_PROXY=/img`, so the client uses these paths. Build with
  `--build-arg VITE_IMAGE_PROXY=` to send players straight to Scryfall instead. A client built without the setting
  (e.g. `npm run dev`) talks to Scryfall directly; links it has cached in the browser keep working either way.
- Requests to Scryfall carry the `User-Agent` and `Accept` headers Scryfall asks for. Cookies and client addresses
  are not passed on. Lookups that miss the cache are held to `IMGCACHE_API_RATE` for the whole site.
- When Scryfall is down or rate limits, expired copies are served (`proxy_cache_use_stale`).
- Responses carry `X-Cache-Status` (`HIT`, `MISS`, `STALE`...) for checking.
- Sizes: a `normal` picture is roughly 100 kB, so the 20 GB default holds around 200,000 pictures; lookups are small.
  Change `IMGCACHE_IMAGES_MAX_SIZE` / `IMGCACHE_API_MAX_SIZE` and `up -d`. nginx evicts the least recently used files,
  and anything unused for a year.
- Clear it (players' browsers keep their own copies):

```bash
C="docker compose -f ops/web/docker-compose.yml"
$C exec imgcache sh -c 'rm -rf /var/cache/nginx/scryfall/images/* /var/cache/nginx/scryfall/api/*'
$C restart imgcache
# or drop the volume: $C stop imgcache web && $C rm -f imgcache && docker volume rm <project>_xmage-imgcache && $C up -d
```

### Before going offline

A LAN party with no internet, or a day when Scryfall is down, still has every picture the cache already holds.
To prepare a server for that, fill the cache ahead of time with `warm-images.mjs` (Node 18 or later, from any machine
that reaches the site):

```bash
node ops/web/warm-images.mjs --site https://play.example.org                 # estimate the size and time, download nothing more
node ops/web/warm-images.mjs --site https://play.example.org --yes           # every card name Scryfall knows
node ops/web/warm-images.mjs --site https://play.example.org --names decks.txt --yes   # only these cards (deck lists work)
```

- It asks the site for the links a client uses when it can't reach Scryfall's lookups (a picture by card name,
  `/img/api/cards/named?...`), and for the picture each one points to. A game played offline then shows each card
  with Scryfall's default printing of it, rather than the exact printing.
- Every card name in `small` and `normal` (what the board shows) is about 76,000 lookups (38,000 per size) and
  4 to 5 GB. The estimate measures a sample first: check `IMGCACHE_IMAGES_MAX_SIZE` can hold it. Add `large` (the
  enlarged card) or `art_crop` (mat prints, deck boxes) with `--sizes`.
- It goes at 4.5 lookups a second (`--rate`), under the site's limit of 300 a minute per address
  (`IMG_API_RATE_LIMIT`), so all names take about five hours. Cached lookups are asked again after a day and
  pictures after a year, and whatever the cache holds is served when Scryfall can't be reached.
- Players' browsers keep the pictures they have shown, and the links they looked up, for a month.
- It needs this cache: a server run without Docker (below) sends players to Scryfall directly.

### Your own Scryfall mirror

If you keep a copy of Scryfall on your own network (pictures, and optionally its API), the image cache can take
everything from there instead. Set the base URLs in `.env` and run `up -d`:

```bash
IMGCACHE_CARDS_UPSTREAM=http://192.168.1.50:8000/cards   # plain http is fine on a LAN; a path prefix is fine
IMGCACHE_BACKS_UPSTREAM=http://192.168.1.50:8000/backs   # only for the classic card back setting
IMGCACHE_API_UPSTREAM=http://192.168.1.50:8000/api       # leave it on Scryfall if the mirror has pictures only
IMGCACHE_FALLBACK=on                                     # optional: Scryfall fills whatever the mirror lacks
```

What the mirror has to serve:

- **Pictures**: Scryfall's CDN layout under the base URL, `/{size}/{face}/{a}/{b}/{id}.jpg` (for example
  `/normal/front/7/6/7673784e-....jpg`). The query string Scryfall adds (`?1783903008`) is passed on, so ignore it.
  The board uses `small` and `normal`; the enlarged card uses `large`; mat prints and deck boxes use `art_crop`.
- **Lookups** (only if `IMGCACHE_API_UPSTREAM` points at the mirror): `POST /cards/collection` and
  `GET /cards/named` (with `format=image`, a redirect to the picture), answering with Scryfall's JSON. Keep the
  picture links in that JSON pointing at `https://cards.scryfall.io/...`: the client turns those into `/img/cards/...`,
  which this cache serves from `IMGCACHE_CARDS_UPSTREAM`. A redirect to the mirror's own picture URL (the
  `IMGCACHE_CARDS_UPSTREAM` address) is turned into `/img/cards/...` too.
- A mirror built from Scryfall's bulk data plus downloaded pictures usually has no API. Leave the lookups on Scryfall
  then: they are small, cached for a day, and held to `IMGCACHE_API_RATE`, and the pictures they point to come from
  your mirror.

Notes:

- The access log's `up=` field shows where each cache miss went: `docker compose logs imgcache`. Lookups appear twice,
  once as `/img/api/...` and once as the internal hop to the lookup upstream, which shows the mirror's address (or
  the mirror's and Scryfall's, when the fallback stepped in).
- Pictures already in the cache stay there. To take everything from the mirror right away, clear the cache (above).
- `IMGCACHE_API_RATE` limits lookups to the mirror too. A mirror on your LAN can take more: raise it.
- With `IMGCACHE_FALLBACK=off` (the default) a picture the mirror lacks is a blank card, and a mirror that's down
  answers `502`, which the client retries.

## Without Docker on a LAN

For the Compose stack on a LAN, see [Private server on a LAN](#private-server-on-a-lan). Without Docker you don't need the proxy at all. Build the client with `npm run build`, serve `Mage.Web.Client/dist` from any static server, and run the server as usual. Over plain HTTP the client connects to `ws://<page host>:17172`.

Add the page origin to `websocketAllowedOrigins` in `config.xml` on the `<server>` element, for example `http://192.168.1.20:8080`.

## Launch checklist

[LAUNCH.md](LAUNCH.md) is the go/no-go for promoting the public server: what was checked, how, what the owner still has to do, and the commands to check it again.

## Security notes

- Leave port 17172 unpublished. The bridge expects the proxy in front of it, for TLS, the origin check and the client address.
- Set `XMAGE_AUTH=true` on a public server, so names need passwords. Configure mail too, so players can reset their passwords.
- Caddy sends a `Content-Security-Policy`: scripts only from the site itself, styles from the site plus inline
  styles (React), pictures from the site, `data:`/`blob:` and Scryfall (a client built without the image proxy loads
  them from Scryfall directly), connections to the site, any `wss:` server and `api.scryfall.com`, and no framing
  (`frame-ancestors 'none'`). The one third-party script is Cloudflare Turnstile (`challenges.cloudflare.com` in
  `script-src`, `frame-src` and `connect-src`), which the client loads only on the registration and access forms of
  a server that turns it on. Adding a third-party script or host to the client means adding it there too.
- Rate limits per client address exist twice. Caddy limits how fast an address opens game connections
  (`WS_RATE_LIMIT` per `WS_RATE_WINDOW`) and Scryfall lookups (`IMG_API_RATE_LIMIT`), answering `429` with
  `Retry-After`. The server separately caps concurrent game connections per address
  (`-Dxmage.web.maxConnectionsPerIp`, 16 by default; set it through `XMAGE_JAVA_OPTS`). Players behind one NAT
  share both limits.
- The Caddy binary is built with [caddy-ratelimit](https://github.com/mholt/caddy-ratelimit), pinned to a commit in
  `Dockerfile.web`. Check `caddy validate` after bumping `CADDY_VERSION` or the module.
- With single sign-on, Caddy deletes `AUTH_TRUSTED_HEADER` from requests that don't come from `AUTH_TRUSTED_PROXIES`, and the server believes it only from `XMAGE_TRUSTED_PROXIES`. See [Single sign-on](#single-sign-on) for the check to run.
- Caddy sets `X-Forwarded-For` to the real client address and drops any value the client sent, because Caddy itself trusts no upstream proxies. It also adds `X-Real-IP`. The server only trusts those headers from `XMAGE_TRUSTED_PROXIES`. It defaults to `CADDY_IP`, so changing `XMAGE_SUBNET` and `CADDY_IP` together is enough.
