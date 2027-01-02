# 0005: Trust a server's own certificate through the Android settings

- Status: proposed (the owner accepts or rejects)
- Date: 2027-01-02
- Issue: #434 (story #432; HTTP half #433; history in decision 9 of #331)

## Question

A self-hosted server may have a certificate that Android does not trust: one
signed by a private CA, or a self-signed one. v0.4.1 handles it in the app: a
trust dialog, a list of trusted and ignored certificates, and import of a file
(`docs/parity/certificates.md`). Does v1.0.0 need that page, or are the Android
settings enough?

## Proposed decision

**Drop the `certificates` feature.** v1.0.0 trusts what the platform verifier
trusts: the system CAs and the CAs the user installed in the Android settings.
There is no certificates page, no trust dialog and no trust list in the app.

Both HTTP and MQTT over TLS in the Rust core already work this way. Both use
`rustls-platform-verifier` 0.7.1, which reads the CA store of the device
(`AndroidCAStore`). The network security config does not decide this (#433).

## What a user with their own certificate does

1. Copy the **public** certificate to the phone: the CA's certificate for a
   private CA, the server's own certificate for a self-signed server. A DER file
   with the extension `.crt` was used. Never copy a private key.
2. Open **Settings > Security & privacy > More security & privacy > Encryption &
   credentials > Install a certificate > CA certificate**.
3. Tap **Install anyway** on the warning "Your data won't be private". Enter the
   screen lock if asked.
4. Choose the file (menu > **Downloads** if it is not listed).
5. Close Gatuno from the recent apps, open it again and connect.

To remove it: **Encryption & credentials > Trusted credentials > User**, tap the
certificate, **Uninstall**, **OK**, then restart Gatuno.

The labels are those of the Google emulator images of Android 14 and 17. Other
vendors may differ.

The certificate must meet these conditions (#433):

- the address the user types is in its `subjectAltName` (the common name is not
  read);
- a self-signed certificate has `basicConstraints` `CA:TRUE`, or Android does not
  install it;
- the server sends its intermediate certificates;
- it is not expired.

## Evidence

The HTTP half is recorded on #433. The MQTT half ran on 2027-01-02, on `main` at
313ed663, debug build, x86_64 emulators at API 34 (Android 14, minSdk) and API
37.2 (Android 17). Test servers on the host, reached as `10.0.2.2`: HTTPS
servers and one mosquitto 2.1.4 with a TLS listener per certificate, all with
throwaway certificates. The attempts went through the app's own `http` client and
`realtime` (`connect_once`), called by a temporary probe that is not merged,
because the app does not start live sync yet (#549). The sign-in was a made-up
token and the broker accepted any credentials: only TLS trust was tested.

Results were the same at both levels, and HTTPS and MQTT always agreed:

| State | Private CA server | Self-signed server (`CA:TRUE`) | Certificate for another host |
| --- | --- | --- | --- |
| No user CA | refused | refused | refused |
| Private CA installed, app restarted | works | refused | refused |
| Both installed, app restarted | works | works | refused |
| Installed, same process had already refused a server | still refused | not run | still refused |
| Installed into a running app that had made no TLS connection | works | works | refused |
| Removed, same process | still works | still works | not run |
| Removed, app restarted | refused | refused | not run |

"Refused" is the typed TLS error over HTTP and `TlsFailed` over MQTT. With an
`https` server address, first set-up failed with the TLS error without the CA and
succeeded with it, and MQTT then connected.

So a CA installed or removed while the app runs counts reliably only after a
restart. The welcome screen already says so (#922); #924 is about making the
restart unnecessary.

Not covered: physical devices, vendor settings apps, a work profile or managed
device, and API 35 and 36.

## Why

- The Android way works for HTTP and MQTT at both levels, with no code.
- The feature would make the app keep its own trust decisions: a `trust`
  capability shared by `http`, `images` and `realtime`, PEM import, the frames,
  and negative tests. A mistake there accepts a wrong server.
- A user who runs a private CA usually has to install it for the browser anyway.

## What is lost

- **Updating from v0.4.1.** Certificates trusted inside the app are not carried
  over. The user installs the CA in Android.
- **Certificates that are not CAs.** v0.4.1 accepts any certificate the user
  confirms, by fingerprint. Android does not install a self-signed certificate
  without `CA:TRUE`, so that server needs a new certificate.
- **Ease.** One tap in a dialog becomes the five steps above, plus a restart.
- **Scope.** A user CA counts for every host the app connects to, not only for
  the Gatuno server.
- **Warnings.** Android shows that a third party may be able to monitor the
  network.

## Alternative: keep the feature

Worth it only if self-hosted users with a certificate that Android cannot
install, or without the willingness to install a CA, must be served by v1.0.0.
It is narrower (one server) and needs no restart. The tasks are those #434 lists
under "If kept".

## If accepted

#434 then files under #432 the tasks it lists under "If dropped": record the
parity break and waive the `CERT` rows, `SET-C13` and `SET-R6` (`CERT-G2`
becomes `confirmed`), remove the `certificates` crate and Kotlin module, and set
the final TLS error text of the welcome screen. It also states the outcome in
`docs/architecture/README.md` ("Live sync and the broker" and the crate table).
#496 takes the steps above for the release notes.
