# Temporary patches — legacy 2FA for the rory instance

The rory instance still uses the legacy Spacebar MFA payload. The instance file
(`patches/rebrand/spacebar.json`) carries `"legacy": true`; both clients read it.

| patch | target | contents |
|---|---|---|
| `legacy-2fa-desktop.patch` | the gravecord checkout | instance flag, `dc_proto::pin::LEGACY`, `dc-auth` sends `{code, ticket}` first and retries the modern shape on a field error |
| `legacy-2fa-web.patch` | this mirror (`gravecord-web`) | `instance.json` fetch, legacy-first confirm, 6/8-box OTP entry |

Apply:

```text
git -C ..\gravecord apply patches/temp/legacy-2fa-desktop.patch
git apply patches/temp/legacy-2fa-web.patch
```

Revert with `git apply -R` and the same paths. These are temporary: drop them
once the instance accepts the modern MFA payload (and set `"legacy": false` in
`patches/rebrand/spacebar.json`).
