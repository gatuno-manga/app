# Surface: Welcome

Anchors a single app surface for `/impeccable critique` and related commands. Facts come from the Gatuno Figma file (page "04 · Telas Mobile (App)", file key `QlUrvomONqwfefHCwTg0Hh`) and the repo; frames were drawn in issue #62 from the code as it is today, using the existing components and tokens (Dark theme only). Token keys refer to `.impeccable/design.json`.

## Route
- Figma: none in the original file; the code-only route is drawn in section "Arquivo · Boas-vindas — /welcome → #401" (`1059:7742`)
- Code: `/welcome` (module `welcome`, rows `WELC-*`); the first screen of a fresh install, where the person types the server API URL. The app opens it as the initial location while no server URL is saved.

## Figma frames

Lines and sections marked archived are old drawings, moved in #1000 to the page "Arquivo · Telas do app antes da v1.0.0". Build from the newer frames.
The frames #403 builds from are the ones of issue #401, listed under "Compose frames (issue #401)" below. The three frames here are the older drawing of the v0.4.1 screen and are kept for reference.
- `1059:7743` /welcome — mobile (logo, title, instructions, URL field with the default `http://localhost:3000/api`, Conectar) (archived)
- `1059:7772` /welcome — mobile · erro (`App/Atom/Campo/Texto` State=Error with the connection message under the field) (archived)
- `1059:7801` /welcome — mobile · carregando (`Core/Atom/Botão` in the disabled look with `App/Atom/Indicador de carregamento`) (archived)

## Figma components used
- `Core/Atom/Marca/Logo` (80 dp instance)
- `App/Atom/Campo/Texto` (`951:869`; State=Default / Error, help line hidden in the default state) → `AppTextField`
- `Core/Atom/Botão` (Primary) → `AppButton`
- `App/Atom/Indicador de carregamento` (Size=Default, `1048:1829`) → `AppLoadingIndicator`

## Code
Kotlin module `android-native/features/welcome` (its Rust crate, when it has one, is `crates/features/welcome`). The behaviour to match is `docs/parity/welcome.md` (rows `WELC-*`); the frames above are the visual source of truth. Shared atoms and molecules come from `android-native/design-system` (once #586 lands).


## Tokens used
- `color/app-background`
- `color/text`
- `color/text-muted`
- `color/primary`
- `color/on-primary`
- `color/danger`
- `color/text-10`
- `color/app-background-3`
- `Título/1`
- `Corpo/Padrão`
- `Interface/Rótulo`
- `Interface/Legenda`
- `Interface/Botão`
- `radius/md`

## States in Figma
- Default, erro (message under the field, red outline from `App/Atom/Campo/Texto` State=Error) and carregando (field kept in the Default look, button without label and with the spinner). There is no empty state: the field is prefilled.
- Copy follows the Portuguese string resources (v0.4.1 keys `welcomeTitle`, `welcomeInstructions`, `settingsApiUrlLabel`, `welcomeConnect`). The error text is the Portuguese rendering of the connection message.
- The content is centred vertically (32 dp padding), so the error frame moves up by the height of the message.

## Accessibility
- Measured by computing the pairs from the variable values (Dark): `color/text` on `color/app-background` passes; the field value is `color/text` (the component's `color/text-muted` is for placeholders only); the error line in `color/danger` is 4.9:1 on `color/app-background` in Dark, 5.0:1 in True-dark, 4.8:1 in Slate, 4.5:1 in Dracula and 3.5:1 in Light.
- `Conectar` is `color/on-primary` on `color/primary` (4.8:1 or more in every theme since #968). The Material button and the Figma `Core/Atom/Botão` are both 48 dp.
- The spinner in `color/primary` on the disabled button fill (`color/text-10` over `color/app-background`) is 6.8:1 in Dark, 4.4:1 in Dracula and 2.9:1 in Light; it carries no text, so the 3:1 non-text guideline applies.

## Tablet frames (issue #171)

Page "05 · Telas Tablet (App)" (`1100:8297`), window size classes in DESIGN.md (Layout).

- Medium: `1109:10429`. Expanded: `1109:10456`.
- Layout: no rail; a centered form 480 dp wide at most with the logo (80 dp) and a centered title and instructions.
- Components: `Core/Atom/Marca/Logo`, `App/Atom/Campo/Texto`, `Core/Atom/Botão` Primary.
- Not drawn: the error and loading states.

## Gaps (Figma vs code)
- The disabled field and the disabled button have no Figma state: while loading, the build disables both. Figma keeps the field in Default and fills the button with `color/text-10`, close to Material's 12% disabled fill.
- The empty-URL message appears in the same slot as the connection message; only the connection one is drawn.
- No web frame exists.

## System bars (issue #232)

Rules in DESIGN.md (Layout, "System bars, edge to edge and immersive reading"). The welcome frames carry the status bar and gesture bar overlays; the column keeps its centering inside the area between the two insets.

## Compose frames (issue #401)

Every state the Compose screen (#403) shows, in two sections named "Boas-vindas · estados — /welcome (#401)". Rules and the error table are in DESIGN.md ("Welcome states (#401)"). Frames only: built from existing components, every fill, stroke and text style bound; no token or component was added or changed. Layer names and the copy in the frames are Portuguese, like the rest of the file; the table under "Copy" has both languages.

Compact, page "04 · Telas Mobile (App)", section `1179:12347` (390×844):

- `1179:12348` padrão: empty field with its hint, Connect in State=Default
- `1179:12401` teclado aberto: field focused, the column centred above the keyboard
- `1179:12528` conectando: field State=Disabled with the URL kept, Connect in State=Loading
- `1179:12584` erro · URL inválida (also the empty URL)
- `1179:12635` erro · servidor inacessível
- `1179:12682` erro · não é um servidor Gatuno
- `1179:12729` erro · TLS (provisório)
- `1179:12776` erro · servidor desatualizado (the minimum api rule)
- `1179:12823` erro · não foi possível salvar
- `1179:12870` erro · TLS (provisório) · teclado aberto: the longest message with the keyboard open
- `1179:12993`, `1179:13040`, `1179:13089` tema Light: padrão, conectando, erro TLS
- `1179:13136` Connect · estados do botão: Default, Loading and Disabled side by side (welcome never shows Disabled)

Medium and expanded, page "05 · Telas Tablet (App)", section `1181:6595`:

- Medium (834×1194): `1181:6596` padrão, `1181:6649` teclado aberto, `1181:6776` conectando, `1181:6833` erro · servidor inacessível, `1181:6884` erro · TLS (provisório), `1181:6931` tema Light · padrão
- Expanded (1194×834): `1181:6978` padrão, `1181:7025` teclado aberto, `1181:7148` conectando, `1181:7198` erro · servidor inacessível, `1181:7245` erro · TLS (provisório), `1181:7292` erro · TLS (provisório) · teclado aberto

### Layout
- One column, 480 dp wide at most with `space/2xl` padding on every side, centred between the insets, scrollable. Gaps: `space/lg` under the logo, `space/sm` under the title, `space/2xl` between the header, the field and the button.
- Keyboard open: the window is resized (`imePadding`), the column centres in the space above the keyboard and scrolls when it does not fit. The field asks for the URL keyboard (`WELC-C8`).
- No rail, no bottom bar, no top bar.

### Copy (string resources of the module, `WELC-G1`)

| Key (proposed) | English | Portuguese |
|---|---|---|
| `welcome_welcome_title` (exists) | Welcome to Gatuno | Bem-vindo ao Gatuno |
| `welcome_welcome_instructions` (exists) | Please enter your server API URL to continue. | Por favor, insira a URL da API do seu servidor para continuar. |
| field label (v0.4.1 `settingsApiUrlLabel`) | API Base URL | URL Base da API |
| field hint (v0.4.1 `settingsApiUrlHint`) | http://your-api.com/api | http://sua-api.com/api |
| button (v0.4.1 `welcomeConnect`) | Connect | Conectar |
| error: invalid URL | Enter a valid server URL, for example https://example.com/api. | Digite uma URL de servidor válida, por exemplo https://example.com/api. |
| error: unreachable | Could not reach the server. Check the URL and your connection. | Não foi possível acessar o servidor. Verifique a URL e a sua conexão. |
| error: not a Gatuno server | The server answered, but it is not a Gatuno server. Check the URL. | O servidor respondeu, mas não é um servidor Gatuno. Verifique a URL. |
| error: TLS (provisional until #434) | The server's certificate is not trusted. If the server uses its own certificate, install it as a CA certificate in this device's security settings, then connect again. | O certificado do servidor não é confiável. Se o servidor usa um certificado próprio, instale-o como certificado de CA nas configurações de segurança deste aparelho e conecte de novo. |
| error: server too old | This server is too old for this app. Update the Gatuno server, then connect again. | Este servidor é antigo demais para este app. Atualize o servidor Gatuno e conecte de novo. |
| error: could not save | Could not save the server URL on this device. Try again. | Não foi possível salvar a URL do servidor neste aparelho. Tente de novo. |

The frames draw the Portuguese column, the longer of the two. At 342 dp the title and the instructions take two lines each, the TLS message four and the other messages two; at 432 dp the title takes one line, the TLS message three and the unreachable message one. The Help text wraps to the field width.

### Components and tokens
- `Core/Atom/Marca/Logo` (80 dp), `App/Atom/Campo/Texto` (State=Empty, Focused, Disabled, Error), `Core/Atom/Botão` Primary (State=Default, Loading, Disabled), `App/Atom/Barra de status`, `App/Atom/Barra de gestos`, `Core/Atom/Ícone/arrow-up`, `arrow-left` and `arrow-right` (keyboard stand-in).
- Besides the tokens above: `color/secondary`, `color/hover`, `color/text-secondary`, `space/xs`, `space/sm`, `space/lg`, `space/2xl`, `space/3xl`, `Corpo/Pequeno`, `Interface/Título`.

### Accessibility
- The title is a heading and the error is a live region (`WELC-G5`, `WELC-G6`); both are semantics, with no visual mark.
- The error is the field's error text (`WELC-A3`), in `color/danger` on `color/app-background`: the pairs measured above apply (3.5:1 in Light with the v0.4.1 value; Light `color/danger` is `#e30000` since #387, 4.2:1). The red outline is not the only signal: the message says what failed.
- Connecting: the disabled field is the component at 38% opacity, so the kept URL is below 3:1 by design; the busy state is announced by the button, which keeps its name.
- Touch targets: the field and the button are 48 dp high.

### Open
- The TLS text and its frames are provisional until #434 decides; #401 is reopened then.
- The first set-up command also fails with a typed error when a URL is already saved (#402). The welcome screen is shown only when none is saved, so no frame is drawn for it.
- Component gaps found while drawing are on #386 (see "Welcome states (#401)" in DESIGN.md).
