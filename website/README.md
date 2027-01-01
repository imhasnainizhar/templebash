# templebash website

The site: one page with an opener and four sections (`/gallery`, `/templates`, `/agents`, `/install`),
Next.js, App Router, plain CSS. Needs Node 22.18 or newer and pnpm.

```sh
pnpm install
pnpm dev                     # http://localhost:3000
pnpm build && pnpm start     # the production build
pnpm typecheck && pnpm test
pnpm sync-art                # redraw what the site takes from the rest of the repository
```

`sync-art` copies the art, palettes and icon from `docs/design-system` and `packaging`, and draws the 28
start-screen templates with the app's own code in `crates/tb-core`. That part needs cargo and takes about
20 s. It runs `cargo --offline`, so on a fresh machine run `cargo fetch` at the repository root first. It
rewrites `public/art`, `lib/templates.ts` and `app/icon.svg`.

The star count and the download table come from GitHub's API on the server, at most once an hour. The
browser calls no one else. On Vercel, set the root directory to `website`; everything the build needs is
committed here.
