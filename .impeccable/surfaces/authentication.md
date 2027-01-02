# Surface: Auth

Anchors a single app surface for `/impeccable critique` and related commands. Facts come from the Gatuno Figma file (page "04 · Telas Mobile (App)", file key `QlUrvomONqwfefHCwTg0Hh`) and the repo; frames were drawn in issue #52 from the existing mobile frames, using only existing components and tokens (Dark theme only). Token keys refer to `.impeccable/design.json`.

## Route
- Figma: /auth/login, /auth/register (mobile section `859:37`, "Arquivo · Autenticação — login, cadastro → #405" on the archive page; current frames in "Autenticação · entrar e criar conta — /auth/signin, /auth/signup (#405)")
- Code: `/auth/signin`, `/auth/signup` (module `authentication`, rows `AUTH-*`); `/welcome` (API URL setup) has its own surface file, `welcome.md`

## Figma frames

Lines and sections marked archived are old drawings, moved in #1000 to the page "Arquivo · Telas do app antes da v1.0.0". Build from the newer frames.
- `954:2559` /auth/signin — mobile (archived)
- `954:2602` /auth/signin — mobile · erro (validation messages) (archived)
- `954:2641` /auth/signin — mobile · carregando (disabled action with loader) (archived)
- `954:2688` /auth/signup — mobile (archived)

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
- `color/on-primary` on `color/primary`, the ENTRAR and CRIAR CONTA buttons, is 4.8:1 or more in every theme since #968.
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

## Compose frames (issue #405)

Every state the Compose sign-in and sign-up screens (#407) show, in two sections named "Autenticação · entrar e criar conta — /auth/signin, /auth/signup (#405)". Rules and the error table are in DESIGN.md ("Sign-in and sign-up states (#405)"). Frames only: built from existing components, every fill, stroke and text style bound; no token or component was added or changed. These frames are the reference for #407; the frames listed under "Figma frames" and "Tablet frames (issue #171)" above are the older drawing and are kept. Layer names and the copy in the frames are Portuguese, like the rest of the file; the table under "Copy" has both languages.

Compact, page "04 · Telas Mobile (App)", section `1224:12762` (390×844):

- `/auth/signin`: `1224:12763` padrão, `1224:12860` teclado aberto (email focused), `1224:13026` enviando, `1224:13121` erro de campo (invalid email, empty password), `1224:13211` erro · credenciais inválidas, `1224:13307` erro · muitas tentativas, `1224:13399` offline, `1224:13491` erro · credenciais inválidas · teclado aberto (scrolled to the end, password focused)
- `/auth/signin` tema Light: `1224:13659` padrão, `1224:13745` erro · credenciais inválidas
- `/auth/signup`: `1224:13837` padrão, `1224:13935` teclado aberto (confirmation focused, scrolled to the end), `1224:14109` enviando, `1224:14210` erro de campo (password rule, confirmation does not match), `1224:14308` erro · dados recusados, `1224:14412` offline
- `/auth/signup` tema Light: `1224:14516` erro de campo
- `1224:14614` botões de envio · estados: Default, Loading and Disabled of "Entrar" and "Criar conta" (the screens never show Disabled)

Medium and expanded, page "05 · Telas Tablet (App)", section `1226:6978`:

- Medium (834×1194), `/auth/signin`: `1226:6979` padrão, `1226:7076` teclado aberto, `1226:7242` enviando, `1226:7337` erro de campo, `1226:7427` erro · credenciais inválidas, `1226:7523` offline, `1226:7615` tema Light · padrão
- Medium, `/auth/signup`: `1226:7701` padrão, `1226:7799` teclado aberto, `1226:7973` enviando, `1226:8074` erro de campo, `1226:8172` erro · dados recusados, `1226:8276` offline
- Expanded (1194×834), `/auth/signin`: `1226:8380` padrão, `1226:8466` teclado aberto, `1226:8628` enviando, `1226:8717` erro de campo, `1226:8803` erro · credenciais inválidas, `1226:8895` offline
- Expanded, `/auth/signup`: `1226:8987` padrão, `1226:9085` teclado aberto (scrolled to the end), `1226:9259` enviando, `1226:9360` erro de campo, `1226:9458` erro · dados recusados, `1226:9562` offline

### Layout
- `App/Organism/Shell/Barra superior` Type=Stacked under the status bar inset: the back arrow only, no title and no actions. It does not scroll.
- Below it, one column, 480 dp wide at most with `space/2xl` padding on every side, centred in the remaining area, scrollable. Order: logo (56 dp) and title, the fields, the form message when there is one, the submit button, the link to the other screen. Gaps: `space/lg` under the logo and between fields, `space/2xl` between the groups, `space/sm` between the button and the link.
- Keyboard open: the window is resized (`imePadding`), the column centres in the space above the keyboard and scrolls when it does not fit; the focused field is brought into view with the submit button. Sign-in fits (472 dp in 500 dp at compact); sign-up and sign-in with a form error scroll.
- No rail, no bottom bar. No subtitle: v0.4.1 showed none.

### Copy (string resources of the module)

| Key | English | Portuguese |
|---|---|---|
| `authentication_auth_sign_in_title` (exists) | Gatuno | Gatuno |
| `authentication_auth_sign_up_title` (exists) | Join Gatuno | Junte-se ao Gatuno |
| `authentication_auth_email_label`, `_password_label`, `_confirm_password_label` (exist) | Email, Password, Confirm Password | Email, Senha, Confirmar Senha |
| `authentication_auth_sign_in_button` (exists, **value changes**: was SIGN IN / ENTRAR) | Sign in | Entrar |
| `authentication_auth_create_account_button` (exists, **value changes**: was CREATE ACCOUNT / CRIAR CONTA) | Create account | Criar conta |
| `authentication_auth_do_not_have_account` (exists) | Don't have an account? Sign Up | Não tem uma conta? Cadastre-se |
| `authentication_auth_already_have_account` (exists) | Already have an account? Sign In | Já tem uma conta? Entrar |
| field errors: `authentication_auth_email_error`, `_email_invalid`, `_password_error`, `_password_too_short`, `_password_no_uppercase`, `_password_no_number`, `_password_no_symbol`, `_confirm_password_error`, `_passwords_do_not_match` (exist) | unchanged | unchanged |
| password rule, Help of the sign-up password field (new) | At least 8 characters, with an uppercase letter, a lowercase letter, a number and a symbol. (the frames leave out the lowercase letter, which the api requires: #406) | Pelo menos 8 caracteres, com letra maiúscula, letra minúscula, número e símbolo. |
| form error: invalid credentials (new) | Incorrect email or password. | Email ou senha incorretos. |
| form error: rate limited (new; the text of `authentication_mfa_error_too_many_attempts`) | Too many attempts. Wait a minute and try again. | Muitas tentativas. Aguarde um minuto e tente novamente. |
| form error: validation (new) | The server did not accept these details. Check the email and password and try again. | O servidor recusou estes dados. Confira o email e a senha e tente novamente. |
| form error: network (new; the text of `authentication_mfa_error_network`) | Could not reach the server. Check your connection. | Não foi possível acessar o servidor. Verifique sua conexão. |
| form error: unknown (new; the text of `authentication_mfa_error_unknown`) | Something went wrong. Please try again. | Algo deu errado. Tente novamente. |
| field error: no lowercase letter (new in #407, not drawn) | Password must contain at least one lowercase letter | A senha deve conter pelo menos uma letra minúscula |
| form errors of #407 with no frame | see the second table of "Sign-in and sign-up states (#405)" in DESIGN.md | |
| password toggle, accessible name (new, not drawn) | Show password / Hide password | Mostrar senha / Ocultar senha |
| back arrow, accessible name (new, not drawn) | Back | Voltar |

The frames draw the Portuguese column. At 342 dp the sign-up title takes two lines and the password rule two; at 432 dp both take one. The network and the validation messages take two lines at 342 dp.

### Components and tokens
- `App/Organism/Shell/Barra superior` (Type=Stacked, title empty, actions hidden), `Core/Atom/Marca/Logo` (56 dp), `App/Atom/Campo/Texto` (State=Empty, Filled, Focused, Error, Disabled; Show password toggle on the password fields), `Core/Atom/Botão` Primary (State=Default, Loading, Disabled) and Variant=Text Tone=Primary (the link), `Core/Atom/Ícone/alert-circle` and `cloud-off` (form message), `App/Atom/Barra de status`, `App/Atom/Barra de gestos`, and the keyboard stand-in of #401.
- Local frame, not a component: `mensagem do formulário · erro` (`color/danger-10` fill, `color/danger-40` outline, `radius/md`, `space/md` padding, `space/sm` gap, 20 dp icon in `color/danger`, text in `Corpo/Pequeno` `color/text`).
- Besides the tokens above: `color/danger-10`, `color/danger-40`, `color/secondary`, `color/hover`, `color/text-10`, `space/sm`, `space/md`, `space/lg`, `space/2xl`.

### Accessibility
- The form message is a live region and so is a field error (`AUTH-G5`); both are semantics with no visual mark. The message does not rely on colour: it has an icon and says what failed. Its text is `color/text` on the tinted box: 15.1:1 in Dark, 15.3:1 True-dark, 15.8:1 Slate, 11.9:1 Dracula and 10.0:1 Light; the icon in `color/danger` on the box is 4.7:1, 4.8:1, 4.4:1, 4.0:1 and 3.6:1 (non-text, 3:1). Computed from the variable values.
- The message and the label of a field error are `color/text`, behind an alert icon and inside a red border (#975); `color/danger` as text was 4.2:1 in Light.
- The link is `color/primary` on `color/app-background`: 8.0:1 Dark, 8.1:1 True-dark, 7.0:1 Slate, 5.9:1 Dracula, 4.3:1 Light (below 4.5:1 in Light, the `figma-contrast` case).
- Submitting: the disabled fields are the component at 38% opacity, below 3:1 by design; the button announces the busy state and keeps its name (`AUTH-A2`, `AUTH-G2`).
- Touch targets: the fields, both buttons and the back arrow are 48 dp. The password toggle is a 20 dp glyph in the component; in code its target is 48 dp.
- Autofill hints (`AUTH-C7`) and the keyboard actions (next, done submits) have no visual mark.

### Open
- The password toggle and the password rule shown before an error are additions to v0.4.1 (the intent of #235); #407 does not list them yet.
- The button labels change to sentence case, which changes two string values.
- Component gaps found while drawing are on #386 (see "Sign-in and sign-up states (#405)" in DESIGN.md).

## Folded surface: MFA

Anchors a single app surface for `/impeccable critique` and related commands. Facts come from the Gatuno Figma file (page "04 · Telas Mobile (App)", file key `QlUrvomONqwfefHCwTg0Hh`) and the repo; frames were drawn in issue #128 from existing components and tokens (Dark theme only). Token keys refer to `.impeccable/design.json`.

### MFA: Route
- Figma: `/auth/mfa` (section `1052:38039`, "Autenticação — MFA") and `/settings/mfa` (section `1052:39164`, "Configurações — MFA"); both sections sit next to their parents since #266 (`/auth/mfa` after Autenticação, `/settings/mfa` after Configurações).
- Code: `/auth/mfa` (module `authentication`, reached after sign-in when the account has two-factor on) and `/settings/mfa` (module `settings`).

### MFA: Figma frames
- Layout (#266): on `/auth/mfa` and on the first three `/settings/mfa` states (carregando, erro ao carregar, desativada) the top bar stays and the content block is vertically centered in the remaining area, 24 dp side padding, 342 dp wide.
- `1052:38040` /auth/mfa — mobile (description, code field, Verificar) (archived)
- `1052:38063` /auth/mfa — mobile · erro (invalid code message under the field) (archived)
- `1052:38085` /auth/mfa — mobile · carregando (button with loader) (archived)
- `1052:39165` /settings/mfa — mobile · carregando (`MfaPhase.loading`) (archived)
- `1052:39176` /settings/mfa — mobile · erro ao carregar (`MfaPhase.loadFailed`, retry) (archived)
- `1052:39191` /settings/mfa — mobile · desativada (`MfaPhase.status`, off) (archived)
- `1052:39206` /settings/mfa — mobile · ativada (`MfaPhase.status`, on: backup codes left, Reconfigurar, Desativar) (archived)
- `1052:39231` /settings/mfa — mobile · configuração (`MfaPhase.setup`: secret, copy/open buttons, code field) (archived)
- `1052:39273` /settings/mfa — mobile · códigos de backup (`MfaPhase.backupCodes`, box unchecked, Concluir dimmed) (archived)
- `1052:39313` /settings/mfa — mobile · códigos de backup · confirmado (box checked, Concluir enabled) (archived)
- `1052:39354` /settings/mfa — mobile · confirmar desativação (code dialog over the "ativada" frame) (archived)
- `1052:39411` /settings/mfa — mobile · confirmar reconfiguração (warning dialog over the "ativada" frame) (archived)

### MFA: Figma components used
- `App/Atom/Campo/Texto` (`951:869`) → `AppTextField`
- `Core/Atom/Botão` Primary, Outline, Text (set `895:204`, Outline `895:194`) → `AppButton`; Outline stands for the raw `OutlinedButton` the screen uses today and `AppOutlinedButton` (#101, not yet used here)
- `Core/Atom/Caixa de seleção` (new in #128, `1052:37844`) → Material `CheckboxListTile` (backup-codes confirmation)
- `App/Atom/Indicador de carregamento` (`1048:1829`, Size=Default) → `AppLoadingIndicator`; the settings loading phase builds a raw `CircularProgressIndicator` today (see Gaps)
- `Core/Organism/Diálogo/Confirmação` (`1010:1327`, Variant=Default for reconfigure, Destructive for disable) → the two `AlertDialog`s of the settings screen
- Every `/settings/mfa` frame draws `App/Organism/Shell/Barra superior` Type=Stacked (left-aligned "Autenticação em dois fatores", no actions) and `App/Organism/Shell/Barra inferior` Items=3 with Início selected, redrawn in #260 (code in #251 and #172; the frames carried a copy of the `/settings/download` inline `app-bar` before). The content area is 700 dp. The two backup-codes frames (`1052:39273`, `1052:39313`) have no back button, as `automaticallyImplyLeading: false` does: their bar is `App/Organism/Shell/Barra superior` Type=Stacked with Show back = No (#265; the earlier detached copy is gone). The dialog frames (`1052:39354`, `1052:39411`) keep their scrim over both bars.

### MFA: Code
Kotlin module `android-native/features/authentication` (its Rust crate, when it has one, is `crates/features/authentication`). The behaviour to match is `docs/parity/authentication.md` (rows `AUTH-*`); the frames above are the visual source of truth. Shared atoms and molecules come from `android-native/design-system` (once #586 lands).


### MFA: States in Figma
- Challenge: default, invalid code, loading. The other errors (`tooManyAttempts`, `network`, `unknown`) use the same message slot with their `mfaError*` text; `challengeExpired` is a snackbar plus a redirect to `/auth/signin` and has no frame. The empty-field validation message (`mfaCodeRequired`) is not drawn either.
- Settings: every `MfaPhase` (loading, load failed, status off/on, setup, backup codes) plus the disable and reconfigure dialogs. The status and setup phases with an error (a failed enable, reconfigure or disable shows the message under the status; a failed confirmation shows it under the code field) and the busy button states are not drawn.
- Copy follows the Portuguese string resources. The secret, backup codes and the "7 códigos de backup restantes" count are sample data.
- The disabled "Concluir" is drawn at 40% opacity, the same approximation as other disabled buttons; Figma has no disabled button treatment.
- The Desativar dialog is `Core/Organism/Diálogo/Confirmação` Variant=Destructive with Show field = Yes (#265), an `App/Atom/Campo/Texto` between message and actions (the earlier detached copy is gone).

### MFA: Accessibility
- The error text is `color/danger` on `color/app-background`: 4.9:1 Dark, 5.0:1 True-dark, 4.8:1 Slate, 4.5:1 Dracula, 3.5:1 Light. It must be a live region (`semantics { liveRegion }`), so TalkBack announces it; the message wording also carries the cue, not only the color.
- Disable action label (`color/danger`, outlined button and dialog action): same pairs as above.
- Unchecked checkbox outline (`color/text-secondary`, 2 dp) against the background: 5.0:1 Dark, 7.1:1 Slate, 4.2:1 Light, 3.6:1 True-dark, 3.0:1 Dracula; all meet the 3:1 non-text guideline, Dracula barely. The checked box is `color/primary` with a `color/on-primary` mark (4.8:1 or more in every theme since #968).
- The code field has the one-time-code autofill hint and autofocus on the challenge and on the disable dialog; the setup field accepts digits only. Back is blocked while backup codes are shown (a back handler), with a snackbar telling the person to save them first.
- Secret and backup codes are selectable text, so they can be copied by long press; two outlined buttons copy or share them.

### MFA: Tablet frames (issue #171)

Page "05 · Telas Tablet (App)" (`1100:8297`), window size classes in DESIGN.md (Layout).

- Not drawn. On expanded, `/settings/mfa` opens in the settings detail pane (see surface `settings`, 720 dp content at most); on medium it is pushed. `/auth/mfa` follows the 480 dp form rule of the auth surface. Drawn since #410: see "MFA: Compose frames (issue #410)" below.

### MFA: Gaps (Figma vs code)
- The challenge and setup code fields have a leading shield icon; `App/Atom/Campo/Texto` has no icon slot, so the frames omit it (the disable dialog field has no icon either).
- Outlined buttons carry icons (`copy`, `open_in_new`, `share`); the `Core/Atom/Botão` Outline instances here show the component's default icon because Figma has no icon swap on it.
- The secret and the backup codes are `titleMedium` in a monospace family; Figma has no monospace text style, so the frames use `Título/3`. The status heading is also `titleMedium`, a role Figma does not define (`fallback-text-roles`), drawn as `Título/3`.
- No web (1440 dp) frames, and no Light, True-dark, Dracula or Slate frames: those themes are a mode switch of the same frames.

### MFA: Compose frames (issue #410)

Every state the Compose challenge screen and MFA settings page (#412) show, plus the sign-in frame with the expired-challenge SnackBar, in two sections named "Autenticação · MFA — /auth/mfa, /settings/mfa (#410)". Rules and the error table are in DESIGN.md ("MFA states (#410)"). Frames only: built from existing components, every fill, stroke and text style bound; no token or component was added or changed. These frames are the reference for #412; the frames listed under "MFA: Figma frames" above are the older drawing and are kept. Layer names and the copy in the frames are Portuguese; the table under "Copy" has both languages. Both screens are in the `authentication` module (#412).

Compact, page "04 · Telas Mobile (App)", section `1344:13693` (390×844):

- `/auth/mfa`: `1344:13695` padrão (teclado aberto, the field focused and empty), `1344:13819` código digitado, `1344:13939` código de backup, `1344:14059` teclado fechado, `1344:14111` verificando, `1344:14168` erro · código inválido (keyboard open), `1344:14290` erro · campo vazio, `1344:14410` erro · muitas tentativas, `1344:14466` offline
- `/auth/mfa` tema Light: `1344:14522` padrão (teclado aberto), `1344:14651` erro · código inválido
- `/auth/signin` with the expired-challenge SnackBar (`AUTH-C10`): `1344:14780`, tema Light `1344:14845`
- `/settings/mfa`, loading and load failures: `1346:14105` carregando, `1346:14173` erro ao carregar, `1346:14256` offline, `1346:14346` offline · tentando de novo
- `/settings/mfa`, off: `1346:14442` desativada, `1346:14514` ativando, `1346:14589` offline (enable failed)
- `/settings/mfa`, set-up: `1346:14667` configuração, `1346:14775` teclado aberto (scrolled to the end), `1346:14953` confirmando, `1346:15066` erro · código inválido, `1346:15174` offline, `1346:15288` segredo copiado (SnackBar), `1346:15398` sem aplicativo autenticador (SnackBar)
- `/settings/mfa`, backup codes: `1346:15508` códigos de backup (box unchecked, Concluir disabled), `1346:15615` confirmado, `1346:15721` tentativa de sair (SnackBar)
- `/settings/mfa`, on: `1346:15830` ativada, `1346:15910` confirmar reconfiguração, `1346:16000` confirmar desativação (keyboard open), `1346:16167` desativando, `1346:16253` erro · código inválido
- `/settings/mfa` tema Light: `1346:16337` configuração, `1346:16452` códigos de backup

Medium and expanded, page "05 · Telas Tablet (App)", section `1349:8327`:

- Medium (834×1194), `/auth/mfa`: `1349:8330` padrão (teclado aberto), `1349:8454` verificando, `1349:8511` erro · código inválido, `1349:8633` offline; `/auth/signin` with the SnackBar: `1349:8691`
- Medium, `/settings/mfa`: `1349:8756` carregando, `1349:8855` erro ao carregar, `1349:8967` offline, `1349:9088` desativada, `1349:9191` configuração, `1349:9332` códigos de backup, `1349:9470` confirmado, `1349:9607` ativada
- Expanded (1194×834), `/auth/mfa`: `1349:9718` padrão (teclado aberto), `1349:9838` verificando, `1349:9891` erro · código inválido, `1349:10011` offline; `/auth/signin` with the SnackBar: `1349:10067`
- Expanded, `/settings/mfa` in the detail pane: `1349:10132` carregando, `1349:10248` erro ao carregar, `1349:10374` offline, `1349:10504` desativada, `1349:10627` configuração, `1349:10784` códigos de backup, `1349:10940` confirmado, `1349:11097` ativada
- Not drawn on tablets: the dialogs, the page's SnackBars, the busy states and the action failures; they follow the compact frames inside the same column.

#### Layout
- Challenge: the sign-in layout of #405 (top bar with the back arrow only, one column of 480 dp at most, centred), with a title, a description, one field and one button. The keyboard is open from the start because the field takes focus.
- Settings page: a shell sub-page. One column of 432 dp at most, start-aligned at the top of the page (compact), of the detail card (medium) or of the detail pane under its heading (expanded). Loading and the load failures are centred.
- Buttons and the field fill the column. The secret and the backup codes sit in a bordered box in `Código/Mono`.

#### Copy (string resources)

The challenge strings exist in the module (`authentication_mfa_*`). The settings-page strings are the v0.4.1 keys (`mfaStatusEnabled`, `mfaSetupInstructions`, and so on), which #412 adds to the module with the same text. No new copy.

| Key (v0.4.1 name) | English | Portuguese |
|---|---|---|
| `mfaChallengeTitle`, `mfaChallengeDescription` | Verify it's you; Enter the 6-digit code from your authenticator app, or a backup code. | Confirme que é você; Informe o código de 6 dígitos do seu aplicativo autenticador ou um código de backup. |
| `mfaCodeLabel`, `mfaVerifyButton` | Authentication code; Verify | Código de autenticação; Verificar |
| `mfaCodeRequired`, `mfaErrorInvalidCode` | Enter your authentication code; That code is not valid. Try again. | Informe seu código de autenticação; Código inválido. Tente novamente. |
| `mfaErrorTooManyAttempts`, `mfaErrorNetwork`, `mfaErrorUnknown` | as in the sign-in table above | as in the sign-in table above |
| `mfaErrorChallengeExpired` (SnackBar on sign-in) | Verification expired. Please sign in again. | A verificação expirou. Entre novamente. |
| `mfaTitle` | Two-factor authentication | Autenticação em dois fatores |
| `mfaStatusEnabled`, `mfaStatusDisabled` | Two-factor authentication is on / is off | A autenticação em dois fatores está ativada / está desativada |
| `mfaBackupCodesRemaining` | 7 backup codes left | 7 códigos de backup restantes |
| `mfaEnableButton`, `mfaReconfigureButton`, `mfaDisableButton` | Enable, Reconfigure, Disable | Ativar, Reconfigurar, Desativar |
| `mfaSetupInstructions` | Add this secret to your authenticator app (or password manager), then enter the 6-digit code it shows. | Adicione este segredo ao seu aplicativo autenticador (ou gerenciador de senhas) e informe o código de 6 dígitos exibido. |
| `mfaOpenAuthenticator`, `mfaCopySecret`, `mfaConfirmButton`, `commonCancel` | Open in authenticator app, Copy secret, Confirm, Cancel | Abrir no aplicativo autenticador, Copiar segredo, Confirmar, Cancelar |
| `mfaBackupCodesTitle`, `mfaBackupCodesWarning` | Save your backup codes; Each code works once if you lose access to your authenticator. They will not be shown again. | Guarde seus códigos de backup; Cada código funciona uma vez caso você perca o acesso ao autenticador. Eles não serão exibidos novamente. |
| `mfaShareCodes`, `mfaCopyCodes`, `mfaSavedConfirm`, `mfaDoneButton` | Save or share, Copy all, I saved these codes, Done | Salvar ou compartilhar, Copiar todos, Eu guardei estes códigos, Concluir |
| `mfaCopied`, `mfaNoAuthenticatorApp`, `mfaSaveCodesFirst` (SnackBars) | Copied; Could not open an authenticator app. Copy the secret and add it manually.; Save your backup codes before leaving this screen. | Copiado; Não foi possível abrir um aplicativo autenticador. Copie o segredo e adicione manualmente.; Guarde seus códigos de backup antes de sair desta tela. |
| `mfaReconfigureTitle`, `mfaReconfigureWarning`, `mfaDisableTitle`, `mfaDisableDescription` (dialogs) | unchanged, and the reconfigure warning adds (#412): Two-factor authentication stays off until you confirm a code from the new set-up. | unchanged, e o aviso acrescenta (#412): A autenticação em dois fatores fica desativada até você confirmar um código da nova configuração. |
| load failed, `App/Molecule/Vista de erro` and `Vista offline` | Something went wrong. Please try again. / You are offline; Could not reach the server. Check your connection.; Try again | Algo deu errado. Tente novamente. / Você está offline; Não foi possível acessar o servidor. Verifique sua conexão.; Tentar novamente |

At 342 dp the description of the challenge takes two lines, the off status line two, the backup-codes title two and the two longer SnackBars two; at 432 dp the status line and the title take one.

#### Components and tokens
- `App/Organism/Shell/Barra superior` (Stacked; back only on the challenge, title and no actions on the page, Show back = No on the backup codes), `App/Organism/Shell/Barra inferior`, `App/Organism/Shell/Trilho de navegação`, `App/Molecule/Lista/Item` (the expanded list), `App/Atom/Campo/Texto` (Empty, Filled, Focused, Error, Disabled), `Core/Atom/Botão` (Primary; Outline Neutral and Danger; Text Neutral; Default, Loading, Disabled; icons `smartphone`, `copy`, `share`), `Core/Atom/Caixa de seleção`, `App/Atom/Indicador de carregamento` Large, `App/Molecule/Vista de erro`, `App/Molecule/Vista offline`, `App/Molecule/Aviso/Snackbar`, `Core/Organism/Diálogo/Confirmação` (Default, and Destructive with Show field), `App/Atom/Barra de status`, `App/Atom/Barra de gestos`, the keyboard stand-in of #401.
- Local frames, not components: `mensagem do formulário · erro` (#405), `Core/Atom/Botão · Loading (largura total)` (#401), the bordered boxes of the secret and the codes (1 dp `color/border`, `radius/md`).
- Text styles: `Título/2`, `Título/3`, `Interface/Título`, `Corpo/Padrão`, `Corpo/Pequeno`, `Código/Mono`, and those of the components. Besides the tokens above: `color/lilac`, `color/on-lilac`, `color/primary-15`.

#### Accessibility
- The field error and the inline message are live regions (`AUTH-A1`, `SET-A3`); the SnackBar on sign-in is one too. None relies on colour: each has text, and the inline message an icon. The pairs are the ones measured for #405 (`color/danger` on `color/app-background`, `color/text` on the tinted box); SnackBar text is `color/on-lilac` on `color/lilac`, 6.4:1.
- The status line and the backup-codes title are headings (`SET-G5`, `SET-A3`); at expanded the pane heading is one too.
- The challenge field keeps its label as its accessible name (`AUTH-A3`), takes focus on open (`AUTH-A4`) and offers one-time-code autofill; the set-up field asks for the number keyboard. Neither has a visual mark for it.
- The secret is drawn in groups of four for reading; the accessible text and the copied text have no spaces. The secret and the codes stay selectable.
- Concluir is disabled (38% opacity, below 3:1 by design) until the box is checked; the checkbox right above it is the reason. Every other button stays enabled and answers with a message.
- Touch targets: fields, buttons, the checkbox row and the back arrow are 48 dp.
- "Desativar" is `color/danger` on `color/app-background` with a `color/danger-40` outline: the pairs of "MFA: Accessibility" above (below 4.5:1 in Light, the `figma-contrast` case).

#### Open
- The expanded frames keep the list's back arrow and the list beside the backup codes. Keeping the person on the codes until they confirm (blocking the list rows and back) is behaviour for #412 and the list-detail layout of #594; the frames do not decide it.
- No QR code: #411 returns the secret and the link only. On a tablet a QR code would help someone whose authenticator is on a phone; not drawn.
- Texts added by #412 for states not drawn: no answer to a code, a set-up whose confirmation is in doubt, backup codes nobody saw, and back held while a code is confirmed.
- "Copiado" is not shown (#412): the app runs on Android 14 and later, where the system shows a confirmation of its own; the copied secret and codes are marked sensitive on the clipboard.
- The page and the set-up button use `smartphone` until the library has `shield` and `external-link` (#386).
- Component gaps found while drawing are on #386 (see "MFA states (#410)" in DESIGN.md).
