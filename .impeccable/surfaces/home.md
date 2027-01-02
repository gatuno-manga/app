# Surface: Home

Anchors a single app surface for `/impeccable critique` and related commands. Facts come from the Gatuno Figma file (page "04 · Telas Mobile (App)", file key `QlUrvomONqwfefHCwTg0Hh`) and the repo; nothing here is new design. Token keys refer to `.impeccable/design.json`.

## Route
- Figma: /home — compacto; current frames in the section "Home · estados — /home (#440)"
- Code: `/home` (module `home`, rows `HOME-*`)

## Figma frames

Lines and sections marked archived are old drawings, moved in #1000 to the page "Arquivo · Telas do app antes da v1.0.0". Build from the newer frames.
- `913:1380` /home — mobile (archived)
- `1112:8067` /home — mobile · visitante (the second action is `Core/Atom/Avatar/Perfil` State=Guest: a user icon with no circle) (archived)
- `1114:9063` /home — mobile · offline (#260; the call-to-action card `1114:9166` disabled, with its offline note) (archived)
- The drawer variant `913:1538` was removed in #169. Frames carry `App/Organism/Shell/Barra superior` Type=Root with Show logo=True and `App/Organism/Shell/Barra inferior` since #170.
- These are the older drawing, kept. The frames of issue #440 below ("Compose frames") are the reference for the Compose screen (#442) where they differ: one action in the top bar, three horizontal rows, no progress badge, and every state.

## Figma components used
- `App/Organism/Shell/Barra superior` (Type=Root, Show logo=True: logo, search and an avatar action, `Core/Atom/Avatar/Perfil` State=Guest for guests) → `HomeAppBar` (shared top bar from #251). The avatar action opens the merged profile and settings screen (see `settings.md`).
- `App/Organism/Shell/Barra inferior` (Items=3: Início selected, Biblioteca, Livros) → `AppBottomNavBar`
- `Core/Organism/Home/Destaque` → `FeaturedCarousel`
- `Core/Molecule/Seção/Cabeçalho` → `HomeSectionHeader`
- `Core/Molecule/Livro/Card` → `features/books/presentation/components/molecules/`
- `Web/Organism/Shell web/Menu lateral` is web only; the app has no drawer.

## Code
Kotlin module `android-native/features/home` (its Rust crate, when it has one, is `crates/features/home`). The behaviour to match is `docs/parity/home.md` (rows `HOME-*`); the frames above are the visual source of truth. Shared atoms and molecules come from `android-native/design-system` (once #586 lands).


## Tokens used
- `color/app-background`
- `color/text`
- `color/text-secondary`
- `color/primary`
- `color/border`
- `color/context-menu-bg`
- `Título/2`
- `Título/3`
- `Corpo/Padrão`
- `Interface/Rótulo`
- `Interface/Botão`
- `radius/md`
- `Vidro/Médio`
- `Vidro/Painel`
- `Interface/Legenda`
- `color/secondary`
- `color/secondary-60`
- `color/text-muted`
- `color/text-10`
- `color/on-primary`
- `color/warning`
- `color/warning-15`
- `Corpo/Pequeno`
- `Corpo/Grande`
- `radius/lg`
- `radius/pill`
- `space/sm`
- `space/md`
- `space/lg`
- `space/2xl`

## States in Figma
- Default: featured carousel (`Core/Organism/Home/Destaque`, 620 dp) then three sections, the first being continue-reading with a horizontal list of `Core/Molecule/Livro/Card` (140×295), then the requests `App/Molecule/Cartão de chamada` (#260).
- Signed-in, guest and offline variants (`913:1380`, `1112:8067`, `1114:9063`), each ending in the requests card (#260); no drawer (removed in #169). Book detail opened from here keeps the Início tab selected.
- Loading, empty, error, offline, hidden row and failed refresh: drawn by #440, see "Compose frames (issue #440)".

## Accessibility
- Figma has no annotations; check tap target size of header icons and carousel contrast over cover art manually.

## Tablet frames (issue #171)

Page "05 · Telas Tablet (App)" (`1100:8297`), window size classes in DESIGN.md (Layout).

- Medium 834×1194: `1101:469` /home — tablet médio. Expanded 1194×834: `1101:625` /home — tablet expandido.
- Components: `App/Organism/Shell/Trilho de navegação` (`1112:9248`, 80 dp, three destinations, replaces the bottom bar from 600 dp up) with Início selected; `App/Organism/Shell/Barra superior` Root with Show logo=True across the content width, with the profile avatar (`Core/Atom/Avatar/Perfil`) in the last action slot (opens the merged profile and settings screen); `Core/Organism/Home/Destaque` Platform=Tablet (`1100:8359`) capped at 360 dp; `Core/Molecule/Seção/Cabeçalho`; `Core/Molecule/Livro/Card` Grade in rows of 4 (medium) or 6 (expanded) cards.
- Layout rules: see DESIGN.md Layout, "Window size classes and tablets". Remaining gap: Figma insets the carousel with 24 dp side margins from medium up, v0.4.1 drew it full width (#316).
- The #171 frames do not draw the requests call-to-action card or the loading, empty and error states; the tablet frames of #440 do (see "Compose frames (issue #440)").

## Gaps (Figma vs code)
- Frame `913:1380` draws `App/Organism/Shell/Barra superior` (logo, search, avatar; 64 dp, hides on scroll) and `App/Organism/Shell/Barra inferior` (80 dp, labels, three tabs); v0.4.1 had a 48 dp icons-only bar with Home, Books and Settings (gap `navigation-shell-code-differences`). `Core/Molecule/Seção/Cabeçalho` shows "Ver tudo" on "Continue a sua leitura", opening `/latest-reads`.
- Book requests: the call-to-action card stays on Home and the merged profile and settings screen gets a row for `/requests`. The phone frames draw the card (`App/Molecule/Cartão de chamada`, wrapper `home-cta · pedidos de livros`, 16 dp inset, after the last book row) since #260: signed in with the button "Pedidos de Livros" (`1114:9091`), guest with "Faça Login para Solicitar" (`1114:9101`) and offline (`State=Disabled`, `Note=Yes`; `1114:9166`). Copy follows the Portuguese string resources (v0.4.1 keys `homeCta*` and `bookRequestsTitle`). The icon library has no `library_add` or login icon, so both buttons show `Core/Atom/Ícone/plus`.

## System bars (issue #232)

Rules in DESIGN.md (Layout, "System bars, edge to edge and immersive reading"). `913:1380` and its states carry the status bar and gesture bar overlays; the top bar fill extends under the status bar (24 dp more padding on top, 24 dp at the bottom). The carousel is below the top bar, so it is not a status bar hero. `1158:10002` is the Light sample with dark status bar icons.

- #437: `Core/Molecule/Livro/Card` gained State (Default, Pressed, Focused, Skeleton, Image error) and a type badge; the cards of this surface keep Type=Grid State=Default. Frames of the states: section "Livros · card, capa e linha (#437)" (see `books-list.md` and DESIGN.md).

## Compose frames (issue #440)

Every state the Compose home screen (#442) shows, over the home object of #441, in two sections named "Home · estados — /home (#440)". Rules and the state table are in DESIGN.md ("Home states (#440)"). Frames only: built from existing components, every fill, stroke, text style and effect that the frames add is bound; no token or component was added or changed. Each frame is the whole window at one scroll position; the layer `página (rolagem vertical)` holds the whole page. Layer names and the copy in the frames are Portuguese; the table under "Copy" has both languages.

Compact, page "04 · Telas Mobile (App)", section `2054:18649` (390×844):

- Default (row 1)
  - `2054:18651` padrão (com conta): the top of the page, the carousel fills the content area
  - `2061:18785` padrão · rolado até as linhas: "Continue a sua leitura" (no "Ver tudo") and "Atualizações Recentes"
  - `2061:18978` padrão · rolado até o fim: "Novidades no Gatuno" and the call to action "Pedidos de Livros"
  - `2061:19167` visitante · rolado até as linhas: the guest avatar, no "Continue a sua leitura"
  - `2061:19325` visitante · rolado até o fim: the call to action "Faça Login para Solicitar"
  - `2061:19483`, `2061:19681` tema Light: the top and the rows, dark status bar icons
- Loading and covers (row 2)
  - `2061:19879` carregando (primeira carga): the carousel skeleton
  - `2061:20075` carregando · rolado até as linhas: skeleton cards under the real headings
  - `2061:20271`, `2061:20539` capas carregando (blurhash): the carousel cover and the cards while their image loads
  - `2061:20804`, `2061:21023` capa com erro: the "Imagem indisponível" tile in the carousel and in a card
- Carousel and rows (row 3)
  - `2074:20521` destaque · título longo, slide 3 de 3: a two-line title with an ellipsis, three dots, the third current
  - `2074:20718` destaque · um slide só: no indicator
  - `2074:20907` linha oculta: signed in with no reading in progress, the carousel is followed by "Atualizações Recentes"
  - `2074:21063` falha ao atualizar: the books kept, the line with "Tentar novamente" under the heading
  - `2074:21257` falha ao atualizar · tentando de novo: the action busy
- Page states (row 4)
  - `2074:21454` vazio (servidor sem livros): the empty message over the call to action
  - `2074:21538` erro (nada para mostrar): the error view with "Tentar novamente"
  - `2074:21616`, `2074:21804`, `2074:21992` offline · com livros salvos: the top, the rows (two saved continue reading books, one cover not on the device) and the end (the call to action disabled with its note), the banner above the bottom bar
  - `2074:22180`, `2074:22254` offline · nada salvo: the offline view, idle and while the retry runs

Medium and expanded, page "05 · Telas Tablet (App)", section `2084:15226`:

- Medium (834×1194): `2084:15228` padrão, `2084:15424` rolado até o fim, `2084:15612` visitante · rolado até o fim, `2084:15772` carregando, `2084:15967` falha ao atualizar, `2084:16160` vazio, `2084:16247` erro, `2084:16324` and `2084:16523` offline · com livros salvos (top, end), `2084:16710` offline · nada salvo
- Expanded (1194×834): `2084:16783` padrão, `2084:17013` rolado até o fim, `2084:17243` visitante · rolado até o fim, `2084:17428` carregando, `2084:17671` falha ao atualizar, `2084:17906` vazio, `2084:17987` erro, `2084:18058` and `2084:18273` offline · com livros salvos (top, end), `2084:18488` offline · nada salvo
- Not drawn on tablets: the cover states, the carousel variants, the hidden row of a signed-in person, the busy retry and the Light frames; they follow the compact frames.

### Layout
- Content area between the bars: 652 dp at compact (618 dp with the offline banner), 1082 dp at medium, 722 dp at expanded.
- Page: carousel, up to three rows, call to action; `space/2xl` between blocks and at the end. Side padding: none around the compact carousel, `space/lg` around the rest at compact, `space/2xl` around everything from medium up.
- Carousel: 620 dp at compact (Platform=Mobile), 360 dp from medium up (Platform=Tablet). Title two lines at most, description four (compact) or three (medium, expanded).
- Row: heading (`Título/3` at compact, `Título/2` above), then `space/lg` (compact) or `space/md`, then the cards. Compact cards are 140×252 dp (cover 140×210), `space/md` apart, and the row runs off the right edge. Medium shows four cards and expanded six, `space/lg` apart, about 164 dp wide and 289 dp tall.
- A hidden section leaves no gap. The failed refresh line adds one 48 dp row (and its `space/lg` or `space/md`) under the heading.
- Call to action: page width at compact, 720 dp at most and centred above it.
- Empty, error and "offline, nothing saved" are centred in the content area.
- What a window shows without scrolling: compact, the carousel only (the next heading starts 8 dp above the bottom bar); medium, the carousel and two rows; expanded, the carousel and one row.

### Copy (string resources)

Existing keys are in `android-native/features/home/src/main/res/values*/strings.xml`, `.../design-system/src/main/res/values*/` (`offline_*`, `error_retry`, `common_image_unavailable`) and `.../features/book-requests/` (the v0.4.1 texts). The rows from `home_home_refresh_failed` on, `home_home_view_all_of` and `home_home_cta_button` were added by #442.

| Key | English | Portuguese |
|---|---|---|
| `home_home_featured_read_now` | Read now | Ler agora |
| `home_home_continue_reading_title` | Continue reading | Continue a sua leitura |
| `home_home_latest_updates_title` | Latest Updates | Atualizações Recentes |
| `home_home_recently_added_title` | New on Gatuno | Novidades no Gatuno |
| `home_home_view_all` | View all | Ver tudo |
| `home_home_view_all_of` (not drawn, TalkBack, `HOME-A3`) | View all, %1$s | Ver tudo, %1$s |
| `home_home_cta_title` | Can't find what you're looking for? | Não encontrou o que procura? |
| `home_home_cta_description` | Request a new book to be added to our collection. We'll review it as soon as possible. | Solicite a adição de um novo livro ao nosso acervo. Avaliaremos o mais breve possível. |
| `home_home_cta_button` (signed in), `home_home_cta_sign_in_button` (guest) | Book Requests, Sign In to Request | Pedidos de Livros, Faça Login para Solicitar |
| `home_home_cta_offline_note` | Available when you're back online. | Disponível quando você estiver online de novo. |
| `offline_banner_message` | Offline: showing saved data | Offline: mostrando dados salvos |
| `offline_empty_title`, `offline_empty_message` | You're offline; This isn't saved on this device yet. It loads once the server is reachable again. | Você está offline; Isto ainda não está salvo neste aparelho. Vai carregar quando o servidor voltar a responder. |
| `error_retry` | Retry | Tentar novamente |
| `common_image_unavailable` | Image unavailable | Imagem indisponível |
| `home_home_refresh_failed` | Could not refresh this list. | Não foi possível atualizar esta lista. |
| `home_home_empty` | There are no books on this server yet. | Ainda não há livros neste servidor. |
| `home_home_load_failed` | Could not load the books. | Não foi possível carregar os livros. |
| `home_home_featured_slide` (not drawn, TalkBack, `HOME-G5`: position, count, title) | Featured, %1$d of %2$d, %3$s | Destaque, %1$d de %2$d, %3$s |
| `home_home_indicator` (not drawn, TalkBack, `HOME-G5`) | Slide %1$d of %2$d | Slide %1$d de %2$d |

At 358 dp the failed refresh message takes two lines beside its action and one line from medium up; "Atualizações Recentes" takes one line in `Título/3` and two in `Título/2`, which is why compact uses `Título/3`.

### Components and tokens
- Shell: `App/Organism/Shell/Barra superior` (Root, Show logo=True, one action: `Core/Atom/Avatar/Perfil` 24 dp, Image or Guest), `App/Organism/Shell/Barra inferior`, `App/Organism/Shell/Trilho de navegação`, `App/Atom/Barra de status`, `App/Atom/Barra de gestos`, `App/Molecule/Aviso/Banner offline`.
- Content: `Core/Organism/Home/Destaque` (Mobile, Tablet), `Core/Molecule/Seção/Cabeçalho`, `Core/Molecule/Livro/Card` Type=Grid (Default, Skeleton, Image error), `Core/Atom/Livro/Capa` (Loading, Error), `App/Atom/Imagem/Placeholder` (Loading), `App/Atom/Esqueleto`, `App/Molecule/Cartão de chamada` (Note=No Default, Note=Yes Disabled), `Core/Atom/Botão` (Text, Primary: Default and Loading), `App/Molecule/Vista vazia`, `App/Molecule/Vista de erro`, `App/Molecule/Vista offline` (Idle, Busy), `Core/Atom/Ícone/book`.
- Local frames, not components: `destaque` (the instance with what is laid over it), `destaque · esqueleto`, `indicador do carrossel (local)`, `aviso da seção · falha ao atualizar`, `linha (rolagem horizontal)`, `página (rolagem vertical)`.
- Image atom (#396): the card cover is `ImageStyle.sized` at the card width and a 2:3 ratio with `radius/lg`; the carousel cover is 150×225 dp (compact) or 160×240 dp. Loading is the blurhash, or the skeleton colour without one, under the 24 dp indicator; a failure is the "Imagem indisponível" tile.
- Text styles: `Título/2`, `Título/3`, `Corpo/Grande`, `Corpo/Padrão`, `Corpo/Pequeno`, `Interface/Botão`, `Interface/Rótulo`, `Interface/Legenda`. Colours: `color/app-background`, `color/text`, `color/text-secondary`, `color/text-muted`, `color/text-10`, `color/primary`, `color/on-primary`, `color/secondary`, `color/secondary-60`, `color/border`, `color/context-menu-bg`, `color/warning`, `color/warning-15`. Spacing and shape: `space/sm`, `space/md`, `space/lg`, `space/2xl`, `radius/lg`, `radius/pill`; effect `Vidro/Painel` (the carousel panel).

### Accessibility
- Every book card, each "Ver tudo", "Ler agora", the retry and the call to action is one TalkBack item with a click action (`HOME-A3`). "Ver tudo" is drawn as a 17 dp text: #442 gives it a 48 dp target (the text button of the design system), and names the section in its label ("Ver tudo, Atualizações Recentes").
- Carousel (`HOME-G5`, `HOME-A1`, `HOME-A2`): each slide announces its position and the count before its title; the indicator has a label and is not a set of buttons. Auto-advance is off with TalkBack and with animations removed, so the frames are also what such a person sees at rest.
- The failed refresh line, the empty message and the error view are live regions; the offline banner is the shell's (`HOME-A6`). The disabled call to action keeps its note as the reason (`HOME-O3`).
- Section headings are headings. Skeletons are not announced item by item: the section says it is loading.
- Contrast, from `figma-contrast`: the carousel description is `color/text-secondary` on the glass panel over cover art, the "Ver tudo" and retry labels are `color/primary` on `color/app-background` (3.5:1 in Light), the failed refresh message is `color/text-secondary` (3.0:1 in Dracula, 3.6:1 in True-dark, 4.3:1 in Light), and the type badge is `color/on-primary` on `color/primary` (4.8:1 or more in every theme since #968). In Light the carousel fades to dark navy at its lower edge (a raw gradient in the component, reported on #386).
- Font scale: the title area of a card always holds two lines (#438), so a row keeps one height; the carousel text is capped by lines, not by height.

### Open
- At 390×844 the carousel (620 dp) leaves 32 dp of the content area, so the first heading starts 8 dp above the bottom bar and no card is visible before a scroll. 620 dp is the height of the component and of "Window size classes and tablets", so it is kept here; a carousel of about 588 dp (the four-line description leaves the room) would show the next heading whole. The owner decides; the frames change only in the first screenful.
- The page error is this issue's reading of `HOME-G3`: #441 reports a typed error per section and calls an empty section that is not loading hidden. The screen shows the error view when latest updates and recently added both carry an error and have no book, and the empty message when every section is hidden, the server answered and no section has an error. If #441 exposes this as one page state instead, the frames stay the same.
- A section that failed on its first load while another loaded has no retry of its own: it is hidden (`HOME-C10`), and the next reload (a reconnect, a sign-in change, a retry from another section's line) loads it. Drawing its heading with the retry line and no row is the alternative; #441 would have to stop calling it hidden.
- The empty state is drawn for a signed-in person; for a guest only the label of the call to action changes.
- "Offline, nothing saved" is drawn without the shell banner, as the load failure of `/settings/mfa` (#410): the banner says saved data is shown, and none is. #388 owns the banner.
- The retry of a failed refresh reloads the home (the object of #441 has reload and Retry, not a command per section), so the busy state is drawn on the line that was tapped only.
- Component gaps found while drawing are on #386 (see "Home states (#440)" in DESIGN.md).

## Folded surface: Latest reads

Anchors a single app surface for `/impeccable critique` and related commands. Facts come from the Gatuno Figma file (page "04 · Telas Mobile (App)", file key `QlUrvomONqwfefHCwTg0Hh`) and the repo; nothing here is new design. Token keys refer to `.impeccable/design.json`.

### Latest reads: Route
- Figma: /latest-reads — compacto
- Code: no route (`/latest-reads` is not a route of the v0.4.1 release; see `docs/parity/home.md`)

### Latest reads: Figma frames
- `926:7037` /latest-reads — compacto
- `926:7198` /latest-reads — compacto · vazio

### Latest reads: Figma components used
- `App/Organism/Shell/Barra superior` Type=Stacked (back, "Últimas leituras", search, more) and `App/Organism/Shell/Barra inferior` with Início selected, since the screen is pushed from "Ver tudo" on Home (#169, #170; code in #251 and #172)
- `App/Molecule/Página/Cabeçalho` (#265, `1125:8991`): the "Capítulos que você leu recentemente" header with the visibility button; `App/Molecule/Vista vazia` (#265, `1124:9491`): the empty history
- `Core/Molecule/Histórico/Data` → date group header
- `Core/Molecule/Histórico/Item` → history entry
- `Core/Molecule/Histórico/Capítulo`
- `Core/Atom/Leitor/Botão ícone`
- `Core/Atom/Botão` → empty-state action
- `Core/Atom/Ícone/clock` → empty-state icon

### Latest reads: Code
Kotlin module `android-native/features/home` (its Rust crate, when it has one, is `crates/features/home`). The behaviour to match is `docs/parity/home.md` (rows `HOME-*`); the frames above are the visual source of truth. Shared atoms and molecules come from `android-native/design-system` (once #586 lands).


### Latest reads: States in Figma
- History list grouped by date (3 groups, 4 items).
- Empty state, frame `926:7198`.
- Web only: sensitive content visible, loading.

### Latest reads: Accessibility
- Not audited.

### Latest reads: Tablet frames (issue #171)

Page "05 · Telas Tablet (App)" (`1100:8297`), window size classes in DESIGN.md (Layout).

- Medium: `1107:10039` and `1107:10399` (vazio). Expanded: `1107:10198` and `1107:10452` (vazio).
- Components: `App/Organism/Shell/Trilho de navegação` (`1112:9248`, 80 dp, three destinations, replaces the bottom bar from 600 dp up) with Início selected (the screen opens from "Ver tudo" on Home); `App/Organism/Shell/Barra superior` Stacked; `Core/Molecule/Histórico/Item` Layout Mobile in 2 (medium) or 3 (expanded) columns under date headings; `Core/Atom/Botão` and `Core/Atom/Ícone/clock` in the empty state.
- Reference for #132; no code task in #168 builds it.

### Latest reads: Gaps (Figma vs code)
- Surface is designed in Figma but has no route.
- Mobile has no loading or sensitive-visible frame (web does).
