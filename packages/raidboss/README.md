# Raidboss runtime (preview)

English | [简体中文](README.zh-CN.md)

This package adapts the fixed cactbot revision recorded in
[vendor/cactbot/PROVENANCE.md](vendor/cactbot/PROVENANCE.md). It consumes structured
LookingGrass events; production matching never synthesizes combat log lines. The ordinary
Worker plugin is `@ffcafe/mojito-plugin-raidboss`, with the fixed upstream rule and timeline corpus. P1N is the reference acceptance
encounter. Each rule reports unsupported or unavailable inputs separately.

Build the SDK and runtime, then `@ffcafe/mojito-plugin-raidboss`. Sign the generated directory
with the existing package CLI:

```sh
mojito-package pack packages/plugin-raidboss/dist private-key.json Raidboss.lgpkg lzma2
mojito-package verify Raidboss.lgpkg
```

The private key is an Ed25519 JWK and stays outside the package. The signed package installs
through the normal plugin UI. The plugin requires Plugin API 1.0.
Collection strategy defaults and saved overrides are available in the management page
while the collection is active. Collections with `resetWhenOutOfCombat: false` retain
their state until an explicit reset or source/zone change.

With transparency enabled and editing off, the overlay leaves the game visible and
clickable, even under alerts and timers. When idle it draws nothing. Check the
management page for source, rule and audio diagnostics. Alerts appear above the
timeline without moving it. Upcoming bars fill as the countdown runs and turn gold
with less than six seconds left. Active bars have a localized prefix and a thicker
teal track that drains. Opening the overlay mid-mechanic preserves progress.
Countdowns follow the source clock and freeze when replay pauses.

Synthetic tests cover the complete P1N trigger corpus, pinned upstream network-regex
matching and callback order, translated conditions, party class/job roles, coordinate
axes, multi-target ordering, timeline windows and loop/reset, cancellation, isolated
rule faults, missing fields, and configuration conflicts. The order oracle shares
output helpers with the adapted runtime; it does not independently verify browser
rendering, speech, or actual game recordings. No real player data is in the fixtures.

Unsupported event types and fields are explicit per-rule diagnostics. A necessary
unavailable timeline sync stops that timeline and its attached triggers. Historical
names are never filled from a later entity snapshot. Party roles require real entity
classJob observations. Missing query properties fail instead of returning fabricated
zeros. Old recordings or hosts with unavailable player identity/combat fields can
therefore prevent complete P1N activation; no inferred combat or identity fallback is
used here.

The registration snapshot retains callback objects and closures, while matching
parameters are copied at module load. Configure rules by stable set/id. Text is
rendered as text, and all views share one Worker and one audio output path. Enable
only one Raidboss plugin. Audio is optional; text stays visible without it.

In the host's professional TTS settings, Info uses the plugin's default channel and retains its voice and priority.
Alert and Alarm have their own channels. Speech uses the level set for the rule, or the highest level that
produced text on that invocation. Speech-only rules default to Info.

Community source packages can be built with the [repository tool](../raidboss-tools/README.md). Its synthetic acceptance does not replace real community-file or P1N validation.

CombatantMemory is projected from observed entity differences. Repeated NPC generation
uses the ordered `npcSpawn` event rather than snapshot differences. Legacy text-only
conditions require structured replacements and do not silently fall back to log matching.
