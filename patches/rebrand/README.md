# Rebrand profiles

`spacebar.json` is the editable source of truth for the Spacebar rebrand: every
route/domain, the host rewrite table, the path-aware asset rules, and the
branding subprofile.

Two consumers read it:

- `crates/dc-proto/build.rs` — endpoint constants. Copy it into the checkout
  first with `scripts/sync-profile.ps1`.
- `tools/rebrand.py` — the host/branding sweep (`scan`, `apply`, `check`).

Workflow:

1. Edit `patches/rebrand/spacebar.json` here.
2. `pwsh -File scripts/sync-profile.ps1 -Repo ..\gravecord`
3. `python tools/rebrand.py scan --profile profiles/spacebar.json`
4. `python tools/rebrand.py apply --profile profiles/spacebar.json --write`
5. Rebuild, then regenerate `patches/gravecord-fork.patch` from the fork tree.

`gravecord-fork.patch` carries a copy of the profile, so an edit here only takes
effect in a build after the sync and a patch regeneration.

## Shape

| key | purpose |
|---|---|
| `domains` | api/gateway/cdn/media/assets/invites/templates/status/rpc/voice/updates |
| `hosts` | upstream host → instance host, used for bare host literals |
| `rewrite` | ordered path rules; asset paths the instance does not mirror map to themselves |
| `branding` | product names used for user-visible strings |
| `sweep` | roots, include/exclude globs, branding file allowlist |
