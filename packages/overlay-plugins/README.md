# Overlay plugins

English | [简体中文](README.zh-CN.md)

Build the SDK and this workspace to produce one runtime tree per OverlayPlugin template under `dist`:
`kagerou`, `skyline`, `faceroll`, `horizoverlay`, `cmskin`, `mopimopi1`, `ikegami`, `ember`,
`amethyst`, `klondike` and `glass`. The build fetches the fixed upstream commits into its own temporary directory.

Ember and Glass require LookingGrass Plugin API 2.4.0. The other plugins require API 2.0.0.
All require the `ffcafe.combat-statistics/overlay` service v1. Install
and enable combat statistics, then enable the overlay plugin. Restore a stopped provider and re-enable the
consumer to reconnect.

Character names in combat statistics follow the overlay's `identity.read` permission. When it is off, the overlay
uses stand-in names for players. Ember clears its recent encounter list when the name visibility changes.

Ember uses structured game observations for the party list, skill and status timers, and HP/MP warnings.

Faceroll, Horizoverlay, Ikegami (legacy icon style), Kagerou and MopiMopi1 use the game's glowing job icons.
Ember and Glass use the game's framed job icons. These overlays display the job abbreviation when an icon is
unavailable. CMSkin uses the job icons included in its template. Ember uses the current game's action and
status icons from `/client/icon/action/<id>` and `/client/icon/status/<id>`.

Glass uses structured actions for cooldowns and combat statistics for death and encounter alerts. It also plays the death alert if the game reports your death shortly after leaving combat.
Reopening Glass restores cooldowns that have time remaining. For sound alerts, enter the packaged path
`sounds/glass-alert.wav` in Glass Settings. Speech uses the voice configured in LookingGrass.

Template builds retain WOFF2 wherever available and copy only the font weights used by the pages.

Horizoverlay includes base combat classes in the default combatant list. Enable its jobless setting to show rows with no recognized job.

Use the existing Rust CLI with a private Ed25519 JWK to create each package, for example:

```sh
mojito-package pack dist/kagerou private-key.json Kagerou.lgpkg lzma2
mojito-package pack dist/skyline private-key.json Skyline.lgpkg lzma2
mojito-package verify Kagerou.lgpkg
```

Normal builds need no signing key. Each plugin homepage opens its pinned upstream
source. The runtime tree records the matching patch in `SOURCE.txt` and retains the
license notices. Template pages load directly from installed `.lgpkg` resources.

`registerCombatants(ctx, channel)` in `src/combatants.ts` registers `${channel}/combatants` for modern
`getCombatants` calls; register it before opening the overlay and dispose it when stopping. Ember uses `combat`.
Queries support ID/name union filtering and case-sensitive `props` projection. Names match fully, ignoring case.
Empty filters select all actors; empty `props` selects all available fields.

Supported fields are `ID`, `Name`, `Job`, `Level`, `CurrentHP`, `MaxHP`, `CurrentMP`, `MaxMP`,
`PosX`, `PosY`, `PosZ`, `Heading`, `OwnerID`, `TargetID`, `WorldID`, `CurrentWorldID`, `WorldName`,
`BNpcID`, `BNpcNameID` and `Type`. Missing values are omitted; known absent owner/target IDs are zero.
Position uses game x/z/y, with height in `PosZ`. Heading preserves radians. When requested and data is
available, `WorldName` reads the home world's display name from the client's `World` table. Queries
preserve SDK identity handling and return `unavailable` if their source changes before completion.
