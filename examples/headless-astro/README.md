# Colophon with Astro

This example builds a static article list and detail pages from Colophon's public REST API. Node is used during the Astro build. Serve the resulting `dist/` directory with any static host.

1. Start [Colophon](../single-binary-blog/README.md) and publish an article.
2. From this directory, run `npm ci` and `npm run build`. Use Node.js 22.12 or later.
3. Run `npm run preview` and open the reported URL.

The example fetches from `http://127.0.0.1:2000` by default. Set `COLOPHON_URL` in an `.env` file or in the build environment to use another server. Use a browser-accessible URL if your posts contain uploaded images. The example uses the HTML rendered by Colophon and points image URLs under `/uploads/` back at that server. Each static build fetches a fresh copy of the published articles. A `post.after_publish` Webhook can trigger a rebuild in your static host.
