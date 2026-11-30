# Surface: Books list

Anchors a single app surface for `/impeccable critique` and related commands. Facts come from the Gatuno Figma file (page "04 · Telas Mobile (App)", file key `QlUrvomONqwfefHCwTg0Hh`) and the repo; nothing here is new design. Token keys refer to `.impeccable/design.json`.

## Route
- Figma: /books — mobile (grade, filtros avançados, lista)
- Code: `/books` (`lib/features/books`)

## Figma frames
- `922:1714` /books — mobile · grade (control row, loading footer; no pagination)
- `922:1888` /books — mobile · filtros avançados (folha · com seleções)
- `922:2215` /books — mobile · lista (control row, load-more error footer with retry)
- `1150:13198` /books — mobile · filtros avançados (folha · vazio)
- `1150:13441` /books — mobile · filtros avançados (folha · rolada): the tag list scrolled, header and "Aplicar" stay
- `1150:13048` /books — mobile · filtros ativos: filter button with the count badge, removable chips under the row
- `1150:13697` /books — mobile · ordenação (folha)
- `1150:13921` /books — mobile · opções de visualização (folha)
- `1112:8121` /books — mobile · barra recolhida (the Root bar with the search row scrolled away; since #266 the bar is the same 64 dp row as every Root)

## Figma components used
- `App/Organism/Shell/Barra superior` Type=Root with search (one 64 dp row with the title, the shuffle and random-book actions and the avatar, then the search field on its own row; 120 dp) and `App/Organism/Shell/Barra inferior` with Livros selected (#169, #170; code in #251 and #172)
- `App/Molecule/Ordenação/Seletor` (#265, `1124:9594`): no longer on the phone frames since #228 (the sort opens a sheet); the component stays for other frames
- Control row (#228): `Core/Molecule/Seletor cíclico/Fonte` on the left; sort, view options and filters as three `Core/Atom/Leitor/Botão ícone` (icons `arrow-up-down`, `sliders-horizontal`, `filter`) on the right; the filter button is Style=Primary with an 18 dp count badge when filters apply
- Sheets (#228): glass panel cloned from the book options sheet; `App/Molecule/Rádio/Item` rows (sort); `Core/Molecule/Seletor cíclico/Visualização` and a local four-segment columns selector (view options); `Core/Organism/Livros/Filtros avançados` Platform=Mobile in a scrolling region with its footer hidden, "Limpar" `Core/Atom/Botão` Text and a sticky "Aplicar" `Core/Atom/Botão` Primary (filters)
- Load-more footer (#228): `App/Atom/Indicador de carregamento` Small, or a message with `Core/Atom/Botão` Outline "Tentar novamente"
- `Core/Atom/Botão` → search/filter actions
- `Core/Molecule/Seletor cíclico/Fonte` → source selector
- `Core/Molecule/Seletor cíclico/Visualização` → `features/books/presentation/components/molecules/books_view_mode_selector.dart` (grid / list / covers; built on `shared/components/molecules/app_icon_segmented_control.dart`). inside the view options sheet in Figma and in code since #229
- `Core/Organism/Livros/Filtros avançados` → `features/books/presentation/components/`
- `Core/Atom/Filtro/Ativo` → `atoms/books_filter_chip.dart`, laid out by `molecules/books_active_filters.dart` (names looked up by `organisms/books_active_filters_bar.dart`)
- Control row → `molecules/books_controls_row.dart` (sort, view options and filter atoms; filter has the count badge); sort sheet → `organisms/books_sort_sheet.dart`; load-more error → `molecules/books_load_more_error.dart`
- `Core/Molecule/Livro/Card` → `molecules/book_card.dart` (grid, title below the cover), `molecules/book_cover_card.dart` (cover mode, title over the art), `molecules/book_list_item.dart` (list)
- `Core/Atom/Paginação/Página` → no code since #229 (`pagination.dart` was removed; infinite scroll on every window size); the tablet frames still draw it until #324

## Code
`lib/features/books/presentation/views/books_screen.dart`.

Shell (#172): `/books` is the third branch (Livros); re-tapping the active tab pops to the root, then scrolls the list to the top (`TabRootScrollScope` in `books_router.dart`).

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

## States in Figma
- Grid (loading footer), list (load-more error with retry), filter sheet (empty, with selections, scrolled), sort sheet, view options sheet, filters applied (badge and chips). Dark first; Light, True-dark, Dracula and Slate checked on the sheets and the list.
- Web only: no results, filter combinations (`919:3451` section). Cover mode is drawn on web only (`920:5249`) but the mobile selector carries the segment, so code implements it on mobile too.

## Accessibility
- #228 surfaces (not measured here): the selected columns segment is `color/text` and a check on `color/primary-40`, the sort rows reuse the `App/Molecule/Rádio/Item` pairs, and the filter button in Style=Primary repeats the `color/primary` fill pairs, all listed under `figma-contrast` in DESIGN.md; the count badge is `color/app-background` on `color/text`. Icon buttons are 44 dp, the control row 46 dp.
- Selected view-selector glyph is `color/on-primary` on `color/primary` (2.5:1 in Dark, True-dark, Slate; 2.4:1 Dracula; 4.0:1 Light), the documented `figma-contrast` gap; selection also reads from the tile fill. Needs a Figma decision.
- Selector tiles are 36 dp (Figma size), like the tablet pagination buttons.

## Tablet frames (issue #171)

Page "05 · Telas Tablet (App)" (`1100:8297`), window size classes in DESIGN.md (Layout).

- Grid: `1103:680` medium, `1103:873` expanded. List: `1103:1035` medium, `1103:1210` expanded. Filters: `1103:1424` medium (bottom sheet, 640 dp at most, centered), `1103:1607` expanded (modal side sheet, 360 dp, from the right).
- Components: `App/Organism/Shell/Trilho de navegação` (`1112:9248`, 80 dp, three destinations, replaces the bottom bar from 600 dp up) with Livros selected; `App/Organism/Shell/Barra superior` Root with search with the profile avatar in the third action slot; `Core/Molecule/Seletor cíclico/Visualização`, `Core/Atom/Paginação/Página`, `Core/Atom/Botão` Outline "Filtros"; `Core/Molecule/Livro/Card` Grade (4 columns medium, 6 expanded, minimum 160 dp) or Lista (2 and 3 columns, minimum 320 dp); `Core/Organism/Livros/Filtros avançados` Platform=Mobile inside the sheets.
- Side sheet layout (#278): the sheet's inner frame is the sheet's 832 dp height (it was 990 dp and clipped the footer). Title fixed at the top, the filters card `Core/Organism/Livros/Filtros avançados` in a scrolling region (`filtros (rolagem)`, vertical overflow, 684 dp) and a `Core/Atom/Botão` "Aplicar Filtros" pinned below, as the code pins its `AppButton`. The organism's own footer button is hidden in this instance so the button is not drawn twice. The medium bottom sheet frame `1103:1424` was not touched (its content fits).
- Code: #252.
- Not drawn: loading and empty states.

## Gaps (Figma vs code)
- Mobile has no empty/no-results frame (web has `920:5605`).
- Cover view mode is drawn on web only; the mobile implementation (issue #6) reuses the web card.
- Closed by #229 (code): sort, filter and view options are sheets over a control row of three icon buttons; the filter button has the count badge with removable chips under the row; the load-more footer has loading and error with retry; the filter sheet is full height with a grabber, "Limpar" and a pinned "Aplicar"; the Pages/Infinite option and the pagination bar are gone on every size (a stored "pages" preference is ignored). Open: the online/downloaded source selector is not built (#325); the tablet frames still draw pagination (#324); the control row scrolls away with the list (Figma draws it under the search field, not pinned); chips for tags and authors appear once their names load, and a name that cannot be loaded leaves its chip out (the badge still counts it).
- The phone frames no longer draw the random-book actions as a body row: shuffle and dice stay in the Root top bar.

## Implementation status (#251)
- #251: Livros uses `AppTopBar` with the search row (hides with the bar) and `TabRootProfileAction`; the list is a sliver. `BooksPage` applies a `BooksLaunchIntent` (`focus`, `orderBy`, `order`, `n`) on open and whenever the nonce changes.
- #251 device fixes: the search field follows the `campo de busca` frame (48 dp, `color/secondary-60` fill, 1 dp `color/border`, radius 12, a 20 dp search icon, Corpo/Pequeno), and `AppTopBarScaffold` keeps the scroll view below the status bar (`SafeArea`), so a focused field never scrolls under the system icons.
