# Overlay plugin resources

English | [简体中文](README.zh-CN.md)

`node scripts/overlay-templates/build.mjs` builds the pinned upstream sources fetched into `.tmp/overlay-templates/sources`
into `packages/overlay-plugins/dist/<template>`, one directory per template listed in the script. Build
that workspace to add its manifests and workers. The launcher builds independently.
The build reuses locally available commits. When updating a revision, also check the pinned upstream version
for templates without a version in their upstream `package.json`.

The script uses checked-in npm locks, the build tool each template pins (for example Parcel 2.16.4), Bun 1.3.11 and source patches.
Dependencies and generated sources stay in `.tmp/overlay-templates`; fixed source checkouts stay
unchanged. Runtime outputs include the upstream and patch links in `SOURCE.txt`,
upstream metadata in `SOURCE.json` and applicable licenses.

Package pages use the existing sandboxed compatibility preload and their owner's
ResourceProvider. Navigation is restricted to the plugin's declared documents.
See the [overlay plugin workspace README](../../packages/overlay-plugins/README.md) for packaging and service setup.

The default build and official packaging share `templates.mjs`. The default build clears the template output. Official packaging writes only verified plugin packages and checksums.

Supplemental licenses for bundled Aldrich, Lato and Material Icons fonts are recorded in [font-licenses](font-licenses/README.md); existing Fontsource licenses remain included.

## Browser acceptance before release

Before releasing a changed official template supported by LookingGrass’s browser access, test its actual build with the current or candidate host. Copy the address from LookingGrass and open it in a regular browser and Linux OBS. Check combat rows, transparent clearing, reconnect, refresh, and settings. Use an isolated profile with synthetic combat data.

Check that the bridge consumes `#access=` before the template starts and that the template can navigate and refresh its own `location.hash`. For hash routers, also check opening and leaving settings, back and forward navigation, and rebuilding the source on scene changes. Record the version, pinned source, and observed results. Redact address credentials from the evidence.

Record a JSON object with `host` (the tested LookingGrass build) and a `templates` array. Each record has `name`, package `version`, `source` from `SOURCE.json`, `fragment`, `browser`, `obs`, and `evidence` (where to find the evidence). Set the three results to `pass` after the actual checks pass. Then run:

```sh
node scripts/overlay-templates/verify-browser-release.mjs browser-report.json skyline kagerou
```

Replace the sample names with all changed supported templates in the release. With no names, the command checks the default official list. Save the record and output before continuing the official release procedure. The command checks the evidence record against the build. The release operator performs the browser and OBS checks.
