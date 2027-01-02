# Surface: Book requests

Anchors a single app surface for `/impeccable critique` and related commands. Facts come from the Gatuno Figma file (page "04 · Telas Mobile (App)", file key `QlUrvomONqwfefHCwTg0Hh`) and the repo; the current frames were drawn in issue #456, the older ones in #129. Token keys refer to `.impeccable/design.json`.

## Route
- Figma: frames in the section "Arquivo · Solicitações — /requests (#129) → #456" (`1052:38112`, on the archive page; the current frames are in "Pedidos de livros · estados — /requests (#456)", `3191:44727`); the Figma route map has no entry for these routes
- Code: `/requests` (list) and `/requests/create` (form), module `book-requests`, rows `REQ-*`; home links to `/requests` for signed-in users and to `/auth/signin?redirect=/requests` for guests

## Figma frames

Lines and sections marked archived are old drawings, moved in #1000 to the page "Arquivo · Telas do app antes da v1.0.0". Build from the newer frames.
- `1052:38263` /requests — mobile (three cards, one per status) (archived)
- `1052:38389` /requests — mobile · carregando mais (cards plus the pagination `App/Atom/Indicador de carregamento`) (archived)
- `1052:38518` /requests — mobile · primeira carga (four skeleton cards from `App/Atom/Esqueleto`, intended look) (archived)
- `1052:38593` /requests — mobile · erro (`App/Molecule/Vista de erro`, intended look) (archived)
- `1052:38640` /requests — mobile · vazio (`App/Molecule/Cartão de chamada` look, intended) (archived)
- `1052:39703` /requests/create — mobile · vazio (submit disabled) (archived)
- `1052:39757` /requests/create — mobile · preenchido (archived)
- `1052:39811` /requests/create — mobile · erro de campo (invalid URL, submit disabled) (archived)
- `1052:39865` /requests/create — mobile · enviando (button shows the spinner) (archived)
- `1052:39920` /requests/create — mobile · erro do servidor (form-level message in `color/danger`) (archived)

## Compose frames (issue #456)

The reference for the Compose screens. Page "04 · Telas Mobile (App)", section "Pedidos de livros · estados — /requests (#456)" (`3191:44727`), and the same section on page "05 · Telas Tablet (App)" (`3191:75008`). States, node ids and the offline rule are in DESIGN.md, "Book request states (#456)".

- `App/Template/Pedidos/Lista` (`3189:10221`): `/requests`; every list frame is an instance.
- `App/Template/Pedidos/Formulário` (`3190:11249`): `/requests/create`; every form frame is an instance.
- Components the templates use: `App/Molecule/Solicitação/Cartão` (`1052:38038`) with `Core/Atom/Tag`, `App/Molecule/Solicitação/Cartão de esqueleto` (`1124:9446`), `App/Molecule/Rodapé de carregar mais`, `App/Molecule/Lista/Indicador de atualização`, `App/Molecule/Aviso/Snackbar`, `App/Molecule/Aviso/Banner offline`, `App/Molecule/Vista vazia`, `App/Molecule/Vista de erro`, `App/Molecule/Vista offline`, `App/Atom/Campo/Texto`, `Core/Atom/Botão` and the shell (top bar, bottom bar, rail).

## Figma components used
- `App/Molecule/Solicitação/Cartão` (new local component set, `1052:38038`; Status=Pending/Approved/Rejected, text properties Title/URL/Reason/Rejection/Date, booleans Show reason/Show rejection) → `BookRequestCard`
- `Core/Atom/Tag` (extended in #129 with Type=Pending/Approved/Rejected, `895:209`) → `AppStatusBadge`
- `App/Atom/Campo/Texto` (State=Default/Error) → `AppTextField`
- `Core/Atom/Botão` Primary → `AppButton`
- `App/Atom/Esqueleto`, `App/Atom/Indicador de carregamento`, `App/Molecule/Vista de erro`, `App/Molecule/Cartão de chamada` (components from #126)
- `App/Molecule/Solicitação/Cartão de esqueleto` (#265, `1124:9446`): the four loading cards of `/requests` · primeira carga and carregando mais
- `App/Organism/Shell/Barra superior` Type=Stacked (back, left-aligned "Solicitações", "+" action) and `App/Organism/Shell/Barra inferior` with Início selected on the five `/requests` frames, drawn in #170 (code in #251 and #172); the five `/requests/create` frames draw `App/Organism/Shell/Barra superior` Type=Stacked (back, left-aligned "Novo Pedido", no actions) and `App/Organism/Shell/Barra inferior` with Início selected, redrawn in #260 (code in #251 and #172)

## Code
Kotlin module `android-native/features/book-requests` (its Rust crate, when it has one, is `crates/features/book-requests`). The behaviour to match is `docs/parity/book_requests.md` (rows `REQ-*`); the frames above are the visual source of truth. Shared atoms and molecules come from `android-native/design-system` (once #586 lands).


## Tokens used
- `color/app-background`
- `color/text`
- `color/text-muted`
- `color/primary`
- `color/on-primary`
- `color/danger`
- `color/danger-15`
- `color/danger-40`
- `color/success`
- `color/success-15`
- `color/success-40`
- `color/warning`
- `color/warning-15`
- `color/warning-40`
- `color/secondary-60`
- `color/border`
- `color/text-10`
- `radius/lg`
- `space/sm`
- `space/lg`
- `space/xl`
- `Título/3`
- `Corpo/Pequeno`
- `Interface/Botão`
- `Interface/Rótulo`
- `Interface/Legenda`

## States in Figma
- /requests: default, long texts, first load (skeleton), loading more, load more failed, refreshing, sent (SnackBar), empty, error, offline with saved requests, offline with nothing saved, 200% text.
- /requests/create: empty, filled, keyboard open, field errors, sending, server error, offline, 200% text.
- No queued request is drawn (#1000, `REQ-O2`). Not drawn: the guest path through sign-in.

## Accessibility
- Measured by computing the pairs over the card (`color/secondary-60` over `color/app-background`): `color/text` is 10.3:1 or more in every theme. See `figma-contrast` in DESIGN.md for the status tags (1.2-8.7:1 on their tints; `color/warning` in Light is the worst at 1.2:1, `color/success` is 2.2-2.8:1 in Dark, True-dark and Light and `color/danger` 2.5-3.0:1 in Light and Dracula), the link in `color/primary` (3.2:1 in Light) and `color/text-muted` metadata (2.5-4.48:1).
- The "+" action and the back button are 48 dp targets; give the "+" a `contentDescription`.

## Tablet frames (issue #456)

Page "05 · Telas Tablet (App)" (`1100:8297`), section `3191:75008`: list and form at medium and expanded, with the rail. Window size classes in DESIGN.md (Layout).

## Gaps (Figma vs code)
- The `/requests` frames draw the native `App/Organism/Shell/Barra superior` and `App/Organism/Shell/Barra inferior` of #169 (#170); the `/requests/create` frames draw them too since #260. Entry points are the Home card and a row in the merged profile and settings screen.
