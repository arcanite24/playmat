# Unraid Community Applications template

This folder holds the Unraid Community Applications (CA) template for the single-container Playmat image (`ghcr.io/arcanite24/playmat`).

- `playmat.xml`: Unraid Docker template (`<Container version="2">`) targeting `ghcr.io/arcanite24/playmat:latest`, mapping port `8080` and `/data` with `PUID=99` / `PGID=100`.
- `ca_profile.xml`: Maintainer profile required at the root of an Unraid CA template repository.

## Publishing to Unraid Community Applications

1. Make sure the all-in-one image `ghcr.io/arcanite24/playmat:latest` has been published by `.github/workflows/images.yml` (push to `master` or cut a release tag) and that the GHCR package visibility is **Public**.
2. Create a support thread in the [Unraid Docker Containers forum](https://forums.unraid.net/forum/47-docker-containers/) titled `[Support] Playmat - Web Client & Server for XMage`.
3. Update `<Support>` in `playmat.xml` with that forum thread URL.
4. Create a small public GitHub repository (for example `arcanite24/unraid-templates`) with:
   - `LICENSE` (MIT)
   - `ca_profile.xml` at the repository root
   - `templates/playmat.xml`
   (Update `<TemplateURL>` in `playmat.xml` if you use a different repo name or branch.)
5. Sign in to the [Unraid Community Applications Portal](https://ca.unraid.net), add your template repository, run **Validate and Scan**, and submit it for catalog inclusion.

## Manual installation on Unraid (before CA listing is live)

Users can test the template immediately by copying `playmat.xml` to `/boot/config/plugins/dockerMan/templates-user/my-playmat.xml` on their Unraid server and selecting `playmat` under **Docker -> Add Container -> Select a template**.
