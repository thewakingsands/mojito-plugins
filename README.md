# LookingGrass Plugins

English | [简体中文](README.zh-CN.md)

This repository holds the LookingGrass plugin SDK, the packaging tool, developer examples and all official plugins. Damage statistics, raid callouts, overlays and the other features of LookingGrass are all provided by plugins.

- **Built on web technologies**: The plugin background is a standard ES module and pages are ordinary web pages, built with frontend tools such as Vite and React; pages support HMR during development.
- **Runs without packaging**: Register the plugin folder in LookingGrass to run it, without changing LookingGrass itself.
- **Complete TypeScript types**: The session, game state, combat events and game data are obtained through subscriptions, and the SDK ships complete type declarations.
- **Consistent interface style**: The host injects `--mojito-*` style variables into every page and offers an optional base stylesheet, so plugin pages match the main window and follow the light and dark themes.
- **Self-publishing**: Sign the plugin package with your own key and put it on any static website with a `catalog.json`; users add that plugin repository to install and update the plugin.
- **Native plugin support**: When lower-level access is needed, write a native Windows DLL plugin through the C ABI.

## Getting started

A plugin needs only two files. `plugin.json` declares the plugin's ID, entry and the permissions it needs:

```json
{
  "schemaVersion": 1,
  "id": "example.hello-lookinggrass",
  "name": "Hello LookingGrass",
  "version": "0.1.0",
  "apiVersion": "^1.0.0",
  "category": "feature",
  "entry": { "kind": "worker", "path": "entry.mjs" },
  "capabilities": ["session.read"],
  "networkOrigins": []
}
```

`entry.mjs` is the plugin's background; LookingGrass calls `activate(context)` when it starts the plugin:

```js
export async function activate(context) {
  const subscription = context.session.subscribe((batch) => {
    for (const session of batch.items) context.log.info('Session changed', { state: session.state })
  })
  await subscription.ready
  return () => subscription.dispose()
}
```

Register the folder in the LookingGrass developer tools and start it, and the plugin logs show each change of the session state. For the full steps, as well as pages, overlays, permissions, packaging and publishing, see the [plugin documentation](https://thewakingsands.github.io/mojito-plugins/docs/en/).

Plugins can be packaged and verified with the npm tool [`@ffcafe/mojito-package`](packages/package/README.md), or with the in-browser [package workbench](https://thewakingsands.github.io/mojito-plugins/), which keeps keys and files on your machine.

## Developer examples

- [`examples/plugin-worker`](examples/plugin-worker): a plugin with only a background, which subscribes to the session state, writes logs and saves its configuration.
- [`examples/plugin-views`](examples/plugin-views/README.md): a plugin with pages and overlays, showing how the background and pages communicate and how to use HMR during development.
- [`examples/tts-provider`](examples/tts-provider): a plugin that provides two beep voices for text-to-speech and speaks in two TTS channels.
- [`examples/plugin-native-rust`](examples/plugin-native-rust): a native plugin written in Rust.
- [`examples/catalog`](examples/catalog/README.md): a statically published plugin repository with signed `.lgpkg` packages and their repository metadata.
- [`examples/overlayplugin-fixture`](examples/overlayplugin-fixture/README.md): a set of synthetic input data for testing OverlayPlugin-compatible overlays.

## Official plugins

The source of every official plugin is in this repository and serves as a complete reference implementation.

| Plugin            | Directory                       | Description                                                                                       |
| ----------------- | ------------------------------- | ------------------------------------------------------------------------------------------------- |
| Combat Statistics | `packages/combat-statistics`    | Tracks damage, healing and damage taken for the party, records every encounter for review, and provides combat data to overlay plugins |
| Raidboss          | `packages/plugin-raidboss`      | Gives text, sound and voice callouts for encounter mechanics and shows an ability timeline; the triggers come from cactbot |
| Damage meters     | `packages/overlay-plugins`      | Includes damage meters written for OverlayPlugin, such as Kagerou, Ember and MopiMopi             |
| Matcha            | `packages/matcha`               | Provides notifications for FATEs, duty finder and treasure hunts, along with market board prices, submarine voyages and fishing logs |
| SkillDisplay      | `packages/plugin-skill-display` | Shows the abilities you use on a timeline                                                         |
| DeepSeek Voices   | `packages/deepseek-tts`         | Provides DeepSeek's Stella and Tide voices for text-to-speech                                     |
| ACT Log           | `packages/act-log`              | Writes a live capture or a replayed recording to an ACT-format log file                           |
| Latency           | `packages/ping`                 | Shows the latency and loss rate to the game server in an overlay; the native backend is in `crates/ping` |

The combat model of Combat Statistics (`packages/combat-model`) splits damage over time and attributes damage to buffs. The Raidboss runtime and rule sets are in `packages/raidboss`, and the build tool for community rule packs is in `packages/raidboss-tools`. Overlay templates are built from pinned upstream commits with the patches kept in this repository.

## Package format

Plugins ship as `.lgpkg` files: 7z archives signed with Ed25519, verified against the signature, the signed manifest and every file in the archive. A single Rust codec (`crates/package`) provides the command-line tool, a Node-API addon and the WASM build shared by Node and browsers, and the LookingGrass host uses it to verify packages too. The native plugin protocol and C headers are in `crates/plugin-protocol` and `include`.

## License

The [root license](LICENSE) is AGPL-3.0-only. It covers the project's own code unless a component specifies its own license. The [plugin SDK](packages/plugin-sdk/LICENSE) uses LGPL-3.0-only and the [packaging tool](packages/package/LICENSE) uses AGPL-3.0-only.

Third-party code and assets, including game assets, are outside the scope of the root license. See the notices supplied with each component.

## Contributing

You need Node.js 24, pnpm 12 and stable Rust.

```sh
git clone --recurse-submodules https://github.com/thewakingsands/mojito-plugins.git
cd mojito-plugins
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked
pnpm install --frozen-lockfile
pnpm build
pnpm test
```

`pnpm docs:dev` previews the plugin documentation locally. Repository conventions and all check commands are in [AGENTS.md](AGENTS.md) (Chinese), and the release process for the SDK, the packaging tool and official plugins is in [docs/releasing.md](docs/releasing.md) (Chinese).

The host application is in the [Mojito](https://github.com/thewakingsands/Mojito) repository.
