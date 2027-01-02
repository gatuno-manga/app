# Surface: Settings

Anchors a single app surface for `/impeccable critique` and related commands. Facts come from the Gatuno Figma file (page "04 · Telas Mobile (App)", file key `QlUrvomONqwfefHCwTg0Hh`) and the repo; frames were drawn in issue #52 from the existing mobile frames, using only existing components and tokens (Dark theme only); issue #127 added the `App/Molecule/Rádio/Item` component and the `Core/Atom/Ícone/lock` icon for the app lock frames. Token keys refer to `.impeccable/design.json`.

## Route
- Figma: current frames in "Configurações · estados — /settings (#419)"; the download frames in "Configurações · downloads — /settings/download" (`859:38`); the older `/user` drawings (`997:5052`, `1010:5184`, `1010:5288`, `1112:8331`) are on the archive page; app lock frames in the section "Arquivo · Bloqueio do app (/settings/app-lock) → #428" (`1052:38698`)
- Code: `/settings` (module `settings`, rows `SET-*`), certificates under `/settings/certificates`, download network rules under `/settings/download` (issue #95), app lock under `/settings/app-lock` plus the lock cover (issue #127, module `app-lock`, rows `LOCK-*`)

## Figma frames

Lines and sections marked archived are old drawings, moved in #1000 to the page "Arquivo · Telas do app antes da v1.0.0". Build from the newer frames.
- `997:5052` /settings — mobile: the merged profile and settings screen, "Perfil e configurações", pushed from the avatar action of any tab root (profile card, general, downloads, API, a "Solicitações de livros" row for `/requests`, certificates, diagnostics; replaced `954:2732` in issue #162 and grows to show every tile; redrawn in #170 with `App/Organism/Shell/Barra superior` Type=Stacked and `App/Organism/Shell/Barra inferior` with Início selected) (archived)
- `1112:8331` /settings — mobile · visitante: sign-in card instead of the profile card, no requests row (archived)
- `997:5174` /settings/download — compacto (five book types, each a `App/Molecule/Seletor segmentado`, plus a permanent caption)
- `997:5230` /settings/download — compacto · erro ao salvar (reverted choice and `App/Molecule/Aviso/Snackbar`)
- `1010:5184` /settings — mobile · confirmar troca de servidor (#147): `Core/Organism/Diálogo/Confirmação` Destructive with chapter count and size (archived)
- `1010:5288` /settings — mobile · confirmar troca de servidor · sem contagem (#147): fallback body when the download totals cannot be read (archived)
- `997:5052` (#124) also draws what the code shows: the theme picker under Geral, the security (MFA) row, a Leitura section (reading theme and the two adjustment rows) and a `Core/Atom/Botão` "CONECTAR" under the API field; the frame is 1669 dp tall and the layer formerly named "section-Certificados" is the "Solicitações" section (archived)
- `997:5052` also gained the app lock entry row `1052:39980` (`App/Molecule/Lista/Item`, `Core/Atom/Ícone/lock`, issue #127) after the sensitive-content switch, so the frame is now 974 dp tall (archived)
- `1052:38699` /settings/app-lock — mobile (lock on: both switches on, grace radios with "Após 1 minuto" selected) (archived)
- `1052:38771` /settings/app-lock — mobile · bloqueio desligado (grace radios hidden, as in code) (archived)
- `1052:38818` /settings/app-lock — mobile · aparelho sem bloqueio de tela (only the unsupported-device text) (archived)
- `1052:38854` /settings/app-lock — mobile · erro ao salvar (`App/Molecule/Aviso/Snackbar` "Não foi possível salvar a configuração. Tente novamente.") (archived)
- `1052:38905` lock cover — mobile (logo, title, description, "DESBLOQUEAR") (archived)
- `1052:38960` lock cover — mobile · erro (danger message, "TENTAR NOVAMENTE") (archived)
- `1052:39017` lock cover — mobile · desbloqueio cancelado (muted message, "TENTAR NOVAMENTE") (archived)
- `1052:39074` lock cover — mobile · autenticando (`Core/Atom/Botão` with loader, no label) (archived)

## Figma components used
- `App/Organism/Shell/Barra superior` Type=Stacked (back, left-aligned title, actions hidden) and `App/Organism/Shell/Barra inferior` (#169, #170; code in #251 and #172). Settings is no longer a tab: the screen opens from the avatar action in each tab root's top bar. The `/settings/download` (`997:5174`, `997:5230`) and `/settings/app-lock` (`1052:38699`, `1052:38771`, `1052:38818`) frames draw both bars too since #260 (titles "Downloads" and "Bloqueio do app", no actions, Início selected); the content area is 700 dp and the snackbar of `997:5230` sits above the bottom bar.
- `App/Molecule/Perfil/Cartão` (#265, `1124:9549`): the profile entry at the top of `/settings`; `App/Molecule/Configurações/Linha de tipo` (#265, `1124:9624`): the five type rows of `/settings/download`
- `Core/Atom/Avatar/Perfil` (`1128:12503`, State=Image, 56 dp in the profile card) → profile card
- `Core/Molecule/Interruptor/Item` → sensitive-content switch (`AppSwitchRow`; Figma component added in #126, replacing the reuse of the reader's `Core/Molecule/Leitor/Item de ajuste`)
- `App/Atom/Campo/Texto` (new local component, `951:869`) → API base URL
- `App/Molecule/Lista/Item` (new local component, `951:872`) → downloads, certificates, export logs, open logs
- `App/Molecule/Seletor segmentado` (issue #162, `996:5077`) → per-type download network (`AppLabeledSegmentedButton`)
- `App/Molecule/Aviso/Snackbar` (issue #162, `997:1294`) → failed save on /settings/download
- `Core/Organism/Diálogo/Confirmação` (issue #165, `1010:1327`) → server-change confirmation (#147)
- `App/Molecule/Rádio/Item` (issue #127, `1052:37854`) → grace-period choices (`AppRadioRow`, #225)
- `Core/Molecule/Interruptor/Item` (Icon=No) → the two app lock switches (`AppSwitchRow`)
- `Core/Atom/Botão` Primary and `Core/Atom/Marca/Logo` (96 dp) → lock cover; `App/Molecule/Aviso/Snackbar` → refused prompt or failed save

## Code
Kotlin module `android-native/features/settings` (its Rust crate, when it has one, is `crates/features/settings`). The behaviour to match is `docs/parity/settings.md` (rows `SET-*`); the frames above are the visual source of truth. Shared atoms and molecules come from `android-native/design-system` (once #586 lands).


## Tokens used
- `color/app-background`
- `color/text`
- `color/text-secondary`
- `color/text-muted`
- `color/primary`
- `color/primary-15`
- `color/primary-40`
- `color/border`
- `color/lilac`
- `color/on-lilac`
- `color/context-menu-bg`
- `color/text-10`
- `color/overlay`
- `color/danger`
- `color/divider`
- `color/app-background-3`
- `radius/md`
- `radius/pill`
- `radius/xl`
- `space/sm`
- `space/md`
- `space/lg`
- `space/2xl`
- `Título/2`
- `Título/3`
- `Corpo/Padrão`
- `Corpo/Pequeno`
- `Corpo/Grande`
- `Interface/Botão`
- `Interface/Rótulo`
- `Interface/Legenda`

## States in Figma
- /settings: default only. /settings/download: default, the other choice (Livro on "Wi-Fi e dados") and a failed save; the disabled control (initial load) exists only as a component variant. Copy follows the Portuguese string resources (v0.4.1 keys `settingsTitle`, `settingsGeneralSection`, `settingsApiSection`, `settingsDiagnosticsSection`), plus the `settingsDownload*` keys for the download screen.
- No frames for API-URL saved/error feedback (`settingsApiUrlSuccess`, `settingsApiUrlError`).
- /settings/app-lock: lock on, lock off, unsupported device and failed save. The enabled-but-unsupported text (`appLockUnsupportedEnabledDesc`), the biometric-only descriptions and the other refusal messages of `appLockOutcomeText` are not drawn. The lock cover: default, error (`appLockErrorFailed`), cancelled (`appLockErrorCancelled`) and authenticating; the biometric-only description (`appLockLockedDescBiometricOnly`) is not drawn. Copy follows the Portuguese string resources (v0.4.1 keys `appLock*`), with the button labels in capitals as the other `Core/Atom/Botão` frames.

## Accessibility
- Measured in Figma against `color/app-background` (Dark): secondary text about 5.0:1 (AA, little headroom). `App/Molecule/Lista/Item` rows are about 69 dp high and `Core/Molecule/Interruptor/Item` is 64 dp, both above the 44 dp minimum tap target.
- `Core/Molecule/Interruptor/Item` and `App/Molecule/Lista/Item` use no primary-colored control besides the switch track; its knob is `color/on-primary` (4.8:1 or more in every theme since #968).
- /settings/download: `App/Molecule/Seletor segmentado` segments are 48 dp high (meets the target); color/text on the selected `color/primary-40` fill is 6.3-8.2:1 across the five themes; the `color/border` outline and divider are 1.2-1.6:1 (see `figma-contrast`).
- App lock: `Core/Molecule/Interruptor/Item` is 64 dp (the longer fallback description wraps to a taller row) and `App/Molecule/Rádio/Item` is 56 dp with a 40 dp radio target, both above the 44 dp tap target. The grace header in `color/primary` is 3.5:1 in Light, the cover error in `color/danger` is 3.4:1 in Light, and the cancelled message and unselected radio ring in `color/text-secondary` are 3.0:1 in Dracula, 3.6:1 in True-dark and 4.3:1 in Light (see `figma-contrast`). The code marks the cover title and error as live regions and the unsupported text as a live region; Figma cannot show it.

## Tablet frames (issue #171)

Page "05 · Telas Tablet (App)" (`1100:8297`), window size classes in DESIGN.md (Layout).

- Medium: `1105:9225` /settings (the merged profile and settings screen, pushed, one column) and `1105:9370` /settings/download (pushed). Expanded list-detail: `1105:9489` (profile preselected) and `1105:9653` (downloads selected).
- Components: `App/Organism/Shell/Trilho de navegação` (`1112:9248`, 80 dp, three destinations, replaces the bottom bar from 600 dp up) with Início selected (the tab the screen was opened from; there is no Settings tab); `App/Organism/Shell/Barra superior` Stacked with the title "Perfil e configurações", since profile and settings are one pushed screen opened from the avatar action of the tab-root top bars; `App/Atom/Avatar/Perfil`, `Core/Molecule/Interruptor/Item`, `App/Molecule/Lista/Item` (including the new "Solicitar livro" row for `/requests`), `App/Atom/Campo/Texto`, `App/Molecule/Seletor segmentado`, `Core/Atom/Botão`. The selected list row has a `color/primary-15` fill.
- Layout rules: list pane 400 dp, detail pane fills the rest with content 720 dp at most; the first entry is selected on open (profile for signed-in users, Downloads for guests).
- Remaining tablet gap: the v0.4.1 expanded list kept the phone's inline content (theme picker, reading controls, server address) where Figma lists only sub-page rows, and the detail pane has no bordered card (#315).
- Not drawn: the API URL field and the diagnostics rows beyond "Exportar Logs", the server-change dialogs, and the app lock, MFA and certificates sub-pages in the detail pane (they follow the same pane rules).

## Gaps (Figma vs code)
- Figma `997:5052` has no Leitura section; v0.4.1 ordered Geral, Leitura, Downloads, API, Certificados, Diagnósticos.
- The API field shows only a placeholder (`http://sua-api.com/api`) and no save action, although the server URL is always set at first launch; the stored-value and save states are not drawn.
- The guest frame `1112:8331` shows a sign-in card in place of the profile card; v0.4.1 showed the profile card as "Visitante" with no email, and tapping it opened `/auth/signin`.
- The page header has no subtitle, unlike library and profile; v0.4.1 did not show one either.
- Section label "Configuração da API" and field label "URL Base da API" both come from string resources and overlap in meaning.
- Figma route /user differs from the `/settings` route.
- `/settings/certificates` is drawn in issue #62; see `certificates.md`.
- `/settings/app-lock` and the lock cover are drawn (issue #127); the differences from v0.4.1 are listed in `app-lock-code-differences` in DESIGN.md. The entry row is drawn on `997:5052` with a description cut to one line.
- No web frame exists (web section `859:28` is empty).
- Allowed-URLs list from `settingsAllowedUrlsSection` is not drawn on this screen.
- Book requests: the decision (#169, changed in #170) is a row on this screen as well as the card on Home; it is drawn on `997:5052` and the two #147 dialog frames. v0.4.1 had no such row and Settings was the third tab. The profile edit screen (`/settings/profile`) is pushed above this one and keeps whichever tab was selected.
- The theme picker in Figma reuses `Core/Atom/Leitor/Tema de leitura`; the five app palettes are not drawn one for one. Sections are separated by 24 dp gaps instead of dividers, and the guest frame `1112:8331` was not redrawn with the new sections.
- `/settings` is the merged "Perfil e configurações" screen: profile card, settings, and a "Solicitar livro" row for signed-in users; sub-pages share its top bar.

## Compose frames (issue #419)

Every state the Compose settings hub (#575, #576) and the change-server form (#423) show, in two sections named "Configurações · estados — /settings (#419)". Rules, the list table and the failure table are in DESIGN.md ("Settings states (#419)"). Frames only: built from existing components, every fill, stroke, text style and effect bound; no token or component was added or changed. These frames are the reference for #575, #576 and #423 (and the diagnostics rows of #425); the frames listed above are the older drawing and are kept. Absorbs #241. Layer names and the copy in the frames are Portuguese; the table under "Copy" has both languages.

Compact, page "04 · Telas Mobile (App)", section `1537:15827` (390×844):

- `1537:15829` /settings · padrão (com conta): profile card, then the groups Conta, Geral, Aparelho, Aplicativo (the top of the list)
- `1537:16058` /settings · rolado até o fim: the end of the same list
- `1537:16287` /settings · sem bloqueio do app: the Aparelho group without the app lock row (`LOCK-C11`), scrolled to the end
- `1537:16506` /settings · visitante: "Visitante" card with the guest avatar, no Conta group
- `1537:16713` /settings · visitante · sem bloqueio do app: the whole guest list, no scrolling
- `1537:16907` /settings · offline: the offline banner of the shell
- `1537:17149` /settings · tema Light
- `1539:16787` /settings/appearance · padrão (Sistema selecionado)
- `1539:16905` /settings/appearance · tema Dracula selecionado (the frame is in the Dracula mode)
- `1539:17020` /settings/appearance · tema Light · Claro selecionado
- `1539:17153` /settings/appearance · erro ao salvar (SnackBar; the selection is back on Sistema)
- `1539:17281` /settings/reading · padrão
- `1539:17380` /settings/about · padrão
- `1539:17497` /settings/about · erro · nenhum app abre os logs (SnackBar)
- `1604:17158` /settings/server · padrão (the current URL)
- `1604:17229` /settings/server · teclado aberto
- `1604:17374` /settings/server · verificando
- `1604:17445` /settings/server · mesmo servidor (SnackBar)
- `1604:17522` erro · URL inválida, `1604:17588` erro · servidor inacessível (offline), `1604:17652` erro · não é um servidor Gatuno, `1604:17716` erro · TLS (provisório), `1604:17780` erro · servidor antigo demais
- `1604:17844` confirmar troca (com números), `1604:17956` confirmar troca · sem números, `1604:18056` confirmar troca · visitante
- `1604:18156`, `1604:18238` tema Light: padrão, confirmar troca

Medium and expanded, page "05 · Telas Tablet (App)", section `1606:10842`:

- Medium (834×1194), the list as one column and the sub-pages pushed, content in the detail card: `1606:10844` lista · padrão, `1606:11140` lista · visitante, `1606:11396` lista · offline, `1606:11578` aparência, `1606:11718` aparência · tema Light, `1606:11873` leitura, `1606:11956` sobre, `1606:12036` servidor · padrão, `1606:12108` servidor · verificando, `1606:12181` servidor · erro · TLS, `1606:12253` servidor · confirmar troca
- Expanded (1194×834), list-detail (`SET-C16`; list 400 dp with the open row selected, detail card up to 720 dp): `1606:12399` aparência, `1606:12670` visitante · aparência, `1606:12918` aparência · erro ao salvar, `1606:13226` aparência · offline, `1606:13503` leitura, `1606:13720` sobre, `1606:13934` servidor · padrão, `1606:14140` servidor · teclado aberto, `1606:14431` servidor · verificando, `1606:14638` servidor · erro · TLS, `1606:14844` servidor · confirmar troca
- Not drawn on tablets: the other four probe failures, the dialogs without numbers and for a guest, the same-server and logs SnackBars and the list without the app lock row; they follow the compact frames inside the same column (a dialog is centred in the window).

### Layout
- The list: `App/Molecule/Perfil/Cartão`, then captions and rows, 16 dp side padding, 4 dp between rows; it scrolls (about 1050 dp of rows with an account).
- A sub-page: one column of 432 dp at most, start-aligned, at the top of the page (compact, 24 dp padding), of the detail card (medium) or of the detail pane under its heading (expanded); groups `space/2xl` apart. At 390 dp the column is 342 dp wide.
- Appearance: a grid of three columns and two rows, `space/md` between columns and `space/lg` between rows; each swatch is a 72 dp preview over its label. At 342 dp a swatch is 106 dp wide; "Preto absoluto", the longest label, fits on one line.
- Server: sentence, field, button; about 245 dp tall at compact, about 315 dp with the longest (TLS) error.
- A SnackBar sits 16 dp above the bottom bar at compact; at expanded it is 432 dp wide and centred in the detail pane.

### Copy (string resources of the module)

Existing strings of `android-native/features/settings/src/main/res/values*/strings.xml` are reused where the key is named. New copy, written here in both languages for #575, #576, #423 and #425 (the frames draw the Portuguese):

| Use | English | Portuguese |
|---|---|---|
| Top bar of the list (existing in the shell frames) | Profile and settings | Perfil e configurações |
| Captions: Conta, Geral (`settings_settings_general_section`), Aparelho, Aplicativo | Account, General, Device, App | Conta, Geral, Aparelho, Aplicativo |
| Guest card: name (v0.4.1 `commonGuest`), second line | Guest, Sign in to your account | Visitante, Entrar na sua conta |
| Row and page: Aparência; its description | Appearance; Theme: %1$s | Aparência; Tema: %1$s |
| Row and page: Leitura (`settings_settings_reading_section`); its description | Reading; Reading theme and text settings | Leitura; Tema de leitura e ajustes do texto |
| Switch row (sentence case of the v0.4.1 text) | Sensitive content; Show books with sensitive content | Conteúdo sensível; Mostrar livros com conteúdo sensível |
| Row and page: Servidor (the description is the host) | Server | Servidor |
| Row and page: Sobre; its description | About; Version, licenses and app logs | Sobre; Versão, licenças e logs do app |
| Rows that exist: two-factor (`settings_settings_mfa_desc`), book requests (`settings_settings_book_requests*`), app lock (`settings_settings_app_lock_desc`), downloads (`settings_settings_download_network*`), certificates (`settings_settings_certificates_*`) | as in the resources | as in the resources |
| Appearance heading (`settings_settings_theme_title`) and the six names (`settings_settings_theme_*`) | Theme; System, Light, Dark, True dark, Dracula, Slate | Tema; Sistema, Claro, Escuro, Preto absoluto, Dracula, Ardósia |
| Appearance note | System follows the light or dark theme of the device. | Sistema segue o tema claro ou escuro do aparelho. |
| Theme write failed (`SET-G3`) | Could not save the theme. The previous theme was kept. | Não foi possível salvar o tema. O tema anterior foi mantido. |
| Reading: headings | Reading theme; Text | Tema de leitura; Texto |
| Reading: rows (the reader's strings, #484) | Font, Font size (%1$d), Line height (%1$s), Alignment, Reading accessibility | Fonte, Tamanho da fonte (%1$d), Altura da linha (%1$s), Alinhamento, Acessibilidade de leitura |
| Server: sentence | Gatuno uses one server at a time. Changing servers deletes the downloads and the offline library on this device and ends your session. | O Gatuno usa um servidor por vez. Trocar de servidor apaga os downloads e a biblioteca offline deste aparelho e encerra a sua sessão. |
| Server: field label, button | Server URL; Save | URL do servidor; Salvar |
| Server: same server | You are already connected to this server. | Você já está conectado a este servidor. |
| Server: the five probe failures | see the table in DESIGN.md | see the table in DESIGN.md |
| Server: unknown failure (inline message, not drawn) | Something went wrong. Please try again. | Algo deu errado. Tente novamente. |
| Dialog title and actions (`settings_settings_server_change_title`, `_confirm`, cancel) | Change server?; Change and delete; Cancel | Trocar de servidor?; Trocar e apagar; Cancelar |
| Dialog body, signed in, first line | You will be signed out and this device will delete what it keeps from the current server: | Você sairá da sua conta e este aparelho apagará o que guardou do servidor atual: |
| Dialog body, guest, first line | This device will delete what it keeps from the current server: | Este aparelho apagará o que guardou do servidor atual: |
| Dialog items with numbers (plurals) | %1$d downloaded chapters (%2$s); the offline library; the progress of %1$d chapters that was not sent yet | %1$d capítulos baixados (%2$s); a biblioteca offline; o progresso de %1$d capítulos que ainda não foi enviado |
| Dialog items without numbers | the downloaded chapters; the offline library; the reading progress that was not sent yet | os capítulos baixados; a biblioteca offline; o progresso de leitura que ainda não foi enviado |
| Dialog item, guest progress | the progress of %1$d chapters, which exists only on this device | o progresso de %1$d capítulos, que só existe neste aparelho |
| Dialog, new-address case (signed in) | The same server at a new address counts as another server: all of this is deleted, and progress not sent yet is lost if the old address no longer answers. | O mesmo servidor em um novo endereço conta como outro servidor: tudo isso é apagado, e o progresso não enviado se perde se o endereço antigo não responder mais. |
| Dialog, new-address case (guest) | The same server at a new address counts as another server: all of this is deleted. | O mesmo servidor em um novo endereço conta como outro servidor: tudo isso é apagado. |
| About: version line | Version %1$s (%2$d) | Versão %1$s (%2$d) |
| About: rows | Open-source licenses, Libraries the app uses; Source code | Licenças de código aberto, Bibliotecas usadas pelo app; Código-fonte |
| About: diagnostics (`settings_settings_diagnostics_section`, `_export_logs*`, `_open_logs*`, sentence case) | Diagnostics; Export logs; Open logs | Diagnósticos; Exportar logs; Abrir logs |
| No app for the log file (`SET-G4`) | No app on this device can open the log file. / No app on this device can receive the logs. | Nenhum aplicativo neste aparelho pode abrir o arquivo de log. / Nenhum aplicativo neste aparelho pode receber os logs. |

A number and its unit are joined by a no-break space ("34 capítulos", "1,2 GB"), so neither starts a line. The strings `settings_settings_api_*` and `settings_settings_server_change_body*` of v0.4.1 are replaced by the texts above.

### Components and tokens
- `App/Organism/Shell/Barra superior` (Stacked), `App/Organism/Shell/Barra inferior`, `App/Organism/Shell/Trilho de navegação`, `App/Molecule/Perfil/Cartão` with `Core/Atom/Avatar/Perfil` (Image, Guest), `App/Molecule/Lista/Item` (icons `smartphone`, `file-text`, `contrast`, `book-open`, `lock`, `download`, `globe`, `check-circle`, `info`, `link`, `upload`, `file`, `eye`), `Core/Molecule/Interruptor/Item` (Icon=Yes, State=Off), `Core/Atom/Leitor/Tema de leitura`, `Core/Molecule/Leitor/Item de ajuste` (Selector, Steps), `App/Atom/Campo/Texto` (Filled, Focused, Disabled, Error), `Core/Atom/Botão` Primary (Default, Loading), `Core/Organism/Diálogo/Confirmação` Destructive, `App/Molecule/Aviso/Snackbar`, `App/Molecule/Aviso/Banner offline`, `Core/Atom/Marca/Logo`, `Core/Atom/Ícone/check`, `App/Atom/Barra de status`, `App/Atom/Barra de gestos`.
- Local frames, not components: `legenda da seção` (the caption), `linha (selecionada)` (the `color/primary-15` wrapper of the open row, as in #388), `amostra de tema` with its `prévia` and `selecionado` disc, `Core/Atom/Botão · Loading (largura total)` (#401), the keyboard stand-in (#401) and the `scrim`.
- Text styles: `Título/2`, `Título/3`, `Corpo/Padrão`, `Corpo/Pequeno`, `Interface/Título`, `Interface/Rótulo`, `Interface/Botão`, `Interface/Legenda`, `Leitura/Dislexia` (the "Aa" of the reader swatch), and those of the components. Besides the tokens above: `color/secondary`, `color/on-primary`, `color/warning`, `color/warning-15`, `color/danger-40`, `radius/md`, `radius/pill`, `space/xs`, `space/md`, `space/lg`, `space/2xl`, `size/pane-list`, `size/pane-detail-max`, `Vidro/Painel`.

### Accessibility
- Rows are 64 to 90 dp tall, the profile card 80 dp, a swatch 72 dp of preview plus its label (one target), the buttons and the field 48 dp: all above the 48 dp target.
- The swatch grid is a single-choice group named "Tema"; each swatch is one node with its label and its selected state (`SET-A1`). Selection is the outline, the check disc and the state, not colour alone. A preview shows another theme's colours on purpose; its outline in `color/border` is decoration (1.2 to 1.6:1), the label names it.
- Captions are not semantic nodes (`SET-A2`); the rows under them carry their own names. The current theme and the current host are part of the row name, so TalkBack reads "Aparência, Tema: Sistema".
- The app lock row appears and goes with the state of #421; nothing else moves group, so the order a person learned stays.
- A probe failure is the error of the field (announced as a live region, `SET-A4`), in `color/danger` with the red outline and the text: the pairs of `figma-contrast` (3.5:1 in Light). The busy button keeps its name. SnackBars are announced; none carries an action.
- The dialog reads title, body, then Cancelar before "Trocar e apagar"; the destructive action is `color/danger` text on `color/context-menu-bg` (`SET-G1` pairs). Back and a tap outside cancel.
- Descriptions are `color/text-secondary` on `color/app-background`: the pairs of `figma-contrast` (3.0:1 in Dracula, 3.6:1 in True-dark, 4.3:1 in Light).

### Open
- The Certificados row and the TLS text wait for #434; the row is drawn as kept.
- The page of open-source licences is not drawn (the list comes from the build); it follows the sub-page layout with one `App/Molecule/Lista/Item` per library.
- The server version is not on Sobre: no command returns it. If one does, it is a second line under the app version.
- Reading is drawn once per size as a slot for the shared controls of #484; their states (limits reached, the dyslexia preset) belong to the reader frames. The accessibility row is an `App/Molecule/Lista/Item`, so its icon does not sit in a 40 dp tile like the rows above it.
- The list frames keep the search action (and, on tablets, the overflow action) of the #388 frames; the settings list has no such actions (#575 draws the bar with none).
- With the keyboard open at expanded, the selected row of the list is behind the keyboard; the list scrolls on its own.
- #576 calls the appearance, sensitive-content and reading sections "inline"; with this design the first and the third are sub-pages and only the switch is in the list (`SET-C1` and `SET-C4` are amended).
- Component gaps found while drawing are on #386 (see "Settings states (#419)" in DESIGN.md).
