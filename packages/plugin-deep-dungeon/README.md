English | [简体中文](README.zh-CN.md)

# Deep dungeon bestiary

Shows the selected monster's name, HP, guide and control resistances. The reference view offers a searchable bestiary and manual floor guides for Palace of the Dead, Heaven-on-High, Eureka Orthos and Pilgrim's Traverse. Arrow keys move between tabs. Enter or Space opens the focused tab.

## Build

Run this from the repository root.

```sh
pnpm --filter @ffcafe/mojito-plugin-deep-dungeon build
```

The build uses the reviewed JSON in `data/` and generates the catalog offline. Each guide records the Wiki page, revision and section used. The package attributes the adapted Simplified Chinese guides in `licenses/Wiki-data.md` under CC BY-NC-SA 3.0. The plugin code uses AGPL-3.0-only.

Client names use `session.dataLanguage` with `data.rows` and the verified zero-based BNpcName column 0. When client names are unavailable, the plugin uses the Wiki name and ID. The Plugin API minimum is `^2.0.0`.
