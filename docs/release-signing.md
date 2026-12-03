# Release signing

How the Android release keystore is stored, backed up and rotated. This covers
v1.x only. v0.x builds keep the signing they have today (the CI build signs with
a throwaway key, so no v0.x build upgrades another in place) and the release
workflow does not check any secret for them.

Never commit the keystore, its passwords or a base64 copy of it, and never paste
them into an issue, a pull request or a log.

## Environments and secrets

Two GitHub environments hold the same four secrets, each with its own keystore:

| Environment | Used for |
| --- | --- |
| `production` | Plain `vMAJOR.MINOR.PATCH` tags with major 1 or higher |
| `staging` | `v1.x.y-rc.N` prerelease tags |

Staging builds use a different package name from production, so an rc install
sits beside the production app and never upgrades it in place. That is why the
two environments can hold different keys.

| Secret | Content |
| --- | --- |
| `ANDROID_KEYSTORE_BASE64` | The keystore file, base64 encoded on one line |
| `ANDROID_KEYSTORE_PASSWORD` | The keystore password |
| `ANDROID_KEY_ALIAS` | The key alias |
| `ANDROID_KEY_PASSWORD` | The key password |

Restrict the `production` environment to protected tags and require a reviewer
before a job reads it.

`release.yml` runs a temporary guard for these tags: the guard job runs in the
environment that matches the tag (`-rc` selects `staging`, otherwise
`production`) and fails when any of the four secrets is empty. The `staging`
branch only takes effect once rc tags pass the tag format check (#497). Task
#493 replaces the guard with the signed v1 build job.

## Create a keystore

Run this on a trusted machine, once per environment, with a different password
for each:

```sh
keytool -genkeypair -v -keystore gatuno-production.jks -storetype PKCS12 \
  -alias gatuno -keyalg RSA -keysize 4096 -validity 9125
base64 -w0 gatuno-production.jks | gh secret set ANDROID_KEYSTORE_BASE64 --env production
```

The second command pipes the encoded keystore straight into the secret, so it
never lands in the terminal scrollback. Set the passwords and alias the same way
(`gh secret set <name> --env <environment>`, which prompts for the value) or in
the repository settings. Delete the `.jks` copy from the machine once the
backups below exist.

## Back up

GitHub secrets cannot be read back, so the secrets are not a backup. A lost
production key means no installed app can ever be updated: Android only accepts
an update signed by the same key.

- Keep at least two encrypted copies of each `.jks` file in different places
  (for example a password manager attachment and an offline drive).
- Keep the passwords and alias with the copies, not in the same file.
- Record the SHA-256 fingerprint (`keytool -list -v -keystore <file>`) in the
  password manager entry. It is public information and lets you check that a
  restored file is the right one.
- Test a restore after creating or rotating a key: decode the file, run
  `keytool -list`, and compare the fingerprint.

## Rotate

Rotate after a suspected leak, when the key nears its expiry, or when a person
with access leaves. Android refuses updates signed with a different key, so a
rotation of the `production` key means users must uninstall and lose local data,
unless the app adopts Play signing key rotation. Decide that first.

1. Create the new keystore and back it up as above.
2. Replace the four secrets in the environment.
3. Cut a release and check the APK signature with `apksigner verify
   --print-certs`; the fingerprint must be the new one.
4. Destroy the old keystore only after the last release signed with it is no
   longer supported. If the old key leaked, revoke it by retiring those
   releases and say so in the release notes.

The `staging` key has no installed-base constraint beyond testers, so it can be
rotated at any time.
