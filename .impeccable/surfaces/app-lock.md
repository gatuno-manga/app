# Surface: App lock

Anchors the app-lock screens for `/impeccable critique` and related commands. Facts come from the Gatuno Figma file (file key `QlUrvomONqwfefHCwTg0Hh`) and the repo. Token keys refer to `.impeccable/design.json`.

## Route
- Figma: the lock cover (no route) and `/settings/app-lock`.
- Code: module `app-lock` (rows `LOCK-*` of `docs/parity/app_lock.md`). The cover is a global cover the shell draws above the stack (#431, over the lock state of #429); the page is the `app-lock` sub-page of settings (#595). The OS prompt is the shell's (#430) and is system UI.

## Figma frames

Lines and sections marked archived are old drawings, moved in #1000 to the page "Arquivo · Telas do app antes da v1.0.0". Build from the newer frames.
- Older drawing (issue #127), kept: section "Arquivo · Bloqueio do app (/settings/app-lock) → #428" (`1052:38698`) on page "04 · Telas Mobile (App)", listed in `.impeccable/surfaces/settings.md`. Where it differs, the frames below are the reference.

## Tokens used
- `color/app-background`
- `color/text`
- `color/text-secondary`
- `color/primary`
- `color/primary-15`
- `color/on-primary`
- `color/danger`
- `color/border`
- `color/overlay`
- `color/context-menu-bg`
- `radius/md`
- `radius/xl`
- `Título/2`
- `Título/3`
- `Corpo/Padrão`
- `Corpo/Pequeno`
- `Interface/Título`
- `Interface/Botão`
- `Interface/Legenda`

## Gaps
- The settings page has no Compose screen yet: #595 builds it from the frames below. The cover is `LockCover` of the module (#431).

## Compose frames (issue #428)

Every state the Compose lock cover (#431) and the app lock settings page (#595) show, in two sections named "Bloqueio do app · estados (#428)". Rules and the outcome table are in DESIGN.md ("App lock states (#428)"). Frames only: built from existing components, every fill, stroke, text style and effect bound; no token or component was added or changed. Layer names and the copy in the frames are Portuguese; the table under "Copy" has both languages.

Compact, page "04 · Telas Mobile (App)", section `1713:17807` (390×844):

- Cover, locked (row 1)
  - `1713:17809` bloqueado (padrão): logo, title, description (device credential wording), Desbloquear
  - `1713:17861` bloqueado · só biometria: the biometric-only description
  - `1713:17909` autenticação aberta: Desbloquear in its Loading state while the OS prompt is open
  - `1713:17967` desbloqueio cancelado: the message in `color/text-secondary`, Tentar novamente
  - `1713:18016` erro · não foi possível confirmar, `1713:18065` erro · biometria bloqueada: the message in `color/danger`, Tentar novamente; no Reset
  - `1713:18114` tema Light · bloqueado (padrão)
- Cover, "locked, cannot prompt" (row 2)
  - `1713:18162` sem bloqueio de tela, `1713:18218` sem biometria cadastrada, `1713:18272` sem sensor, `1713:18326` indisponível: the outcome message, Tentar novamente and "Sair e desativar o bloqueio" (the Reset action)
  - `1713:18380` confirmar sair e desativar: the confirmation dialog over the scrim
  - `1713:18471` saindo e desativando: the Reset action Loading, Tentar novamente Disabled, the message unchanged
  - `1713:18536` erro ao sair · sessão não encerrada, `1713:18590` erro ao sair · bloqueio não desativado: the typed error of the reset in `color/danger`, both actions enabled again
  - `1713:18644` tema Light · sem poder autenticar (archived)
- Settings page (row 3)
  - `1714:18208` bloqueio desligado (padrão): both switches, no grace list
  - `1714:18341` bloqueio ligado · PIN do aparelho permitido: both switches on, the grace list with "Após 1 minuto" selected
  - `1714:18495` bloqueio ligado · só biometria: the fallback switch off, the two biometric-only descriptions
  - `1714:18649` erro ao salvar (SnackBar)
  - `1714:18807` alteração recusada · sem biometria cadastrada (SnackBar): the fallback stays on
  - `1714:18965` aparelho sem bloqueio de tela · bloqueio desligado: the notice alone
  - `1714:19088` aparelho sem bloqueio de tela · bloqueio ligado: the notice and the lock switch
  - `1714:19218`, `1714:19331` tema Light: bloqueio ligado, aparelho sem bloqueio de tela · bloqueio ligado

Medium and expanded, page "05 · Telas Tablet (App)", section `1716:13537`:

- Medium (834×1194), cover: `1716:13540` padrão, `1716:13592` autenticação aberta, `1716:13650` desbloqueio cancelado, `1716:13699` erro · não foi possível confirmar, `1716:13748` sem poder autenticar · sem bloqueio de tela, `1716:13804` confirmar sair e desativar, `1716:13902` saindo e desativando, `1716:13968` erro ao sair · sessão não encerrada
- Medium, settings page (pushed, content in the detail card): `1716:14022` bloqueio desligado, `1716:14156` bloqueio ligado, `1716:14311` só biometria, `1716:14466` erro ao salvar, `1716:14625` aparelho sem bloqueio de tela · bloqueio desligado, `1716:14749` aparelho sem bloqueio de tela · bloqueio ligado
- Expanded (1194×834), cover: `1716:14880` padrão, `1716:14928` autenticação aberta, `1716:14984` desbloqueio cancelado, `1716:15033` erro · não foi possível confirmar, `1716:15082` sem poder autenticar · sem bloqueio de tela, `1716:15136` confirmar sair e desativar, `1716:15217` saindo e desativando, `1716:15278` erro ao sair · sessão não encerrada
- Expanded, settings page in the detail pane beside the settings list, the "Bloqueio do app" row selected: `1716:15332` bloqueio desligado, `1716:15603` bloqueio ligado, `1716:15898` só biometria, `1716:16193` erro ao salvar, `1716:16488` aparelho sem bloqueio de tela · bloqueio desligado, `1716:16752` aparelho sem bloqueio de tela · bloqueio ligado
- Not drawn on tablets: the other outcome messages, the second reset error, the refused change and the Light frames; they follow the compact frames inside the same column.

### Layout
- Cover: outside the shell. One column of 480 dp at most (`space/2xl` padding, groups `space/2xl` apart), centred between the insets, scrollable: logo 80 dp, title, description, the message line when there is one, the actions (`space/sm` apart). 342 dp of content at compact, 432 dp on tablets. The tallest compact column is 451 dp in 796 dp.
- The column is centred, so it moves up a little when a message appears; the logo is not pinned.
- Settings page: a shell sub-page, as the pages of #419. One column of 432 dp at most, start-aligned: the switches, then the group title and the five radio rows (`space/2xl` between the groups, `space/sm` under the title). The tallest compact column (lock on, fallback on) is 502 dp in the 604 dp of the page, so no frame scrolls and the SnackBar does not cover a control.
- A dialog is centred in the window. The SnackBar is 16 dp above the bottom bar at compact, and 432 dp wide, centred at the bottom of the detail card, from medium up.

### Copy (string resources of the module)

Existing keys are in `android-native/features/app-lock/src/main/res/values*/strings.xml` (the v0.4.1 texts). The texts of the reset are in `lock_cover_strings.xml` beside it (#431).

| Key | English | Portuguese |
|---|---|---|
| `app_lock_app_lock_locked_title` | Gatuno is locked | O Gatuno está bloqueado |
| `app_lock_app_lock_locked_desc` | Use your fingerprint, face or device PIN to continue | Use sua digital, rosto ou PIN do aparelho para continuar |
| `app_lock_app_lock_locked_desc_biometric_only` | Use your fingerprint or face to continue | Use sua digital ou rosto para continuar |
| `app_lock_app_lock_unlock_button`, `app_lock_app_lock_retry_button` | Unlock, Try again | Desbloquear, Tentar novamente |
| `app_lock_app_lock_error_cancelled` | Unlock cancelled | Desbloqueio cancelado |
| `app_lock_app_lock_error_failed` | Could not verify it's you. Try again. | Não foi possível confirmar que é você. Tente novamente. |
| `app_lock_app_lock_error_locked_out` | Too many attempts. Biometrics are locked for now. | Muitas tentativas. A biometria está bloqueada por enquanto. |
| `app_lock_app_lock_error_no_credentials` | No screen lock is set on this device. Set one in the system settings. | Este aparelho não tem bloqueio de tela. Defina um nos ajustes do sistema. |
| `app_lock_app_lock_error_no_biometrics` | No fingerprint or face is enrolled on this device. Enroll one in the system settings to unlock Gatuno. | Nenhuma digital ou rosto está cadastrado neste aparelho. Cadastre um nos ajustes do sistema para desbloquear o Gatuno. |
| `app_lock_app_lock_error_no_biometric_hardware` | No fingerprint or face sensor is available on this device. | Nenhum sensor de digital ou rosto está disponível neste aparelho. |
| `app_lock_app_lock_error_unavailable` | Device authentication is not available right now. Try again in a moment. | A autenticação do aparelho não está disponível agora. Tente novamente em instantes. |
| `app_lock_cover_reset` | Sign out and turn off the lock | Sair e desativar o bloqueio |
| `app_lock_cover_reset_title` | Sign out and turn off the lock? | Sair e desativar o bloqueio? |
| `app_lock_cover_reset_text` | You will be signed out on this device and the app lock will be turned off. Your downloads, reading progress and settings are kept. | Sua sessão neste aparelho será encerrada e o bloqueio do app será desativado. Seus downloads, seu progresso de leitura e suas configurações serão mantidos. |
| `common_cancel` (`:design-system`), `app_lock_cover_reset_confirm` | Cancel, Sign out and turn off | Cancelar, Sair e desativar |
| `app_lock_cover_error_session_may_remain` | Could not sign out. Gatuno is still locked. Try again. | Não foi possível encerrar a sessão. O Gatuno continua bloqueado. Tente novamente. |
| `app_lock_cover_error_lock_stays_on` | You were signed out, but the lock could not be turned off. Try again. | A sessão foi encerrada, mas não foi possível desativar o bloqueio. Tente novamente. |
| `app_lock_cover_error_not_opened` (the prompt passed and the lost lock values could not be written again; no frame) | Gatuno could not be unlocked. Try again. | Não foi possível desbloquear o Gatuno. Tente novamente. |
| `app_lock_app_lock_title` (top bar, pane heading) | App lock | Bloqueio do app |
| `app_lock_app_lock_switch_title` | Lock Gatuno | Bloquear o Gatuno |
| `app_lock_app_lock_switch_desc`, `..._biometric_only` | Ask for your fingerprint, face or device PIN when you open the app; Ask for your fingerprint or face when you open the app | Pedir sua digital, rosto ou PIN do aparelho ao abrir o app; Pedir sua digital ou rosto ao abrir o app |
| `app_lock_app_lock_fallback_title` | Allow device PIN, pattern or passcode | Permitir PIN, padrão ou senha do aparelho |
| `app_lock_app_lock_fallback_on_desc` | Used when your fingerprint or face is unavailable. Turning this off can lock you out of Gatuno after a biometric lockout. | Usado quando sua digital ou rosto não estiver disponível. Desativar isto pode deixar você sem acesso ao Gatuno após um bloqueio da biometria. |
| `app_lock_app_lock_fallback_off_desc` | If biometrics get locked out, Gatuno stays locked until the device allows them again. | Se a biometria for bloqueada, o Gatuno fica bloqueado até o aparelho liberá-la de novo. |
| `app_lock_app_lock_grace_title` | Lock after leaving the app | Bloquear depois de sair do app |
| `app_lock_app_lock_grace_*` | Immediately, After 30 seconds, After 1 minute, After 5 minutes, After 15 minutes | Imediatamente, Após 30 segundos, Após 1 minuto, Após 5 minutos, Após 15 minutos |
| `app_lock_app_lock_error_save` | Could not save the setting. Try again. | Não foi possível salvar a configuração. Tente novamente. |
| `app_lock_app_lock_fallback_needs_biometric` | Enroll a fingerprint or face in the system settings before turning off the device PIN. | Cadastre uma digital ou rosto nos ajustes do sistema antes de desativar o PIN do aparelho. |
| `app_lock_app_lock_unsupported_desc` | This device has no screen lock, so Gatuno cannot be locked. | Este aparelho não tem bloqueio de tela, então o Gatuno não pode ser bloqueado. |
| `app_lock_app_lock_unsupported_enabled_desc` | This device has no screen lock. Set one in the system settings to unlock Gatuno or turn the lock off. | Este aparelho não tem bloqueio de tela. Defina um nos ajustes do sistema para desbloquear o Gatuno ou desativar o bloqueio. |

At 342 dp the cancel message takes one line, the "no biometrics enrolled" message three and the others two; the confirmation body takes five lines in the 262 dp of the dialog.

### Components and tokens
- Cover: `Core/Atom/Marca/Logo` (80 dp), `Core/Atom/Botão` Primary (Default, Loading, Disabled) and Text, Danger (Default, Loading), `Core/Organism/Diálogo/Confirmação` Destructive, `App/Atom/Barra de status`, `App/Atom/Barra de gestos`.
- Settings page: `App/Organism/Shell/Barra superior` (Stacked), `App/Organism/Shell/Barra inferior`, `App/Organism/Shell/Trilho de navegação`, `Core/Molecule/Interruptor/Item` (Icon=No; On, Off), `App/Molecule/Rádio/Item`, `App/Molecule/Aviso/Snackbar`, `Core/Atom/Ícone/info`, and at expanded the list of #419 (`App/Molecule/Perfil/Cartão`, `App/Molecule/Lista/Item`).
- Local frames, not components: `Core/Atom/Botão · Loading (largura total)` (#401) and its Text, Danger twin `· sair e desativar`, the `scrim`, `aviso · sem bloqueio de tela`, the group title of the radios, `linha (selecionada)` (#388).
- Text styles: `Título/2`, `Título/3`, `Corpo/Padrão`, `Corpo/Pequeno`, `Interface/Título`, `Interface/Botão`, `Interface/Legenda`, and those of the components. Colours: `color/app-background`, `color/text`, `color/text-secondary`, `color/primary`, `color/primary-15`, `color/on-primary`, `color/danger`, `color/border`, `color/overlay`, `color/context-menu-bg`, `color/text-10`, `color/lilac`, `color/on-lilac`. Spacing and shape: `space/sm`, `space/md`, `space/lg`, `space/2xl`, `radius/md`, `radius/xl`; effect `Vidro/Painel` (the dialog).

### Accessibility
- The cover title is a heading and a live region; the logo is excluded from semantics (`LOCK-A1`). The message line and the "no screen lock" notice are live regions (`LOCK-A2`). Under the cover the app is not reachable by TalkBack (`LOCK-A3`, the shell's).
- Both busy buttons keep their label as the accessible name and announce the busy state (`LOCK-A4`, `LOCK-G2`, the shared button of #394). While the reset runs, neither action takes a tap.
- The cancel and the error differ by colour and by their text; neither relies on colour alone. `color/danger` on `color/app-background` is 3.4:1 in Light and 4.5:1 in Dracula, and `color/text-secondary` is 3.0:1 in Dracula, 3.6:1 in True-dark and 4.3:1 in Light: the pairs of `figma-contrast`, for the message line, the Reset label and the switch descriptions.
- Touch targets: the buttons 48 dp, the switch rows 60 dp or more (the whole row toggles), the radio rows 56 dp (the whole row selects).
- The radio rows are one single-choice group named "Bloquear depois de sair do app"; each row is one node with its label and its selected state.

### Open
- The "no UI" outcome of #544 has no message and no frame: with no resumed Activity nothing is drawn. The cover asks again on the next resume (#431).
- At expanded, the frame "aparelho sem bloqueio de tela · bloqueio desligado" keeps the "Bloqueio do app" row selected in the list, though `LOCK-C11` hides the row in that state: the page can be open when the screen lock is removed (`LOCK-C10`). What the list and the pane show then is #575's and #594's.
- A refused change (an outcome other than success or a cancel) is drawn as a SnackBar with the v0.4.1 text; #595 names only the dismissed prompt and the failed save.
- No frame draws the OS prompt: it is system UI (`LOCK-C13`).
- Component gaps found while drawing are on #386 (see "App lock states (#428)" in DESIGN.md).
