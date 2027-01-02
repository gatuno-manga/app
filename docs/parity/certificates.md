# Certificates parity (v0.4.1)

Lets users trust or ignore the TLS certificate of a self-hosted server whose certificate the system does not accept (self-signed or private CA). Code lives in `lib/features/certificates/`, with the enforcement in `lib/core/network/` (`dio_client.dart`, `http_overrides.dart`, `interceptors/bad_certificate_interceptor.dart`) and the prompt in `lib/shared/components/organisms/certificate_trust_dialog.dart`. The baseline is tag v0.4.1.

## Parity break

v1.0.0 has no certificates feature: the owner decided it on 2027-01-02 (#434,
[ADR 0005](../decisions/0005-server-certificate-trust.md)). The app trusts the
system CAs and the CAs the user installed in the Android settings, for HTTP and
live sync alike, and shows no trust dialog and no certificates page. Certificates
trusted or ignored in v0.4.1 do not carry over, and a self-signed certificate
that Android does not install (no `CA:TRUE`) no longer works. The rows below
record what v0.4.1 did. None is a checkbox, so none is ticked or verified.

## Capabilities

- **CERT-C1** Dropped in v1 (#434, ADR 0005), do not tick: When a request fails the certificate check, a non-dismissible dialog names the host and offers Trust or Ignore, with an editable name (default the host). Source: `lib/shared/components/organisms/certificate_trust_dialog.dart:27`
- **CERT-C2** Dropped in v1 (#434, ADR 0005), do not tick: Trust stores the certificate and retries the failed request, which then succeeds without the user repeating it. Source: `lib/core/network/interceptors/bad_certificate_interceptor.dart:56`
- **CERT-C3** Dropped in v1 (#434, ADR 0005), do not tick: Ignore stores the certificate as ignored; later requests to it keep failing, and the dialog does not show again for that certificate (no pending entry is recorded for an ignored one). Source: `lib/features/certificates/domain/use_cases/certificates_service.dart:103`, `lib/core/network/dio_client.dart:48`
- **CERT-C4** Dropped in v1 (#434, ADR 0005), do not tick: Certificates are matched by SHA-256 fingerprint of the DER bytes, so a renewed certificate asks again. Source: `lib/features/certificates/domain/use_cases/certificates_service.dart:35`
- **CERT-C5** Dropped in v1 (#434, ADR 0005), do not tick: The list has a Trusted tab and an Ignored tab, each with an empty message; a row shows name, subject and the first 12 characters of the fingerprint. Source: `lib/features/certificates/presentation/views/certificates_screen.dart:75`, `lib/features/certificates/presentation/components/molecules/certificate_item_tile.dart:57`
- **CERT-C6** Dropped in v1 (#434, ADR 0005), do not tick: Add button asks for a name, then a file picker accepts `.pem`, `.crt` and `.cer`; the file becomes a trusted certificate. Source: `lib/features/certificates/presentation/view_models/certificates_view_model.dart:82`
- **CERT-C7** Dropped in v1 (#434, ADR 0005), do not tick: Adding fails with a typed snackbar message: invalid format, missing file, decoding failure, empty fingerprint, or unknown. Source: `lib/features/certificates/presentation/views/certificates_screen.dart:35`
- **CERT-C8** Dropped in v1 (#434, ADR 0005), do not tick: Delete asks for confirmation (red Delete button) and removes the certificate from either tab; the server then stops being trusted or ignored. Source: `lib/features/certificates/presentation/components/molecules/certificate_item_tile.dart:15`
- **CERT-C9** Dropped in v1 (#434, ADR 0005), do not tick: Trusted and ignored certificates persist across launches (secure storage) and are re-applied on start. Source: `lib/features/certificates/data/data_sources/certificates_local_data_source.dart`
- **CERT-C10** Dropped in v1 (decision #331 9), do not tick: v0.4.1 accepted a trusted certificate even when its hostname did not match the server host (fingerprint only); see CERT-G1. Source: `lib/core/network/dio_client.dart:41`
- **CERT-C11** Dropped in v1 (#434, ADR 0005), do not tick: Only one trust dialog shows at a time; concurrent bad-certificate errors pass through while it is open. Source: `lib/core/network/interceptors/bad_certificate_interceptor.dart:37`
- **CERT-C12** Dropped in v1 (#434, ADR 0005), do not tick: Limit: certificate trust applies to HTTP through the app's client only; images and API calls share it, but no other protocol is covered. Source: `lib/core/network/dio_client.dart:37`

## Routes and guards

- **CERT-R1** Dropped in v1 (#434, ADR 0005), do not tick: No routes. The page is the `settings/certificates` sub-route owned by settings (no guard); the trust dialog is shown over the root navigator from the Dio interceptor. Source: `lib/features/settings/settings_router.dart:99`

## Offline behaviour

- **CERT-O1** Dropped in v1 (#434, ADR 0005), do not tick: The certificate list, add, delete and the stored decisions work with the server unreachable (local storage only). Source: `lib/features/certificates/data/data_sources/certificates_local_data_source.dart`
- **CERT-O2** Dropped in v1 (#434, ADR 0005), do not tick: The trust dialog only appears when a request reaches a server with a bad certificate; an unreachable server gives the ordinary offline state instead. Source: `lib/core/network/interceptors/bad_certificate_interceptor.dart:22`
- **CERT-O3** Dropped in v1 (#434, ADR 0005), do not tick: If no navigator context exists when the error arrives, no dialog shows and the request fails. Source: `lib/core/network/interceptors/bad_certificate_interceptor.dart:45`

## Accessibility

- **CERT-A1** Dropped in v1 (#434, ADR 0005), do not tick: Certificate rows are list tiles whose name, subject and fingerprint text TalkBack reads with default ListTile semantics. Source: `lib/features/certificates/presentation/components/molecules/certificate_item_tile.dart:46`
- **CERT-A2** Dropped in v1 (#434, ADR 0005), do not tick: The trust dialog reads its title, message, name field and the Ignore and Trust buttons by their visible text. Source: `lib/shared/components/organisms/certificate_trust_dialog.dart:52`

## Known gaps

| ID | Gap | Source | v1 decision | Status | Reason |
|----|-----|--------|-------------|--------|--------|
| CERT-G1 | Decision: v1 drops accepting a server certificate whose hostname does not match. | issue #331 decision 9 | drop (decision #331 9) | done | Decision #331 9 already fixes this outcome. |
| CERT-G2 | Decision: whether the in-app certificates feature (trust, ignore, import) stays. | #434, [ADR 0005](../decisions/0005-server-certificate-trust.md) | drop (#434, ADR 0005) | done | The owner decided on 2027-01-02: v1.0.0 has no certificates feature. The platform verifier trusts system and user CAs over HTTP (#433) and MQTT (#434). |
| CERT-G3 | A manually added certificate shows "Manual: name" as subject and issuer instead of its real values. | `lib/features/certificates/domain/use_cases/certificates_service.dart:130` | drop (#434, ADR 0005) | done | Waived: no certificate is added in the app. |
| CERT-G4 | Corrupt stored certificates are silently treated as an empty list, losing the user's decisions without a message. | `lib/features/certificates/data/data_sources/certificates_local_data_source.dart:28` | drop (#434, ADR 0005) | done | Waived: the app stores no certificates. |
| CERT-G5 | The delete icon button and the add floating button have no tooltip or explicit semantic label, so TalkBack has no name for them. | `lib/features/certificates/presentation/components/molecules/certificate_item_tile.dart:69`, `lib/features/certificates/presentation/components/templates/certificates_template.dart:45` | drop (#434, ADR 0005) | done | Waived: there are no such buttons. |
