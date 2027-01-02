# Surface: Profile

Anchors a single app surface for `/impeccable critique` and related commands. Facts come from the Gatuno Figma file (page "04 · Telas Mobile (App)", file key `QlUrvomONqwfefHCwTg0Hh`) and the repo; frames were drawn in issue #52 from the existing mobile frames, using only existing components and tokens (Dark theme only). Token keys refer to `.impeccable/design.json`.

## Route
- Figma: `/users/:userId` (`953:2544`, on the archive page; current frames in "Perfil · estados — /settings/profile (#414)")
- Code: `/settings/profile` (module `users`, rows `USER-*`)

## Figma frames

Lines and sections marked archived are old drawings, moved in #1000 to the page "Arquivo · Telas do app antes da v1.0.0". Build from the newer frames.
- `953:2544` /users/:userId — mobile · Meu Perfil (avatar, name, email, logout) (archived)

## Figma components used
- `App/Organism/Shell/Barra superior` Type=Stacked (back, "Perfil", no actions) and `App/Organism/Shell/Barra inferior` with Início selected: the screen is pushed above the merged profile and settings screen, from whichever tab opened it (#169, #170; code in #251 and #172)
- `Core/Atom/Avatar/Perfil` (`1128:12503`, replaced `App/Atom/Avatar/Perfil` in #266; State=Image, Fallback, Guest; sizes 24, 48, 56, 96) → `AppAvatar`
- `Core/Atom/Botão` (Outline) → logout

## Code
Kotlin module `android-native/features/users` (its Rust crate, when it has one, is `crates/features/users`). The behaviour to match is `docs/parity/users.md` (rows `USER-*`); the frames above are the visual source of truth. Shared atoms and molecules come from `android-native/design-system` (once #586 lands).


## Tokens used
- `color/app-background`
- `color/text`
- `color/text-secondary`
- `color/primary`
- `color/primary-15`
- `color/primary-40`
- `radius/pill`
- `Título/1`
- `Título/2`
- `Título/3`
- `Corpo/Padrão`
- `Interface/Botão`

## States in Figma
- Authenticated default only. The signed-out case is a redirect to `/auth/signin` and has no frame.

## Accessibility
- Secondary text about 5.0:1 (little headroom) on `color/app-background` (Dark). Avatar shows initials only; no photo state is drawn.

## Tablet frames (issue #171)

Page "05 · Telas Tablet (App)" (`1100:8297`), window size classes in DESIGN.md (Layout).

- Expanded list-detail with the profile in the detail pane: `1105:9489` (surface `settings`). Medium: the profile page is pushed as on the phone; no separate tablet frame.
- Components in the detail pane: `Core/Atom/Avatar/Perfil`, `App/Atom/Campo/Texto`, `Core/Atom/Botão`. The profile is part of the merged "Perfil e configurações" screen, which the avatar in the tab-root top bars opens (the opener's tab stays selected). On medium `/settings/profile` is pushed above the merged screen; on expanded it opens in the detail pane.

## Gaps (Figma vs code)
- Profile (`/settings/profile`) and settings (`/settings`) are separate screens in v0.4.1; settings holds the profile card, sensitive-content switch and API, certificate and log entries.
- Figma route `/users/:userId` (any user) differs from `/settings/profile` (current user only); the frame shows the current user.
- The sensitive-content switch is not on the profile screen: the app puts it on settings, so the profile frame omits it.
- Avatar has no image, loading or error state drawn (v0.4.1 showed a grey placeholder circle when the name is null); there is no logout-confirmation frame.

## Compose frames (issue #414)

Every state the Compose profile page (#574) shows, in two sections named "Perfil · estados — /settings/profile (#414)". Rules and the failure table are in DESIGN.md ("Profile states (#414)"). Frames only: built from existing components, every fill, stroke, text style and effect bound; no token or component was added or changed. These frames are the reference for #574; `953:2544` and the detail pane of `1105:9489` above are the older drawing and are kept. Layer names and the copy in the frames are Portuguese; the table under "Copy" has both languages. The page is in the `profile` module (`android-native/features/profile`), over the state of #416.

Compact, page "04 · Telas Mobile (App)", section `1484:15191` (390×844):

- `1484:15193` padrão: banner, avatar, name, email, the two edit controls and Sair
- `1484:15269` carregando: skeleton of the banner, the avatar, the name and the email; no edit controls; Sair enabled
- `1484:15332` vazio: no photo (State=Fallback), no banner (plain block), the name from the email
- `1484:15405` folha · alterar foto de perfil: the image sheet over the scrim
- `1484:15496` enviando foto de perfil, `1484:15565` enviando banner: the image dimmed with the indicator, its edit control hidden
- `1484:15631` erro · imagem grande demais, `1484:15706` erro · tipo não suportado, `1484:15781` erro · sem permissão, `1484:15856` erro · desconhecido: the inline message between the identity and Sair
- `1484:15931` offline: the offline banner of the shell, the cached name and email, both images fallen back
- `1484:16023` offline · falha no envio: the network message
- `1484:16121` visitante: both edit controls disabled (not reachable by navigation, drawn for the test of #574)
- `1484:16195`, `1484:16273` tema Light: padrão, erro · imagem grande demais

Medium and expanded, page "05 · Telas Tablet (App)", section `1486:9852`:

- Medium (834×1194), pushed, content in the detail card: `1486:9854` padrão, `1486:9940` carregando, `1486:10011` vazio, `1486:10094` erro · imagem grande demais, `1486:10182` offline, `1486:10277` folha · alterar imagem do banner
- Expanded (1194×834), the profile in the detail pane beside the settings list (`USER-R3`; list 400 dp, detail card up to 720 dp): `1486:10387` padrão, `1486:10550` carregando, `1486:10701` vazio, `1486:10861` erro · imagem grande demais, `1486:11029` offline, `1486:11204` folha · alterar foto de perfil
- Not drawn on tablets: the uploading states, the other failure messages and the guest; they follow the compact frames inside the same column.

### Layout
- A shell sub-page. One column of 432 dp at most, centred, at the top of the page (compact), of the detail card (medium) or of the detail pane under its heading "Meu Perfil" (expanded). At 390 dp the column is 342 dp wide.
- Header 192 dp: the banner (column width × 140 dp, `radius/lg`) and the 96 dp avatar centred on its lower edge inside a 104 dp `color/app-background` circle. Then the name and the email (`space/lg` under the header, `space/sm` apart), the message when there is one, and Sair; the groups are `space/2xl` apart.
- The sheet is full width at compact and 640 dp, centred at the bottom edge, from medium up.
- The tallest compact column (two-line message) is 438 dp in the 604 dp of the page, so no frame scrolls; a shorter window scrolls the column.

### Copy (string resources of the module)

All of it exists in `android-native/features/profile/src/main/res/values*/strings.xml`, except Sair, the guest name and the offline banner, which are shared strings (v0.4.1 `commonLogout`, `commonGuest`, `offlineBannerMessage`). No new copy.

| Key | English | Portuguese |
|---|---|---|
| `profile_user_me_title` (top bar, pane heading) | My Profile | Meu Perfil |
| `profile_user_image_edit_avatar` (accessible name of the avatar, sheet title) | Change profile photo | Alterar foto de perfil |
| `profile_user_image_edit_banner` (tooltip of the banner button, sheet title) | Change banner image | Alterar imagem do banner |
| `profile_user_image_source_gallery`, `profile_user_image_source_camera` | Choose from gallery, Take a photo | Escolher da galeria, Tirar uma foto |
| `profile_user_image_error_too_large` | This image is too large. The limit is %1$d MB. | Esta imagem é grande demais. O limite é %1$d MB. |
| `profile_user_image_error_type` | Use a PNG, JPEG or WebP image. | Use uma imagem PNG, JPEG ou WebP. |
| `profile_user_image_error_forbidden` | You don't have permission to change this image. | Você não tem permissão para alterar esta imagem. |
| `profile_user_image_error_network` | Could not upload the image. Check your connection and try again. | Não foi possível enviar a imagem. Verifique sua conexão e tente novamente. |
| `profile_user_image_error_unknown` | Something went wrong with this image. Please try again. | Algo deu errado com esta imagem. Tente novamente. |
| v0.4.1 `commonLogout` | Sign Out | Sair |
| v0.4.1 `commonGuest` | Guest | Visitante |
| v0.4.1 `offlineBannerMessage` | Offline: showing saved data | Offline: mostrando dados salvos |

At 342 dp the too-large, forbidden, unknown and network messages take two lines and the type message one; at 432 dp the too-large message takes one. The limit and "MB" are joined by a no-break space, so the unit never starts a line (the string resource should use one).

### Components and tokens
- `App/Organism/Shell/Barra superior` (Stacked), `App/Organism/Shell/Barra inferior`, `App/Organism/Shell/Trilho de navegação`, `App/Molecule/Lista/Item` and `App/Molecule/Perfil/Cartão` (the expanded list), `Core/Atom/Avatar/Perfil` (96 dp; Image, Fallback, Guest), `App/Atom/Imagem/Placeholder` State=Loaded (the banner picture), `Core/Atom/Botão ícone` (Plain; Default, Disabled) with `Core/Atom/Ícone/edit-2`, `Core/Atom/Botão` Outline Danger, `App/Atom/Esqueleto` (Block, Text line), `App/Atom/Indicador de carregamento` (Default, Large), `App/Molecule/Livro/Ação rápida` (the sheet rows, icons `image` and `smartphone`), `App/Molecule/Aviso/Banner offline`, `App/Atom/Barra de status`, `App/Atom/Barra de gestos`.
- Local frames, not components: `cabeçalho` (the banner with the avatar over it), `botão · alterar banner` (the backing of the icon button), `selo de edição` (the disc on the avatar), `escurecimento` (the upload overlay), `esqueleto do avatar`, `folha · origem da imagem` (the sheet shell) with its `scrim`, and `mensagem do formulário · erro` (#405).
- Text styles: `Título/2`, `Título/3`, `Corpo/Padrão`, `Corpo/Pequeno`, `Interface/Título`, and those of the components. Besides the tokens above: `color/secondary`, `color/border`, `color/overlay`, `color/context-menu-bg`, `color/danger`, `color/danger-10`, `color/danger-40`, `color/warning`, `color/warning-15`, `color/text-10`, `radius/md`, `radius/lg`, `radius/xl`, `space/sm`, `space/lg`, `space/2xl`, `Vidro/Overlay`.

### Accessibility
- The avatar is one button named "Alterar foto de perfil" (`USER-A1`), 96 dp; the disc on it is decoration. The banner button is 48 dp with the tooltip "Alterar imagem do banner", and the banner image is excluded from semantics (`USER-A2`).
- While an image uploads, its overlay is a live region with a label (`USER-A1`, `USER-G5`): the avatar and the banner alike. The inline message is a live region and does not rely on colour: it has text and an icon.
- Sair is named by its text (`USER-A4`). It is `color/danger` on `color/app-background` with a `color/danger-40` outline: the pairs of `figma-contrast` (below 4.5:1 in Light).
- The email is `color/text-secondary` on `color/app-background`: the pairs of `figma-contrast` (3.0:1 in Dracula, 3.6:1 in True-dark, 4.3:1 in Light).
- The skeleton is `color/text-10` (decorative); the loading state should be announced once by the page, not by each block.
- The edit glyph is `color/text` on the opaque `color/secondary` backing, so it does not depend on the banner picture. The 1 dp `color/border` outline is decoration.
- Touch targets: the avatar 96 dp, the banner button 48 dp, Sair 48 dp, the sheet rows 56 dp.

### Open
- Sair is drawn for the guest as v0.4.1 showed it; the guard (#408) keeps a guest off the page, so #574 does not decide what it does there.
- Whether the avatar and the banner show offline depends on what the image cache of `images` holds; the offline frames draw neither.
- No frame shows both images uploading at once; each follows its own frame.
- The picture of the banner is cropped to the 140 dp strip (fill, centred); a way to choose the crop is not designed (`USER-G1` is deferred).
- Component gaps found while drawing are on #386 (see "Profile states (#414)" in DESIGN.md).
