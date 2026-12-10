# Single-binary blog

1. Download and extract the archive for your operating system from [Colophon Releases](https://github.com/wenaryHY/colophon/releases).
2. Put the `colophon` executable in an empty folder and start it from that folder. On Windows, run `.\colophon.exe`.
3. Open `http://127.0.0.1:2000/admin`, complete setup, and publish an article. Go to `http://127.0.0.1:2000/` to see it in the built-in theme.

The default configuration, admin bundle and default theme ship in the executable. SQLite and the working directories are initialized on first launch. Publish a homepage layout from **Themes → Homepage sections** or open **Page sections** from a saved page.

To configure public HTTPS, copy [config.toml](config.toml) into `config/local.toml`, fill in the domain and contact email, and set `COLOPHON__AUTH__SECRET` to a unique random secret. The HTTP-01 challenge requires the domain to resolve to this machine and port 80 to be reachable. The HTTPS listener defaults to port 443.

Back up from the admin panel while the server runs. To copy the database itself, shut down Colophon cleanly first. The default SQLite driver includes media BLOBs in the database. Copy any disk overrides or custom HTML pages separately.
