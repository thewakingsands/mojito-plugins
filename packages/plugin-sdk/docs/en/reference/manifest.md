# Manifest fields

The root directory of every plugin package must contain a `plugin.json`, which is the plugin's manifest. This page lists all of its fields and validation rules. For what the manifest is for and how to write it, see [Plugin structure](../guide/structure.md).

LookingGrass ignores unknown manifest fields during validation and preserves them as-is. It still rejects manifests that are missing required fields, have duplicate permissions or have invalid paths. The `manifest()` function exported from `@ffcafe/mojito-plugin-sdk/schema` runs the same checks that LookingGrass uses. For the type definition, see `Manifest` in the SDK.

## Fields at a glance

| Field | Type | Required | Description |
| --- | --- | --- | --- |
| `schemaVersion` | `1` | Yes | Always `1`. |
| `id` | `string` | Yes | The plugin's unique identifier. For the rules, see [Plugin ID](#plugin-id) below. |
| `name` | `string` | Yes | The plugin's name. It can't be empty. |
| `version` | `string` | Yes | The plugin's version number, in canonical SemVer format, for example `1.2.0`. |
| `apiVersion` | `string` | Yes | The range of Plugin API versions the plugin is compatible with, written as a SemVer range. Write `^1.0.0`. |
| `category` | `string` | Yes | The plugin's main use, `"feature"` or `"overlay"`. See [Category](#category). |
| `entry` | `object` | Yes | The plugin's backend entry. See [Entry](#entry). |
| `requiresAdmin` | `boolean` | No | Only a native plugin may set this to `true`. See [Administrator privileges](#requiresadmin). |
| `capabilities` | `string[]` | Yes | The permissions the plugin needs. It can be an empty array. See the [permission list](./capabilities.md). |
| `networkOrigins` | `string[]` | Yes | The websites the plugin can access. It can be an empty array. See [networkOrigins](#networkorigins). |
| `storage` | `object` | No | The storage budget the plugin declares. See [Storage budget](#storage). |
| `services` | `object` | No | The services the plugin provides and uses. See [Services](#services). |
| `tts` | `object` | No | The voice channels the plugin uses to read text aloud. See [Voice channels](#tts). |
| `author` | `string` | No | The author. If present, it can't be empty. |
| `description` | `string` | No | A short description of the plugin. If present, it can't be empty. |
| `homepage` | `string` | No | The plugin's homepage. If present, it can't be empty. |
| `license` | `string` | No | The plugin's license. If present, it can't be empty. |

## Plugin ID

`id` is written as `<namespace>.<plugin name>` or `<author>.<plugin name>`, for example `ffcafe.matcha`. It has to meet these rules:

- It must contain exactly one dot, and neither side of the dot can be empty.
- Both sides of the dot can use only lowercase letters, digits, hyphens and underscores.
- The total length can't exceed 64 characters.
- The part before the dot can't be a reserved Windows device name, such as `con`, `nul`, `com1` or `lpt1`.

LookingGrass identifies plugins by ID, and a plugin whose ID has been changed is treated as a different plugin. So don't change the ID after publishing. See [Don't change the ID after publishing](../guide/structure.md#don-t-change-the-id-after-publishing).

## `apiVersion`

A SemVer range; write `^1.0.0`. The plugin can start only if this range includes LookingGrass's current Plugin API version. Otherwise startup fails with the error code `incompatible_version`.

## `category`

`category` determines where the plugin repository lists your plugin. Use `overlay` only for overlay templates and skins that display combat statistics. Use `feature` for all other plugins, even if they only provide an overlay.

| Value | Repository category | When to choose it |
| --- | --- | --- |
| `"feature"` | Feature plugin | Plugins that supply statistics, display latency, show a skill timeline or provide other features. |
| `"overlay"` | Overlay | Overlay templates and skins that display combat statistics, such as damage meters. |

Pick exactly one category. For example, Combat Statistics supplies data to skins and chooses `"feature"`, while the Ember skin displays that data and chooses `"overlay"`. LookingGrass does not infer the category from the entry, permissions, services or pages, and gives a plugin without the field no default.

The value must match the table exactly. A missing field fails with `Missing field`; an empty string, a different case, surrounding spaces, `"all"`, an array, `null` and every other value fail with `Invalid category`. `all` is only the repository's "All" filter and can't be written in a manifest.

This field is checked separately from `apiVersion`; keep writing `"apiVersion": "^1.0.0"`. An older package without the field no longer passes validation: add the field, raise `version`, sign the package again and update its catalog entry. See [Publishing](../guide/publishing.md).

## `entry`

When the backend is a Worker, `entry` is written as:

| Field | Value |
| --- | --- |
| `kind` | `"worker"` |
| `path` | The path of the entry file in the package. The extension has to be `.js` or `.mjs`. |

When the backend is a native DLL, `entry` is written as:

| Field | Value |
| --- | --- |
| `kind` | `"native"` |
| `path` | The path of the DLL in the package. The extension has to be `.dll`. |
| `os` | `"win32"` |
| `arch` | `"x64"` |
| `abiVersion` | `1` |

`entry` can't contain fields other than those in the tables. For details on native plugins, see [Native plugins](../guide/native.md).

## `requiresAdmin`

Only native plugins may set this top-level field to `true`. LookingGrass warns before installation or update: while this version is installed, even if the plugin is disabled, the application requests administrator privileges at startup. If the user cancels Windows elevation, the plugin still starts; handle restricted calls failing by degrading gracefully or notifying the user.

- Older hosts with strict manifest field validation reject local packages containing `requiresAdmin` and fail to load the entire repository if any manifest contains it, even when the value is `false`.
- Hosts that preserve unknown fields but do not yet implement `requiresAdmin` still list and install the plugin normally. They do not request elevation or lock the setting based on this field.

A plugin that needs administrator privileges gets them only through this field; don't request elevation from the plugin itself. The temporary elevated process LookingGrass uses to connect to a game that runs as administrator serves only that connection, and plugins can't use it. Even when the game runs as administrator, the host and plugins stay unelevated.

Omit this field if the plugin does not need this feature.

## `networkOrigins`

Each item has to be a canonical `http:` or `https:` origin, for example `https://api.example.com`. If you pass it to `new URL()`, the resulting `origin` should be exactly the same as what you wrote. So an origin can't be followed by a path, query parameters or a trailing `/`, can't contain a user name or password, the host name has to be lowercase, and the default port can't be written out.

Pages can load scripts from these origins, request them with `fetch`, and load their images, styles, fonts and media. For requests the backend makes through `context.http.request`, the address and the address after each redirect also have to be in the list. Otherwise the request fails with the error code `permission_denied`. See [Network requests](../guide/network.md) for details.

## `storage`

| Field | Type | Default | Description |
| --- | --- | --- | --- |
| `totalBytes` | `number` | 67108864 (64 MiB) | The budget for all of the plugin's storage. |
| `fileBytes` | `number` | 3145728 (3 MiB) | The budget for a single file. |

Both `totalBytes` and `fileBytes` can be omitted. If present, they have to be integers no lower than the defaults, and `fileBytes` can't exceed `totalBytes`. Native plugins can only use the default per-file budget.

This budget is declared by the plugin and kept by the plugin itself. LookingGrass shows it to the user, but doesn't reject writes because the budget is exceeded. While the plugin is running, it can read the budget from `storage.pluginBytes` and `storage.fileBytes` of `context.limits`. `defaultStorageLimits`, exported by the SDK, holds the defaults, and `storageLimits(manifest)` returns the budget that actually applies to a given manifest. See [Storage budget](../guide/storage.md#storage-budget) for details.

## `services`

| Field | Fields of each item | Description |
| --- | --- | --- |
| `provides` | `name`, `version` | The services the plugin provides. `name` only describes what the service is for and doesn't include the plugin ID. `version` is a canonical SemVer version number. |
| `consumes` | `name`, `versionRange`, `optional` | The services the plugin uses. `name` is written as the full `pluginId/name`. `versionRange` is a SemVer range. `optional` set to `true` means the plugin can work without this service. |

Both `provides` and `consumes` can be omitted, and each item in them can't contain fields other than those in the table. Service names can use only lowercase letters and digits, optionally separated by dots, hyphens or underscores.

A service with `optional` set to `false` is a prerequisite for the plugin to run: if its provider isn't installed, isn't enabled, or the service's version doesn't match `versionRange`, the plugin doesn't start. When LookingGrass starts, it starts the providers of these services first. If the service is still unavailable when the plugin starts, startup fails with the error code `unavailable`. Providing a service needs the `services.provide` permission, and using a service needs the `services.consume` permission. See [Required and optional services](../guide/services.md#required-and-optional-services) for details.

## `tts`

```json
{ "tts": { "channels": [{ "id": "alarm", "name": "Alert" }] } }
```

Each item in `tts.channels` contains `id` and `name`, and `name` can't be empty. Channel IDs are written the same way as service names and can't be duplicated.

As soon as a plugin declares the `tts.say` permission, it automatically gets a `default` channel, whose default display name is “默认” (Default). Listing `default` in `channels` only changes the name it displays. `ttsChannels(manifest)`, exported by the SDK, returns all the channels the plugin actually has. See [Sound](../guide/sound.md) for details.

## Paths inside the package

Paths referenced in the manifest, and the paths of all files in the package, have to meet these requirements:

- They use `/` as the separator, are relative to the root of the package, and can't be longer than 240 characters in total.
- They can't contain `\`, `:`, `<`, `>`, `"`, `|`, `?`, `*` or control characters.
- None of the parts separated by `/` can be empty or be `.` or `..`. No part can end with a dot or a space, and no part can be a reserved Windows device name.
- A package can't contain paths that differ only in letter case, because they would conflict with each other on Windows.

## Complete example

```json
{
  "schemaVersion": 1,
  "id": "example.raid-helper",
  "name": "Duty Helper",
  "version": "1.0.0",
  "apiVersion": "^1.0.0",
  "category": "feature",
  "entry": { "kind": "worker", "path": "entry.mjs" },
  "capabilities": ["game.read", "events.read", "ui.register", "tts.say", "services.consume"],
  "networkOrigins": ["https://api.example.com"],
  "storage": { "totalBytes": 67108864 },
  "services": {
    "consumes": [{ "name": "ffcafe.combat-statistics/overlay", "versionRange": "^1.0.0", "optional": true }]
  },
  "tts": { "channels": [{ "id": "alarm", "name": "Alert" }] },
  "author": "Example",
  "description": "Reads out mechanic callouts in duties.",
  "license": "MIT"
}
```
