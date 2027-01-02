# 0005: Trust a server's own certificate through the Android settings

- Status: accepted, decided by the owner
- Date: 2027-01-02
- Issue: #434 (story #432; HTTP half #433; history in decision 9 of #331)

## Question

A self-hosted server may have a certificate that Android does not trust: one
signed by a private CA, or a self-signed one. v0.4.1 handles it in the app: a
trust dialog, a list of trusted and ignored certificates, and import of a file
(`docs/parity/certificates.md`). Does v1.0.0 need that page, or are the Android
settings enough?

## Decision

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
5. Go back to Gatuno, tap **Restart Gatuno** (**Reiniciar o Gatuno**) on the
   certificate error, and connect. Gatuno opens again where it was, with the
   typed server address. The welcome screen, a book requests page that failed to
   load and the unavailable two-factor page have the button (#924, #1035);
   anywhere else, close Gatuno from the recent apps and open it again.

To remove it: **Encryption & credentials > Trusted credentials > User**, tap the
certificate, **Uninstall**, **OK**, then close Gatuno from the recent apps and
open it again.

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

So a CA installed or removed while the app runs counts reliably only after a new
process. The error says to install the certificate and then restart Gatuno
(#922), and since #1035 (which closes #924) it has a button that ends the process
and opens the app again. Nothing restarts by itself. #1035 checked this on an API
35 emulator: the certificate was refused on the welcome screen, the CA was
installed, the same process still refused it, and after **Restart Gatuno** the
new process kept the address and connected.

Not covered: physical devices, vendor settings apps, a work profile or managed
device, the spike itself at API 35 and 36, and the restart button at other API
levels than 35.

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
- **Ease.** One tap in a dialog becomes the steps above, the restart included.
- **Scope.** A user CA counts for every host the app connects to, not only for
  the Gatuno server.
- **Warnings.** Android shows that a third party may be able to monitor the
  network.

## Rejected: keep the feature

It would serve self-hosted users whose certificate Android cannot install, or who
will not install a CA. It would be narrower (one server) and need no restart. The
owner did not take it: v1.0.0 has no certificates page.

## What follows from it

- The `CERT` rows, `SET-C13` and `SET-R6` are dropped and recorded as a parity
  break (`docs/parity/certificates.md`, "Parity break").
- The `certificates` crate, its FFI object, the Kotlin module, its route and its
  destination are removed.
- The certificate error of the welcome screen is final: it says to install the
  certificate in the Android settings and to restart Gatuno.
- The release notes carry the steps above (#496).
- The Figma frames of the page go to the archive (#1012).
