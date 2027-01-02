# Rules of the Gatuno Figma file

For everyone who draws in the file, people and agents. Tokens, components and screen rules stay in `DESIGN.md`; this document says how the file is kept.
The file is [`QlUrvomONqwfefHCwTg0Hh`](https://www.figma.com/design/QlUrvomONqwfefHCwTg0Hh). The owner approved these rules on 2027-01-02 (#1000). Page 01 of the file holds them in short.

## 1. Pages and sections

| Page | Holds | Does not hold |
|---|---|---|
| Capa | name, mark, date | anything else |
| 01 · Padronizações | colours, type, spacing, radii, surfaces, icons, grid, brand, these rules in short | screens |
| 02 · Componentes | every component: Core, Web, App, then Atoms, Molecules, Organisms, Templates | icons and logo (01), screens |
| 03 · Telas Web | website screens | |
| 04 · Telas Mobile (App) | app screens, compact window | components |
| 05 · Telas Tablet (App) | the same screens, medium and expanded, **in the same order as 04** | |
| Arquivo · … | what is no longer true | anything a live page uses |

1. **One outer section per feature, one inner section per set of states.** No frame lies outside a section, except the card "Sobre esta página".
2. **Order on 04 and 05:** Shell · Home · Livros · Livro · Leitor · Biblioteca · Pedidos de livros · Boas-vindas · Autenticação · Perfil · Configurações · Bloqueio do app. The archive is its own page, `Arquivo · Telas do app antes da v1.0.0`.
3. **Background: the one that what lies on it does not have.** Always bound, never white or grey.

   | Kind of section | Variable |
   |---|---|
   | Screens (inner) | `color/secondary` |
   | Components (a tier on 02) | `color/app-background` |
   | Outer section on 04 and 05 | `color/app-background` |
   | Outer section on 02 | `color/secondary` |
   | Archive | `color/warning-15`, with "Arquivo" in the name |

   Sections stay in the Dark mode. The canvas is #1e1e1e on every page of the product; page 03 gets it when its owners next work on it. A script that binds a section fill also gives the paint the resolved colour: a bound section paint with a black placeholder can render black.
4. **Spacing:** 100 between frames and from the edge, 150 above the first row (room for the note); 200 between inner sections; 400 between features. (100 and 150 are what most sections use.)
5. **Rows mean something:** row 1 default and scrolled; row 2 sheets and dialogs; row 3 loading, empty, error; row 4 offline, no access; last row 200% text and the theme sample. At most 8 phone frames in a row. On 05: a row for medium, a row for expanded.
6. **Every inner section starts with a note** in `Corpo/Pequeno`: issue, what it shows, what is not obvious, approval. At most three lines; the rules themselves go to `DESIGN.md`.
7. **New work** goes into the section of its feature. A new issue is a new inner section, not a new outer one, and never the free space at the right.
8. **Old work** goes to the archive in the same task that replaces it. Nothing is deleted.

## 2. Names

| What | Pattern | Example |
|---|---|---|
| Page | `NN · Nome`, `Arquivo · Nome` | `04 · Telas Mobile (App)` |
| Outer section | the feature, one name everywhere | `Livro` |
| Inner section | `Assunto · conjunto — rota (#issue)` | `Livro · downloads — /books/:id (#461)` |
| Frame | `rota — tamanho · estado · detalhe` | `/books/:id — compacto · downloads · com falhas` |
| Frame, no route or several screens on one | screen name instead of the route | `Leitor de texto — médio · fim do capítulo` |
| Layer | what it is, in Portuguese; no `Frame 1537` | `cabeçalho` |
| Component | `Platform/Tier/Grupo/Nome` ([naming scheme](https://github.com/gatuno-manga/app/blob/main/DESIGN.md#naming-scheme)) | `App/Molecule/Folha/Cabeçalho` |
| Property and value | English, same word for the same idea, `Show …` for yes/no | `State=Loading`, `Show back` |
| Variable | `grupo/nome-alfa` | `color/primary-15` |
| Version | `Antes de …` or `Conjunto … (#issue)` | `Antes da reorganização` |

- Sizes are `compacto`, `médio`, `expandido`: not "mobile", "tablet" or "medio".
- Routes are those of the code: `/auth/signin`, `/settings`.
- One word per feature: **Pedidos de livros** (not Solicitações), **Leitor**, **Capa de bloqueio**.
- The theme is in the name only for the sample: `· tema Light`.
- A rename keeps the node id. Update the name where `DESIGN.md` or `.impeccable/surfaces/` quotes it.

## 3. Atomic design

Ask in this order, stop at the first yes (the same questions as in `AGENTS.md`):

1. Does it show one real state of one route? **Screen**: pages 03 to 05, not a component.
2. Does it only arrange regions (bar, body, sheet)? **Template.**
3. Is it a section that works alone (form, list, sheet, bar)? **Organism.**
4. Does it join two or more atoms for one small job (row, card, labelled field)? **Molecule.**
5. Otherwise **atom**.

- A tier contains only lower tiers. An organism may contain another organism when one is a slot of the other (a sheet in a page); a molecule never contains an organism.
- A screen is a copy of a template plus content. A screen drawn without one is allowed only until that screen is next changed.
- **Platform:** `Core` is used by web and app, `Web` or `App` by one. When the other starts to use it, rename it to `Core` first.

## 4. Components

1. **Search first:** page 02, then extend with a property or variant, then make a new one. The third hand-drawn copy of anything becomes a component.
2. **Never detach,** and never give a plain frame a component's name.
3. **Every text that changes is a text property, every icon that changes an instance swap, linked in all variants.** Test: set the property on a copy of each variant.
4. **States of everything one can touch:** Default, Pressed, Focused, Disabled. Add Loading where it starts work, Error where it takes input, Selected where it has a choice, Hover on the web.
5. **Before changing a shared component,** count its copies per page. Core: write it in the issue of both clients. Save a named version, compare one copy per page before and after.
6. **Every component has a description:** what it is for, what code it matches, what is fixed.
7. On page 02: one row per group, 100 apart, nothing overlapping, no helper backgrounds.

## 5. Variables and modes

**Surfaces are solid.** Blur only over pictures (covers and pages). The menus and sheets drawn before this rule still blur until their screen is next changed.

| To show | Use | A second frame? |
|---|---|---|
| another theme | mode of `Gatuno / Tokens (código)` on the frame | one Light sample per screen; more only if the design differs (splash, chosen theme) |
| another window size | mode of `Gatuno / Tamanhos` on a template | yes, one per size |
| another reading theme | mode of `Gatuno / Leitura (temas)` | one sample per theme, on one screen |
| another state, content or scroll position | variant or property of the template | yes |
| another word or cover | property | no |

- **Two frames that differ only by a mode are a copy.** Check by switching the mode of the first.
- Set theme and size on the outermost frame, not on layers inside it.
- No raw colour, font, radius or spacing. Exceptions: flags, the mark and the cats, covers, the canvas.
- **Opacity:** use the variable that has it (`color/primary-40`); otherwise the opacity of the layer. Never the opacity of a bound paint: copies lose it.
- **After a colour variable changes:** look at the five themes and four reading themes; the opacity of pressed and soft parts in a rendered copy; contrast; then `DESIGN.md`, `.impeccable/design.json` and `just design-tokens`.

## 6. Interaction (IHC)

Each line can be checked on a frame. N = Nielsen's heuristic; W = WCAG 2.2; A = Android.

**States (N1, N9).** Every screen that loads something has: default, loading, empty, error, offline with saved data, offline without, no access (guest or no permission). If one cannot happen, the note says so.

**Feedback (N1).** Under 0.1 s: pressed state only. Over 1 s: a skeleton for content, an indicator in the button for an action. Over 10 s: progress with a number, and a way to stop it.

**Actions**
- One filled button in `color/primary` per screen or sheet. The others are outline or text. (N8)
- What can be undone is done at once, with "Desfazer". What cannot asks first, says what is lost and how much, and its button repeats the verb: "Excluir", not "OK". Destructive is never the default. (N3, N5; W 3.3.4)
- A disabled action says why, near it. (N1)
- An error says what happened and what to do, and keeps what was typed. (N9)
- The same action has the same word, icon and place on every screen. (N4)
- Do not hide the only way to something behind a long press or swipe. (N6, N7)

**Words (N2).** Words of readers: "capítulo", "baixar". No codes, no "scraping", "cache", "token".

**Touch and reach**
- Target at least 48 x 48 dp, even if the drawing is smaller. (A; W 2.5.8 asks for 24)
- On the phone, the main action and frequent controls are in the lower half or in a sheet; only back and rare actions are at the top.
- Nothing to tap under the gesture bar or the keyboard.

**Back (N3, A).** Every pushed screen and sheet has a visible way back. Back closes in this order: keyboard, menu or sheet, selection, screen. The frame under a sheet is the real one, because predictive back shows it.

**Seeing**
- Text 4.5:1 (3:1 from 24 px, or 19 px bold); icons, borders of controls and focus 3:1, in the five themes. Disabled is exempt. (W 1.4.3, 1.4.11)
- Colour is never alone: add an icon, a word or a shape. (W 1.4.1)
- At 200% text, nothing is cut or covered: one frame per new layout. (W 1.4.4)
- Known failures are in `figma-contrast` of `DESIGN.md`. Do not add to them.

**Motion.** Motion explains a change; it never delays an action. With reduced motion everything is still understood. (W 2.3.3)

**TalkBack.** The note gives the spoken name of every icon-only button, without the word "botão"; the reading order if it is not top to bottom; and what is announced by itself (error, finished). A row speaks as one item. Decoration is silent.

## 7. Brand

**Name.** "Gatuno": capital G, no article in titles, "o Gatuno" in Portuguese sentences. Never GATUNO (except the small overline), "gatuno" or "Gatuno Manga" in the interface. "Gatuno Manga" is the GitHub organisation. In Portuguese, *gatuno* is a thief and holds *gato*: the mark plays with the cat; texts do not joke about theft.

**Mark.** The black cat with orange eyes, `Core/Atom/Marca/Logo` (909:46): body #000212, inner ears #20142a at 30%, eyes #f18522. These never follow the theme.

| | Rule |
|---|---|
| Light ground | the whole cat |
| Dark ground, inside the product | only the eyes read. This is intended, "olhos no escuro" |
| Dark ground, outside the product (README, store, icon) | on the beige circle of the cover, so the whole cat reads |
| Clear space | the width of one eye, on all sides |
| Smallest size | 32 dp in the interface (the smallest in use) |
| With the name | the mark on the left or above, the name in Inknut Antiqua Bold |
| Never | recolour, tint with the accent, add an outline, shadow or glow, stretch, rotate, crop, place on a cover or photo, use as an interface icon or a loader. The launcher and notification icons are the cat; the launcher icon is the cat on the beige circle |

**Cats of the services.** One coat per service on the same silhouette (965:120): api grey tabby, web black, app brown and white, file-processor calico, scraping spotted grey, translate siamese. For READMEs, documentation and the cover; inside the products only the black cat appears.

**Colour**

| Role | Dark, True-dark, Slate | Light | Dracula |
|---|---|---|---|
| Accent `color/primary` | #f18522 | #b65400 | #bd93f9 |
| Ground | #000212, #000000, #15161a | #eeeeee | #282a36 |
| Text | cream #e9e1d1 (Slate #f8fafc) | #2b2d31 | #f8f8f2 |

One accent per theme: the main action, the current place, progress. Lilac is for short messages; cyan for some tags; red, yellow and green only for their meaning. The brand orange is #f18522 wherever no theme applies.

**Type.** Inknut Antiqua for titles, Manrope for text, Plus Jakarta Sans for controls. Literata and Lexend only in the reader. Inknut never for buttons, fields, numbers or long text.

**Icons.** Lucide, 24 grid, 2 px line, no fill. One family. No emoji as an icon.

**Pictures.** The covers are the colour of the product; the interface around them stays quiet. A cover is not recoloured, and no text lies on it without a scrim. Cat drawings appear only where there is nothing to read: welcome, sign-in, lock, page not found.

**Voice.** Plain, short, calm, to the reader as "você". Says what happened, then what to do. No exclamation marks, no jokes in errors, no blame, no "Oops".

| | pt-BR | en |
|---|---|---|
| Good | O servidor respondeu, mas não é um servidor Gatuno. Verifique a URL. | The server answered, but it is not a Gatuno server. Check the URL. |
| Good | Ainda não há livros neste servidor. | |
| Good | Isto ainda não está salvo neste aparelho. Vai carregar quando o servidor voltar a responder. | |
| To change | Solicitação criada com sucesso! → Pedido enviado. | Request created successfully! → Request sent. |
| To change | Faça Login para Solicitar → Entrar para pedir | |

Words: **aparelho** (41 uses, "dispositivo" 10), **Tentar novamente** / **Try again** ("Retry" 2), **Entrar** (not "fazer login"), **Pedido** (not "solicitação"), **Excluir** for data, **Remover** from a list. Capital letter only on the first word. `tool/check-words.py`, run by `just kotlin-lint`, fails on a replaced word, an exclamation mark or a later capital in the string files of `android-native/`; a text with a reason to differ is listed there with it.

**Where the brand shows:** welcome, sign-in, the Home bar, splash, lock, page not found, About. **Where it steps back:** lists and settings show only accent and type. **In the reader:** no mark, no cat, no decoration; the page is everything, and the accent marks only progress and the chosen control.

## 8. Done

1. It is in the section of its feature, with the right name, background and note.
2. Every frame is a copy of a template, or the note says why not.
3. Theme and size come from modes; no frame differs from another only by a mode.
4. No raw colour, no text without a style, no detached copy.
5. Changing texts and icons are linked and were tested on a copy.
6. New components have tier, platform, description and states.
7. All states of part 6 are there, or the note says which cannot happen.
8. One primary action; what cannot be undone asks first.
9. Targets 48 dp; contrast in five themes; colour never alone.
10. One frame at 200% text, one Light sample.
11. Portuguese texts are final, with the English beside them in the issue or `DESIGN.md`.
12. Opacity was checked on a rendered copy.
13. Nothing overlaps; what it replaces is in the archive.
14. `DESIGN.md`, the surface file and the parity row are updated; `just design-tokens` passes.
15. A named version is saved and the owner has approved.

**Approval.** The owner says yes in their own words. Record it in three places: a comment on the issue with the words, the date and the node links; the last line of the section's note, `Aprovado em 2027-01-02 (#985)`; the named version. Later changes remove that line until the next yes. An agent never writes an approval it did not receive.

## 9. For those who work by script

1. Binding a paint to a variable drops its own opacity; changing the variable can drop it again. Use layer opacity and check a rendered copy.
2. Do not edit texts in the same call as `clone()`: the edit is lost. Clone, then edit in the next call.
3. Set the variant first and the texts in a second `setProperties`; together, the text is lost.
4. In variants without a linked text property, set `characters` on the layer. Linking later can change placed texts: compare before and after.
5. `findOne` skips hidden layers in copies unless `figma.skipInvisibleInstanceChildren = false`.
6. Heights and `minWidth` inside a copy cannot be overridden; it fails without an error. Make a variant.
7. For an ellipsis, set `textAutoResize` before `textTruncation` and `maxLines`.
8. For proportional bars, use a frame without auto layout and SCALE constraints.
9. A failed call is rolled back whole. A call returns at most 5 images.
10. Move nodes, never copy and delete: links use the node id.
11. One writer at a time. Save a named version first; compare ids and texts before and after.
12. To compare node counts or ids, set `figma.skipInvisibleInstanceChildren` yourself; with the default, hidden layers of copies come and go between runs. A hash per frame plus a sum over the own node ids is enough.
