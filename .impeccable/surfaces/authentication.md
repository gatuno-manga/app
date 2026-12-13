# Surface: Auth

Anchors a single app surface for `/impeccable critique` and related commands. Facts come from the Gatuno Figma file (page "04 · Telas Mobile (App)", file key `QlUrvomONqwfefHCwTg0Hh`) and the repo; frames were drawn in issue #52 from the existing mobile frames, using only existing components and tokens (Dark theme only). Token keys refer to `.impeccable/design.json`.

## Route
- Figma: /auth/login, /auth/register (mobile section `859:37`, "Autenticação — login, cadastro")
- Code: `/auth/signin`, `/auth/signup` (module `authentication`, rows `AUTH-*`); `/welcome` (API URL setup) has its own surface file, `welcome.md`

## Figma frames
- `954:2559` /auth/signin — mobile
- `954:2602` /auth/signin — mobile · erro (validation messages)
- `954:2641` /auth/signin — mobile · carregando (disabled action with loader)
- `954:2688` /auth/signup — mobile

## Figma components used
- `Core/Atom/Marca/Logo`
- `App/Atom/Campo/Texto` (new local component, `951:869`; State=Default / Focus / Error) → `AppTextField`
- `Core/Atom/Botão` (Primary, Text) → `AppButton`
- `Core/Atom/Ícone/loader` → loading action

## Code
Kotlin module `android-native/features/authentication` (its Rust crate, when it has one, is `crates/features/authentication`). The behaviour to match is `docs/parity/authentication.md` (rows `AUTH-*`); the frames above are the visual source of truth. Shared atoms and molecules come from `android-native/design-system` (once #586 lands).


## Tokens used
- `color/app-background`
- `color/text`
- `color/text-secondary`
- `color/text-muted`
- `color/primary`
- `color/on-primary`
- `color/border`
- `color/danger`
- `color/app-background-3`
- `Título/1`
- `Corpo/Pequeno`
- `Corpo/Padrão`
- `Interface/Rótulo`
- `Interface/Legenda`
- `Interface/Botão`
- `radius/md`
- `color/overlay`
- `color/context-menu-bg`
- `Título/2`
- `Título/3`
- `Corpo/Grande`
- `radius/sm`

## States in Figma
- Hints: sign-in password shows "Informe a senha da sua conta."; sign-up shows the full rule. The loading frame dims the action but leaves fields looking active.
- Default, error and loading for sign-in; default for sign-up. The `Focus` field state exists in the component but no frame shows it.
- Titles, labels, button text and error messages follow the Portuguese string resources of the module (the v0.4.1 keys were `authSignInTitle`, `authEmailLabel`, `authPasswordError`, and so on). Helper hints ("Use o email da sua conta.", "Informe a senha da sua conta.", the sign-up rule hint) and the subtitle are placeholder copy with no l10n key.

## Accessibility
- The v0.4.1 app supports password-manager autofill and a 'go back' action that pops the route, falling back to `/home`; preserve both when implementing. `/home` is also the post-login destination unless a redirect URL is set.
- Sign-up password rules: 8+ characters, uppercase, digit, symbol. Sign-in only checks that the password is not empty (`authPasswordError`).
- Error text uses `color/danger` (about 4.9:1 on `color/app-background`) and also a red field border and message copy, so color is not the only cue.
- `color/on-primary` on `color/primary` is about 2.5:1 (see `on-primary-dark` in DESIGN.md); it affects the ENTRAR and CRIAR CONTA buttons.
- Placeholder and helper text (`color/text-muted`, 12 dp) is about 4.4:1, just below the AA 4.5:1 minimum for normal text. In sign-up the helper line is the only place the password rule is stated.
- Field outline (`color/border`, translucent) is about 1.3:1 against the background, below the 3:1 guideline for input boundaries; it is a shared token and `App/Atom/Campo/Texto` inherits it.

## Tablet frames (issue #171)

Page "05 · Telas Tablet (App)" (`1100:8297`), window size classes in DESIGN.md (Layout).

- Sign in: `1109:10267` medium, `1109:10308` expanded. Sign up: `1109:10345` medium, `1109:10387` expanded.
- Layout: no rail (auth hides the shell); a centered form 480 dp wide at most with left-aligned title and subtitle; fields and buttons fill the form width.
- Components: `Core/Atom/Marca/Logo`, `App/Atom/Campo/Texto`, `Core/Atom/Botão` (Primary and Text).
- Not drawn: the error and loading states (they follow the phone frames inside the same 480 dp form).

## Gaps (Figma vs code)
- The Figma section title names the routes /auth/login and /auth/register; v0.4.1 used `/auth/signin` and `/auth/signup`. The new frames are named after the code routes.
- `/welcome` (API URL setup) has no frame; tracked in a follow-up issue.
- Sign-up validation errors (the password rules above) and server errors are not drawn; no web frame exists (web section `859:27` is empty).
- Neither Figma nor v0.4.1 has a show/hide control on the password field .
- Autofill hints and the go-back action (pop, falling back to `/home`, for guest use) are not visible in Figma; the frames have no guest back affordance.

## System bars (issue #232)

Rules in DESIGN.md (Layout, "System bars, edge to edge and immersive reading"). Sign in, sign up and MFA frames carry the status bar and gesture bar overlays; their content starts 24 dp lower, below the status bar, and no hero draws under it.

## Folded surface: MFA

Anchors a single app surface for `/impeccable critique` and related commands. Facts come from the Gatuno Figma file (page "04 · Telas Mobile (App)", file key `QlUrvomONqwfefHCwTg0Hh`) and the repo; frames were drawn in issue #128 from existing components and tokens (Dark theme only). Token keys refer to `.impeccable/design.json`.

### MFA: Route
- Figma: `/auth/mfa` (section `1052:38039`, "Autenticação — MFA") and `/settings/mfa` (section `1052:39164`, "Configurações — MFA"); both sections sit next to their parents since #266 (`/auth/mfa` after Autenticação, `/settings/mfa` after Configurações).
- Code: `/auth/mfa` (module `authentication`, reached after sign-in when the account has two-factor on) and `/settings/mfa` (module `settings`).

### MFA: Figma frames
- Layout (#266): on `/auth/mfa` and on the first three `/settings/mfa` states (carregando, erro ao carregar, desativada) the top bar stays and the content block is vertically centered in the remaining area, 24 dp side padding, 342 dp wide.
- `1052:38040` /auth/mfa — mobile (description, code field, Verificar)
- `1052:38063` /auth/mfa — mobile · erro (invalid code message under the field)
- `1052:38085` /auth/mfa — mobile · carregando (button with loader)
- `1052:39165` /settings/mfa — mobile · carregando (`MfaPhase.loading`)
- `1052:39176` /settings/mfa — mobile · erro ao carregar (`MfaPhase.loadFailed`, retry)
- `1052:39191` /settings/mfa — mobile · desativada (`MfaPhase.status`, off)
- `1052:39206` /settings/mfa — mobile · ativada (`MfaPhase.status`, on: backup codes left, Reconfigurar, Desativar)
- `1052:39231` /settings/mfa — mobile · configuração (`MfaPhase.setup`: secret, copy/open buttons, code field)
- `1052:39273` /settings/mfa — mobile · códigos de backup (`MfaPhase.backupCodes`, box unchecked, Concluir dimmed)
- `1052:39313` /settings/mfa — mobile · códigos de backup · confirmado (box checked, Concluir enabled)
- `1052:39354` /settings/mfa — mobile · confirmar desativação (code dialog over the "ativada" frame)
- `1052:39411` /settings/mfa — mobile · confirmar reconfiguração (warning dialog over the "ativada" frame)

### MFA: Figma components used
- `App/Atom/Campo/Texto` (`951:869`) → `AppTextField`
- `Core/Atom/Botão` Primary, Outline, Text (set `895:204`, Outline `895:194`) → `AppButton`; Outline stands for the raw `OutlinedButton` the screen uses today and `AppOutlinedButton` (#101, not yet used here)
- `App/Atom/Caixa de seleção` (new in #128, `1052:37844`) → Material `CheckboxListTile` (backup-codes confirmation)
- `App/Atom/Indicador de carregamento` (`1048:1829`, Size=Default) → `AppLoadingIndicator`; the settings loading phase builds a raw `CircularProgressIndicator` today (see Gaps)
- `App/Organism/Diálogo/Confirmação` (`1010:1327`, Variant=Default for reconfigure, Destructive for disable) → the two `AlertDialog`s of the settings screen
- Every `/settings/mfa` frame draws `App/Organism/Shell/Barra superior` Type=Stacked (left-aligned "Autenticação em dois fatores", no actions) and `App/Organism/Shell/Barra inferior` Items=3 with Início selected, redrawn in #260 (code in #251 and #172; the frames carried a copy of the `/settings/download` inline `app-bar` before). The content area is 700 dp. The two backup-codes frames (`1052:39273`, `1052:39313`) have no back button, as `automaticallyImplyLeading: false` does: their bar is `App/Organism/Shell/Barra superior` Type=Stacked with Show back = No (#265; the earlier detached copy is gone). The dialog frames (`1052:39354`, `1052:39411`) keep their scrim over both bars.

### MFA: Code
Kotlin module `android-native/features/authentication` (its Rust crate, when it has one, is `crates/features/authentication`). The behaviour to match is `docs/parity/authentication.md` (rows `AUTH-*`); the frames above are the visual source of truth. Shared atoms and molecules come from `android-native/design-system` (once #586 lands).


### MFA: States in Figma
- Challenge: default, invalid code, loading. The other errors (`tooManyAttempts`, `network`, `unknown`) use the same message slot with their `mfaError*` text; `challengeExpired` is a snackbar plus a redirect to `/auth/signin` and has no frame. The empty-field validation message (`mfaCodeRequired`) is not drawn either.
- Settings: every `MfaPhase` (loading, load failed, status off/on, setup, backup codes) plus the disable and reconfigure dialogs. The status and setup phases with an error (a failed enable, reconfigure or disable shows the message under the status; a failed confirmation shows it under the code field) and the busy button states are not drawn.
- Copy follows the Portuguese string resources. The secret, backup codes and the "7 códigos de backup restantes" count are sample data.
- The disabled "Concluir" is drawn at 40% opacity, the same approximation as other disabled buttons; Figma has no disabled button treatment.
- The Desativar dialog is `App/Organism/Diálogo/Confirmação` Variant=Destructive with Show field = Yes (#265), an `App/Atom/Campo/Texto` between message and actions (the earlier detached copy is gone).

### MFA: Accessibility
- The error text is `color/danger` on `color/app-background`: 4.9:1 Dark, 5.0:1 True-dark, 4.8:1 Slate, 4.5:1 Dracula, 3.5:1 Light. It must be a live region (`semantics { liveRegion }`), so TalkBack announces it; the message wording also carries the cue, not only the color.
- Disable action label (`color/danger`, outlined button and dialog action): same pairs as above.
- Unchecked checkbox outline (`color/text-secondary`, 2 dp) against the background: 5.0:1 Dark, 7.1:1 Slate, 4.2:1 Light, 3.6:1 True-dark, 3.0:1 Dracula; all meet the 3:1 non-text guideline, Dracula barely. The checked box is `color/primary` with a `color/on-primary` mark (2.5:1, see `figma-contrast`).
- The code field has the one-time-code autofill hint and autofocus on the challenge and on the disable dialog; the setup field accepts digits only. Back is blocked while backup codes are shown (a back handler), with a snackbar telling the person to save them first.
- Secret and backup codes are selectable text, so they can be copied by long press; two outlined buttons copy or share them.

### MFA: Tablet frames (issue #171)

Page "05 · Telas Tablet (App)" (`1100:8297`), window size classes in DESIGN.md (Layout).

- Not drawn. On expanded, `/settings/mfa` opens in the settings detail pane (see surface `settings`, 720 dp content at most); on medium it is pushed. `/auth/mfa` follows the 480 dp form rule of the auth surface.

### MFA: Gaps (Figma vs code)
- The challenge and setup code fields have a leading shield icon; `App/Atom/Campo/Texto` has no icon slot, so the frames omit it (the disable dialog field has no icon either).
- Outlined buttons carry icons (`copy`, `open_in_new`, `share`); the `Core/Atom/Botão` Outline instances here show the component's default icon because Figma has no icon swap on it.
- The secret and the backup codes are `titleMedium` in a monospace family; Figma has no monospace text style, so the frames use `Título/3`. The status heading is also `titleMedium`, a role Figma does not define (`fallback-text-roles`), drawn as `Título/3`.
- No web (1440 dp) frames, and no Light, True-dark, Dracula or Slate frames: those themes are a mode switch of the same frames.
