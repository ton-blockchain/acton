# Acton Docs

This directory contains the documentation site for Acton. It is a static
[Next.js](https://nextjs.org/) application backed by
[Fumadocs](https://fumadocs.dev/) and MDX content, with a custom landing page,
docs navigation, local search, Open Graph image generation, and syntax
highlighting for Acton and TON-related languages.

## What lives here

- `content/docs/`: end-user documentation pages written in MDX.
- `content/docs/**/meta.json`: sidebar structure and section metadata.
- `src/app/`: Next.js routes for the landing page, docs pages, search endpoint,
  and generated OG images.
- `src/components/`: reusable UI for the landing page and docs experience.
- `src/lib/`: content loading, source mapping, and docs helpers.
- `grammars/`: custom Shiki grammars used for highlighted code blocks.
- `source.config.ts`: Fumadocs and MDX configuration for the docs collection.

## Local development

This workspace uses Bun. The required Bun version is pinned in `package.json`.

```bash
bun ci
bun run dev
```

Open `http://localhost:3000` for the landing page and
`http://localhost:3000/docs/welcome` for the documentation entry point.

## Available scripts

- `bun run dev`: start the local development server.
- `bun run build`: run `next build` and export the static site to `out/`.
- `bun run start`: run Next's standard production server script; GitHub Pages
  and Netlify use the static `out/` export from `bun run build`.
- `bun run lint`: run ESLint for the docs app.
- `bun run generated-source`: refresh Fumadocs generated source files.
- `bun run docs-lint`: validate links, docs navigation, and code-block line length.
- `bun run lint:links`: validate internal and external MDX links.
- `bun run lint:links:internal`: validate internal MDX links without network requests.
- `bun run lint:links:external`: validate external MDX links and fail on redirects.
- `bun run lint:navigation`: validate that every MDX page is reachable from Fumadocs navigation.

Production deployment is handled by CI via `.github/workflows/deploy-docs.yml`.

## Netlify deploy previews

This repo also includes a root-level `netlify.toml` for Netlify Deploy
Previews of the docs app. The Netlify build is scoped to `docs/`, publishes
`docs/out`, and skips non-PR contexts so GitHub Pages remains the production
host.

To enable previews:

1. Link the repository to a Netlify site with continuous deployment enabled.
2. Keep Deploy Previews enabled for pull requests in the Netlify site settings.
3. Leave the build settings managed by `netlify.toml`.

With this setup, Netlify will post a Deploy Preview for pull requests that
change files under `docs/`.

## Editing content

Most docs changes happen under `content/docs/`. When you add or move pages,
update the nearby `meta.json` so navigation stays correct. For richer content,
reuse the shared MDX components and docs UI instead of embedding one-off markup
directly into pages.

Use `<AvailabilityBadge since="trunk" />` next to a new Acton feature or API
change. For an existing API with a new option, place the badge next to that
option and state which behavior it covers. When preparing a release, replace
`trunk` with the first release that includes the feature, such as `Acton 1.3`
or `Acton 1.2.1`. Keep earlier availability markers intact.

Generated references use a standalone `Available since trunk.` in their source.

- Add `/// Available since trunk.` to new public functions and types in `lib/`.
- Put the version note first in a linter rule's doc comment and update its lifecycle version.
- Use `v1.0.0` for linter rules released before Acton 1.0; preserve their stable or preview status.
- Add a standalone version paragraph to the relevant command or option in `src/doc/man/`.

`acton docgen` renders these notes as badges on the site and keeps plain text in
terminal and manpage output. Update generated pages through their source files.

Some docs trees are generated and should not be edited by hand. Their
source-of-truth inputs live outside `docs/`:

- `src/doc/man/*.md` -> command docs, terminal help text, and manpages
- `lib/` -> `content/docs/standard_library`
- `crates/tolk-compiler/assets/tolk-stdlib/` -> `content/docs/tolk_standard_library`
- linter rule metadata -> `content/docs/rules`

After changing those inputs, rerun:

```bash
cargo run --bin acton -- docgen
```
