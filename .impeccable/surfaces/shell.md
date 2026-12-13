# Surface: Navigation shell

Anchors the app shell for `/impeccable critique` and related commands: the bottom bar and rail, the top bar variants, the offline banner, the error, splash, init-error and changing-server screens, at every window size class. Facts come from the Gatuno Figma file (key `QlUrvomONqwfefHCwTg0Hh`) and `DESIGN.md` "Navigation shell for Compose (#388)". Token keys refer to `.impeccable/design.json`.

## Route
- Figma: the shell sections "Shell de navegação" (mobile `1164:14533`, tablet `1165:17157`).
- Code: no route of its own; the shell wraps the tab routes of `home`, `library` and `browse` (module `app`, rows `HOME-C13`, `HOME-A5`, `HOME-O5`, `HOME-C18`, `SET-C16`).

## Figma frames
- Bottom bar (compact), rail (medium and expanded), top bar variants, offline banner, error screen, splash, init-error and changing-server screens; node ids are listed in `DESIGN.md`.

## Tokens used
- `color/app-background`
- `color/text`
- `color/text-muted`
- `color/primary`
- `color/primary-15`
- `color/border`
- `color/overlay`
- `Código/Mono`
- `size/breakpoint-medium`
- `size/breakpoint-expanded`
- `size/rail`
- `size/pane-list`
- `size/pane-detail-max`

## Gaps
- See `DESIGN.md` "Figma vs code gaps".
