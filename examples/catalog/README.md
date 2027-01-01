# Static plugin catalogs

English | [简体中文](README.zh-CN.md)

This example contains a signed no-op Worker plugin for Plugin API 1.0. Its source is
in `plugin`; `first.lgpkg` contains that source and an embedded signature.
`catalog.json` records the size and SHA-256 of the complete `.lgpkg` file.
No private signing key is included. Use these artifacts only for testing.

Upload `catalog.json` and `first.lgpkg` to static hosting. Replace
the catalog's `downloadUrl` with the package's permanent absolute HTTP or HTTPS URL.
Changing the download URL does not require signing the package again. Changing any
package bytes does.

For GitHub Pages, use direct file URLs such as
`https://<owner>.github.io/<repository>/catalog.json`. For GitHub raw hosting, use
`https://raw.githubusercontent.com/<owner>/<repository>/<ref>/catalog.json`;
`github.com/.../blob/...` pages are not catalog files. Relative URLs are unsupported.
The catalog requires HTTPS, and its redirects cannot downgrade to HTTP. Only loopback hosts,
such as `http://127.0.0.1:18080/catalog.json`, can serve it over HTTP. ETag and Last-Modified are optional.

Each release requires `pluginId`, `version`, `apiVersion`, `downloadUrl`, `size`,
`sha256`, `manifest` (the package's signed `plugin.json`, from which LookingGrass shows the
plugin's details before downloading) and `signer` (the SHA-256 fingerprint of its
signing key). `changelog` is optional. Native plugins specify `os: win32`
and `arch: x64` together; Worker plugins omit both. Signatures are embedded in the
package; catalogs do not have a `signatureUrl` field. The plugin's category is the
`category` in the signed manifest (`feature` here); a release has no `category` field of
its own, and an entry whose manifest differs from the package, even in `category` alone,
is refused at install.

Build the CLI and verify the example locally:

```sh
pnpm build:package
./target/release/mojito-package verify examples/catalog/first.lgpkg
node scripts/package-cli-smoke.mjs
```

Use `target/release/mojito-package.exe` on Windows. Verification checks the embedded
signature and every archive member. A valid self-signature does not authenticate
a publisher; supply a separately trusted fingerprint to `verify` when needed.

To build your own package, keep your private JWK outside the plugin directory and
use the [package CLI](../../crates/package/README.md). Generate the catalog entry from the
resulting `.lgpkg` file with the host's `tools/catalog/entry.mjs` instead of writing it
by hand: it records the file's size, SHA-256 and signer and copies the signed manifest. The host's
[catalog validator](https://github.com/thewakingsands/mojito/tree/master/tools/catalog)
checks metadata with the client's parser.
