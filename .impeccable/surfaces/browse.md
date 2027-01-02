# Surface: Books list

Anchors a single app surface for `/impeccable critique` and related commands. Facts come from the Gatuno Figma file (page "04 · Telas Mobile (App)", file key `QlUrvomONqwfefHCwTg0Hh`) and the repo; nothing here is new design. Token keys refer to `.impeccable/design.json`.

## Route
- Figma: /books — compacto (grade, filtros avançados, lista); current frames in the section "Livros · estados — /books (#444)"
- Code: `/books` (module `books`, rows `BOOK-*`)

## Figma frames

Lines and sections marked archived are old drawings, moved in #1000 to the page "Arquivo · Telas do app antes da v1.0.0". Build from the newer frames.
- `922:1714` /books — mobile · grade (control row, loading footer; no pagination) (archived)
- `922:1888` /books — mobile · filtros avançados (folha · com seleções) (archived)
- `922:2215` /books — mobile · lista (control row, load-more error footer with retry) (archived)
- `1150:13198` /books — mobile · filtros avançados (folha · vazio) (archived)
- `1150:13441` /books — mobile · filtros avançados (folha · rolada): the tag list scrolled, header and "Aplicar" stay (archived)
- `1150:13048` /books — mobile · filtros ativos: filter button with the count badge, removable chips under the row (archived)
- `1150:13697` /books — mobile · ordenação (folha) (archived)
- `1150:13921` /books — mobile · opções de visualização (folha) (archived)
- `1112:8121` /books — compacto · barra recolhida (the Root bar with the search row scrolled away; since #266 the bar is the same 64 dp row as every Root)

- These are the older drawings (#228), kept. The frames of issue #444 below ("Compose frames") are the reference for the Compose screen (#446) where they differ: one action in the top bar, the current sort as a label in the control row in place of the source selector, 2:3 covers, an authors group in the filters, and every state.

## Figma components used
- `App/Organism/Shell/Barra superior` Type=Root with search (one 64 dp row with the title, the shuffle and random-book actions and the avatar, then the search field on its own row; 120 dp) and `App/Organism/Shell/Barra inferior` with Livros selected (#169, #170; code in #251 and #172)
- `App/Molecule/Ordenação/Seletor` (#265, `1124:9594`): no longer on the phone frames since #228 (the sort opens a sheet); the component stays for other frames
- Control row (#228): `Core/Molecule/Seletor cíclico/Fonte` on the left; sort, view options and filters as three `Core/Atom/Leitor/Botão ícone` (icons `arrow-up-down`, `sliders-horizontal`, `filter`) on the right; the filter button is Style=Primary with an 18 dp count badge when filters apply
- Sheets (#228): glass panel cloned from the book options sheet; `App/Molecule/Rádio/Item` rows (sort); `Core/Molecule/Seletor cíclico/Visualização` and a local four-segment columns selector (view options); `Core/Organism/Livros/Filtros avançados` Platform=Mobile in a scrolling region with its footer hidden, "Limpar" `Core/Atom/Botão` Text and a sticky "Aplicar" `Core/Atom/Botão` Primary (filters)
- Load-more footer (#228): `App/Atom/Indicador de carregamento` Small, or a message with `Core/Atom/Botão` Outline "Tentar novamente"
- `Core/Atom/Botão` → search/filter actions
- `Core/Molecule/Seletor cíclico/Fonte` → source selector
- `Core/Molecule/Seletor cíclico/Visualização` → `BooksViewModeSelector` (grid / list / covers; built on `shared/components/molecules/app_icon_segmented_control.dart`). inside the view options sheet in Figma and in code since #229
- `Core/Organism/Livros/Filtros avançados` → `features/books/presentation/components/`
- `Core/Atom/Filtro/Ativo` → `BooksFilterChip`, laid out by `molecules/books_active_filters.dart` (tag and author names come from `BooksViewModel.filterLabels`)
- Control row → `BooksControlsRow` (sort, view options and filter atoms; filter has the count badge); sort sheet → `BooksSortSheet`; load-more error → `BooksLoadMoreError`
- `Core/Molecule/Livro/Card` → `BookCard` (grid, title below the cover), `molecules/book_cover_card.dart` (cover mode, title over the art), `molecules/book_list_item.dart` (list)
- `Core/Atom/Paginação/Página` → no code since #229 (`pagination.dart` was removed; infinite scroll on every window size); the tablet frames of #171 and #437 still draw it, the frames of #444 below do not (#324 is absorbed)

## Code
Kotlin module `android-native/features/books` (its Rust crate, when it has one, is `crates/features/books`). The behaviour to match is `docs/parity/books.md` (rows `BOOK-*`); the frames above are the visual source of truth. Shared atoms and molecules come from `android-native/design-system` (once #586 lands).


## Tokens used
- `color/app-background`
- `color/text`
- `color/primary`
- `color/primary-15`
- `color/border`
- `Título/3`
- `Interface/Botão`
- `Interface/Legenda`
- `radius/md`
- `radius/xl`
- `color/overlay`
- `color/context-menu-bg`
- `color/primary-40`
- `color/text-secondary`
- `Corpo/Pequeno`
- `Corpo/Padrão`
- `Corpo/Grande`
- `Interface/Rótulo`
- `color/secondary`
- `color/text-muted`
- `color/text-10`
- `color/on-primary`
- `color/warning`
- `color/warning-15`
- `radius/lg`
- `radius/pill`
- `space/sm`
- `space/md`
- `space/lg`
- `space/2xl`
- `Vidro/Overlay`
- `Vidro/Dropdown`

## States in Figma
- Grid (loading footer), list (load-more error with retry), filter sheet (empty, with selections, scrolled), sort sheet, view options sheet, filters applied (badge and chips). Dark first; Light, True-dark, Dracula and Slate checked on the sheets and the list.
- Web only: no results, filter combinations (`919:3451` section). Cover mode is drawn on web only (`920:5249`) but the mobile selector carries the segment, so the Compose build implements it on mobile too.

## Accessibility
- #228 surfaces (not measured here): the selected columns segment is `color/text` and a check on `color/primary-40`, the sort rows reuse the `App/Molecule/Rádio/Item` pairs, and the filter button in Style=Primary repeats the `color/primary` fill pairs, all listed under `figma-contrast` in DESIGN.md; the count badge is `color/app-background` on `color/text`. Icon buttons are 44 dp, the control row 46 dp.
- Selected view-selector glyph is `color/on-primary` on `color/primary` (4.8:1 or more in every theme since #968); selection also reads from the tile fill.
- Selector tiles are 36 dp (Figma size), like the tablet pagination buttons.

## Tablet frames (issue #171)

Page "05 · Telas Tablet (App)" (`1100:8297`), window size classes in DESIGN.md (Layout).

- Grid: `1103:680` medium, `1103:873` expanded. List: `1103:1035` medium, `1103:1210` expanded. Filters: `1103:1424` medium (bottom sheet, 640 dp at most, centered), `1103:1607` expanded (modal side sheet, 360 dp, from the right).
- Components: `App/Organism/Shell/Trilho de navegação` (`1112:9248`, 80 dp, three destinations, replaces the bottom bar from 600 dp up) with Livros selected; `App/Organism/Shell/Barra superior` Root with search with the profile avatar in the third action slot; `Core/Molecule/Seletor cíclico/Visualização`, `Core/Atom/Paginação/Página`, `Core/Atom/Botão` Outline "Filtros"; `Core/Molecule/Livro/Card` Grade (4 columns medium, 6 expanded, minimum 160 dp) or Lista (2 and 3 columns, minimum 320 dp); `Core/Organism/Livros/Filtros avançados` Platform=Mobile inside the sheets.
- Side sheet layout (#278): the sheet's inner frame is the sheet's 832 dp height (it was 990 dp and clipped the footer). Title fixed at the top, the filters card `Core/Organism/Livros/Filtros avançados` in a scrolling region (`filtros (rolagem)`, vertical overflow, 684 dp) and a `Core/Atom/Botão` "Aplicar Filtros" pinned below, as the code pins its `AppButton`. The organism's own footer button is hidden in this instance so the button is not drawn twice. The medium bottom sheet frame `1103:1424` was not touched (its content fits).
- Not drawn in #171: loading and empty states, and the frames keep the pagination and the inline view selector. The tablet frames of #444 replace them as the reference (see "Compose frames (issue #444)").

## Gaps (Figma vs code)
- The #228 frames have no empty or no-results frame (web has `920:5605`); #444 draws both.
- Cover view mode is drawn on web only; the mobile implementation (issue #6) reuses the web card.
- The phone frames no longer draw the random-book actions as a body row: shuffle and dice stay in the Root top bar.

- #437 state frames (section "Livros · card, capa e linha (#437)", phone `1165:15868`, tablets `1165:18030`): see "Book card, cover and list row (#437)" in DESIGN.md. Phone grade `1165:15869` default, `1165:15944` carregando, `1165:16080` capa com erro, `1165:16216` erro, `1165:16299` atualizando, `1165:16378` folha de ações; lista `1165:16485` default and `1165:16561` carregando. Tablet médio grade `1165:18031`, `1165:18106`, `1165:18271`, `1165:18354`, `1165:18433`, lista `1165:18540`, `1165:18615`; expandido grade `1165:18789`, `1165:18863`, `1165:19027`, lista `1165:19109`, `1165:19181`.

## Compose frames (issue #444)

Every state the Compose books list (#446) shows, over the books list object of #445 (query, paging, sort), #577 (filters, layout, launch intent) and #578 (offline), in two sections named "Livros · estados — /books (#444)". Rules and the state table are in DESIGN.md ("Books list states (#444)"). Frames only: built from existing components, every fill, stroke, text style and effect that the frames add is bound; no token or component was added or changed. Each frame is the whole window at one scroll position; the layer `página (rolagem vertical)` holds the whole page. Every frame sets the Dark mode itself (the phone page defaults to True-dark), except the Light sample. Layer names and the copy in the frames are Portuguese; the table under "Copy" has both languages.

Compact, page "04 · Telas Mobile (App)", section `2386:21820` (390×844):

- List and controls (row 1)
  - `2398:22001` padrão (grade): the control row and the two-column grid
  - `2398:22137` rolado até o fim · carregando mais: the footer while the next page loads
  - `2398:22276` rolado até o fim · falha ao carregar mais: the footer with "Tentar novamente"
  - `2398:22419` lista, `2398:22567` capas: the other two layouts
  - `2398:22709` filtros ativos (selo e chips): the count on the filter button, six removable chips
  - `2398:22868` busca com texto: the search field with text and its clear action
  - `2398:22973` tema Light: dark status bar icons
- Sheets (row 2)
  - `2398:23118` folha de ordenação: eight radio rows, the current one selected
  - `2398:23324` folha de opções de visualização: layout and columns
  - `2398:23529` folha de filtros · vazia ("Limpar" disabled), `2398:23840` com seleções, `2398:24155` rolada até o fim (the logic selects and the authors card)
  - `2398:24468`, `2405:24685` folha de filtros · offline: the notice, then the tags and authors cards saying the options are not saved
  - `2398:24770` folha de filtros · falha ao carregar opções: the cards with "Tentar novamente"
- Loading, empty, error (row 3)
  - `2398:25076` carregando (primeira carga), `2398:25218` carregando · lista: skeleton cards and rows
  - `2398:25372` vazio (servidor sem livros), `2398:25480` sem resultados (busca e filtros)
  - `2398:25603` erro (falha na primeira carga): the error view with "Tentar novamente"
- Offline (row 4)
  - `2398:25713` offline · livros salvos: the note, a cover that is not on the device, the banner above the bottom bar
  - `2398:25862` offline · livros salvos com filtros: the note with its sentence about filters
  - `2398:26004` offline · fim da lista salva: the end note
  - `2398:26135` offline · paginação pausada: the server list kept, the note with "Atualizar"
  - `2398:26286` offline · nenhum livro salvo corresponde
  - `2398:26412`, `2398:26520` offline · nada salvo: the offline view, idle and while the retry runs

Medium and expanded, page "05 · Telas Tablet (App)", section `2411:18066`:

- Medium (834×1194): `2411:18067` padrão, `2411:18272` carregando mais, `2411:18453` falha ao carregar mais, `2411:18637` lista, `2411:18874` filtros ativos, `2411:19124` folha de ordenação, `2411:19399` folha de opções de visualização, `2411:19662` folha de filtros (inferior, 640), `2411:20048` carregando, `2411:20269` vazio, `2411:20376` erro, `2411:20485` offline · livros salvos, `2411:20703` offline · nada salvo
- Expanded (1194×834): `2411:20810` padrão, `2411:21029` carregando mais, `2411:21209` falha ao carregar mais, `2411:21391` lista, `2411:21619` filtros ativos, `2411:21871` folha de ordenação, `2411:22160` folha de opções de visualização, `2411:22437` folha lateral de filtros (360), `2411:22840` carregando, `2411:23077` vazio, `2411:23182` erro, `2411:23287` offline · livros salvos, `2411:23519` offline · nada salvo
- Not drawn on tablets: the covers layout, the search text, the empty, offline and failed states of the filter sheet, the no-match, end-of-list and paused notes, the busy retry and Light; they follow the compact frames.

### Layout
- Content area under the top bar (120 dp with the search row): 596 dp at compact (562 dp with the offline banner), 1026 dp at medium, 666 dp at expanded.
- Page: control row (46 dp), chips, saved-books note, books, footer; `space/lg` between them and `space/lg` (compact) or `space/2xl` (medium, expanded) at the sides. The control row scrolls away with the list.
- Grid and covers: two columns at compact (the default of the columns choice, 171 dp cards), four at medium, six at expanded; `space/lg` gaps; cover 2:3. A grid card is the cover, 8 dp and the 34 dp title area. List: 116 dp rows in one, two and three columns.
- The columns choice (1 to 4) exists below medium only (`BOOK-C8`); the frames draw 2.
- Sheets: window width at compact, 640 dp centred from medium up; the filter sheet is 796 dp tall at compact (48 dp top gap) and 848 dp at medium; on expanded it is the 360 dp side sheet, full height.
- Empty, error and "offline, nothing saved" are centred in what is left of the content area under the control row (and the chips and the note, when they are there).
- What a window shows without scrolling: compact, one row of cards and the top of the second; medium, three rows; expanded, two rows.

### Copy (string resources)

Existing keys are in `android-native/features/browse/src/main/res/values*/strings.xml` and the design-system module (`offline_*`, `error_retry`, `common_image_unavailable`). **New** rows have no key yet; #446 adds them.

| Key | English | Portuguese |
|---|---|---|
| `browse_books_title` | Books | Livros |
| `browse_books_search_hint`, `browse_books_search_clear` | Search books...; Clear search | Pesquisar livros...; Limpar busca |
| `browse_books_sort_title` and the eight `browse_books_sort_*` | Sort; Most Recent Added, Oldest Added, Alphabetical A-Z, Alphabetical Z-A, Most Recent Update, Oldest Update, Most Recent Published, Oldest Published | Ordenar; Adicionados recentemente, Mais antigos primeiro, Alfabética A-Z, Alfabética Z-A, Atualizações recentes, Atualizações antigas, Publicados recentemente, Publicados antigos |
| `browse_books_view_options`, `browse_books_view_grid`, `browse_books_view_list`, `browse_books_view_cover`, `browse_books_view_columns` | View options; Grid, List, Covers; Columns | Opções de visualização; Grade, Lista, Capas; Colunas |
| `browse_books_filter_title`, `browse_books_apply_filters`, `browse_books_clear_filters` | Filters; Apply; Clear | Filtros; Aplicar; Limpar |
| `browse_books_publication_year`, `browse_books_types`, `browse_books_sensitive_content`, `browse_books_authors` and the five `browse_books_operator_*` | Publication Year, Types, Sensitive Content, Authors; Before, Before or Equal to, After, After or Equal to, Equal | Ano de publicação, Tipos, Conteúdos sensíveis, Autores; Antes de, Antes ou igual a, Depois de, Depois ou igual a, Igual a |
| `browse_books_filter_remove`, `browse_books_filter_excluded` | Remove filter %1$s; Not %1$s | Remover filtro %1$s; Sem %1$s |
| `browse_books_filter_offline_not_saved` | These options aren't saved on this device yet. They load once the server is reachable again. | Estas opções ainda não estão salvas neste aparelho. Vão carregar quando o servidor voltar a responder. |
| `browse_books_filter_load_error`, `browse_books_filter_retry` | Could not load options; Try again | Não foi possível carregar as opções; Tentar novamente |
| `browse_books_load_more_error`, `error_retry` | Could not load more books; Retry | Não foi possível carregar mais livros; Tentar novamente |
| `browse_books_no_books_found` | No books found | Nenhum livro encontrado |
| `browse_books_offline_notice`, `browse_books_offline_filters_notice` | Showing books saved on this device.; Some filters may hide books that haven't been opened yet. | Mostrando os livros salvos neste aparelho.; Alguns filtros podem esconder livros que ainda não foram abertos. |
| `browse_books_offline_paging_paused`, `browse_books_offline_refresh_action` (TalkBack) | Pull to refresh to see the books saved on this device.; show the books saved on this device | Puxe para atualizar e ver os livros salvos neste aparelho.; mostrar os livros salvos neste aparelho |
| `browse_books_offline_no_match`, `browse_books_offline_end_of_list` | No saved books match. Try clearing filters or reconnecting.; End of the books saved on this device | Nenhum livro salvo corresponde. Tente limpar os filtros ou reconectar.; Fim dos livros salvos neste aparelho |
| `offline_banner_message`, `offline_empty_title`, `offline_empty_message` | Offline: showing saved data; You're offline; This isn't saved on this device yet. It loads once the server is reachable again. | Offline: mostrando dados salvos; Você está offline; Isto ainda não está salvo neste aparelho. Vai carregar quando o servidor voltar a responder. |
| **New**: error, the first load failed (the text of the home error) | Could not load the books. | Não foi possível carregar os livros. |
| **New**: the visible action of the paused note | Refresh | Atualizar |
| **New**: the close action of the side sheet (TalkBack) | Close filters | Fechar filtros |
| **New**: the labels the filter organism draws: the "Tags" title, the hints "Filtrar tipos...", "Filtrar conteúdos...", "Filtrar tags...", "Filtrar autores...", the year hint "Ex.: 2020" and the logic selects | Tags; Filter types..., Filter content..., Filter tags..., Filter authors...; e.g. 2020; Contains ANY tag (Selected), Does not contain ANY tag (Excluded), Contains ANY author (and ALL for each) | Tags; Filtrar tipos..., Filtrar conteúdos..., Filtrar tags..., Filtrar autores...; Ex.: 2020; Contém QUALQUER tag (Selecionadas), Não contém QUALQUER tag (Excluídas), Contém QUALQUER autor (e TODAS, TODOS) |
| **New** (not drawn, TalkBack): the sort, view options and filter buttons | Sort, %1$s; View options; Filters; Filters, %1$d active | Ordenar, %1$s; Opções de visualização; Filtros; Filtros, %1$d ativos |

The keys `browse_books_included_tags`, `browse_books_excluded_tags`, `browse_books_filter_add`, `browse_books_filter_search_hint`, `browse_books_filter_no_options`, `browse_books_filter_done`, `browse_books_filter_logic_all` and `browse_books_filter_logic_any` belong to the option pickers of v0.4.1, which the Figma organism does not have (see "Open").

At 358 dp the sort label takes one line beside the three buttons (the longest drawn, "Adicionados recentemente", is 170 dp of the 202 dp free); the saved-books note takes one line alone and three with the filters sentence; the paused note takes two lines above its button.

### Components and tokens
- Shell: `App/Organism/Shell/Barra superior` (Root with search, one action: `Core/Atom/Avatar/Perfil` 24 dp), `App/Organism/Shell/Barra inferior`, `App/Organism/Shell/Trilho de navegação`, `App/Atom/Barra de status`, `App/Atom/Barra de gestos`, `App/Molecule/Aviso/Banner offline`.
- Content: `Core/Atom/Leitor/Botão ícone` (Neutral, Primary), `Core/Atom/Filtro/Ativo` (Year, Type, Tag, Exclusion, Author, Sensitive), `Core/Molecule/Livro/Card` (Grid, List, Cover; Default, Skeleton, Image error), `App/Molecule/Rodapé de carregar mais` (Loading, Failed), `App/Molecule/Vista vazia`, `App/Molecule/Vista de erro`, `App/Molecule/Vista offline` (Idle, Busy), `Core/Atom/Ícone/book`, `search`, `close`.
- Sheets: `App/Molecule/Rádio/Item`, `Core/Molecule/Seletor cíclico/Visualização`, `Core/Organism/Livros/Filtros avançados` (Mobile), `Core/Atom/Filtro/Tag`, `Core/Atom/Botão` (Primary; Text Neutral Default and Disabled; Text Primary), `Core/Atom/Botão ícone` (Plain, the close action of the side sheet).
- Local frames, not components: `barra de controles` (the sort label and the three buttons), `selo · filtros ativos`, `filtros ativos`, `nota · livros salvos`, `nota da lista · fim dos livros salvos`, `limpar busca (sobreposto ao campo)`, the sheet shells (`folha · ordenação`, `folha · opções de visualização`, `folha · filtros`, `folha lateral · filtros (360)`), `seletor de colunas (1–4)`, `filter-group · Autores (local)` and `filter-group · Tags (local)`, `estado (centralizado)`, `página (rolagem vertical)`.
- Image atom (#396): the cover is `ImageStyle.sized` at the card width and a 2:3 ratio with `radius/lg` (70×100 dp in the list row). Loading and failure are the states of the atom, as in `home.md`.
- Text styles: `Título/3`, `Corpo/Grande`, `Corpo/Padrão`, `Corpo/Pequeno`, `Interface/Botão`, `Interface/Rótulo`, `Interface/Legenda`. Colours: `color/app-background`, `color/text`, `color/text-secondary`, `color/text-muted`, `color/text-10`, `color/primary`, `color/primary-40`, `color/on-primary`, `color/secondary`, `color/border`, `color/context-menu-bg`, `color/overlay`, `color/warning`, `color/warning-15`, and the badge colours of the chips. Spacing and shape: `space/sm`, `space/md`, `space/lg`, `space/2xl`, `radius/md`, `radius/lg`, `radius/xl`, `radius/pill`; effects `Vidro/Overlay` (sheets) and `Vidro/Dropdown` (the filter cards).

### Accessibility
- Targets: the three icon buttons are drawn at 44 dp with 8 dp gaps, so #446 gives each a 48 dp target (the row is 46 dp tall, the targets may overflow it by 1 dp on each side); the close glyph of a chip is 12 dp inside a 30 dp chip, so the whole chip is the remove action with a 48 dp target and the label "Remover filtro …" (`BOOK-C6`); the clear action of the search field has a 48 dp target and a label (`BOOK-A2`).
- The sort label is text and is not announced alone: the sort button says "Ordenar, Adicionados recentemente". The filter button says its count.
- Each card, cover or row is one item with the button role; its label is the title and the type (`BOOK-C11`, #438).
- Notes (`BOOK-A3`): the saved-books note, the end-of-list note and the empty messages are announced; the paused note is reached by scrolling and is not announced again, and "Atualizar" is its action for TalkBack too, because pull to refresh has no accessibility action. The offline banner is the shell's.
- Sheets: each has its title as a heading and a pane label; focus returns to the button that opened it (`BOOK-C7`). While the side sheet is open the list behind it is hidden from TalkBack (`BOOK-A4`). The sort rows are radio items in one group.
- The filter chips of the sheet are 28 dp tall with 8 dp gaps: #446 keeps the 48 dp target by spacing or by a larger touch area, since they toggle. A tag has three states (off, selected, excluded) and says which one it is in.
- Skeletons are not announced item by item: the list says it is loading.
- Contrast, from `figma-contrast`: the sort label, the notes and the empty messages are `color/text-secondary` on `color/app-background` (3.0:1 in Dracula, 3.6:1 in True-dark, 4.3:1 in Light); the type badge and the selected filter button are `color/on-primary` on `color/primary` (4.8:1 or more in every theme since #968); the count badge is `color/app-background` on `color/text`.
- Font scale: the title area of a grid card always holds two lines (#438); the sort label truncates with an ellipsis before it pushes the buttons.

### Open
- **Filters: the organism or the pickers of v0.4.1.** The frames draw `Core/Organism/Livros/Filtros avançados`, the Figma component: every option is a chip in the sheet, a tag chip cycles through selected and excluded, and each list has a field that narrows it. v0.4.1 built something else (an "Adicionar" button per list that opens a picker sheet with a search and "Concluir", separate lists for included and excluded tags, an All or Any segmented control), and the string resources of `browse` still name that. The frames follow Figma, the source of truth, and add the authors group it lacks. A server with thousands of authors makes the chip list long: the field narrows it, and the group can show the selected ones first; if the owner prefers the pickers, the sheet frames change and the list frames do not.
- **The sort label.** New in these frames; it fills the place of the source selector and costs no new state (the sort is in the state of #445). Without it the row has the three buttons alone at the end.
- **The saved-books note and the shell banner say nearly the same thing** ("Mostrando os livros salvos neste aparelho." and "Offline: mostrando dados salvos"). Both are kept because `BOOK-O1` and `BOOK-A3` ask for the note and #388 owns the banner; the note earns its place when filters are applied, where it carries the second sentence. Dropping its first sentence when the banner is visible is the alternative.
- **A visible action on the paused note.** v0.4.1 offered the refresh to screen readers only; the frame draws "Atualizar" for everyone, which `BOOK-O3` allows ("a note whose action refreshes it").
- **The empty state has no button.** With filters or a search, the chips and the clear action above it are the way out; a "clear filters" button would need a command that clears and applies at once, which #577 does not have.
- **A failed refresh with a list on screen** is not drawn here: #437 decided the error snackbar and the list kept (`1165:16299` is the refreshing frame).
- The keyboard is not drawn (no keyboard component; the search action is the keyboard's).
- Component gaps found while drawing are on #386 (see "Books list states (#444)" in DESIGN.md).
