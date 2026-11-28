import 'dart:ui';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../../../core/theme/app_palette.dart';
import '../../../core/theme/theme.dart';

/// Widest a side sheet gets (DESIGN.md, "Sheets on wide screens").
const double appSideSheetWidth = 360;

/// A modal sheet on the right edge of the area it is stacked over, under a
/// `color/app-background` scrim at 60%. The expanded-window counterpart of
/// the bottom sheet.
///
/// It is an overlay the page stacks on its content, not a route, so the page
/// keeps the sheet's state when the window changes size class. The scrim,
/// Esc and the system back gesture call [onDismiss].
class AppSideSheet extends StatelessWidget {
  final Widget child;
  final VoidCallback onDismiss;

  /// Announced by screen readers as the name of the dialog.
  final String semanticLabel;

  const AppSideSheet({
    super.key,
    required this.child,
    required this.onDismiss,
    required this.semanticLabel,
  });

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final palette = theme.extension<GatunoColors>()?.palette ?? lightPalette;
    return PopScope(
      canPop: false,
      onPopInvokedWithResult: (didPop, _) {
        if (!didPop) onDismiss();
      },
      child: CallbackShortcuts(
        bindings: {const SingleActivator(LogicalKeyboardKey.escape): onDismiss},
        child: FocusScope(
          autofocus: true,
          child: Stack(
            children: [
              Positioned.fill(
                child: Semantics(
                  button: true,
                  label: MaterialLocalizations.of(
                    context,
                  ).modalBarrierDismissLabel,
                  onTap: onDismiss,
                  child: GestureDetector(
                    behavior: HitTestBehavior.opaque,
                    onTap: onDismiss,
                    child: ColoredBox(
                      color: palette.appBackground.withValues(alpha: 0.6),
                      child: const SizedBox.expand(),
                    ),
                  ),
                ),
              ),
              Align(
                alignment: AlignmentDirectional.centerEnd,
                child: SizedBox(
                  width: appSideSheetWidth,
                  child: Semantics(
                    scopesRoute: true,
                    namesRoute: true,
                    explicitChildNodes: true,
                    label: semanticLabel,
                    // The same glass as the bottom sheet: the panel is
                    // translucent, so without the blur the page shows through.
                    child: ClipRect(
                      child: BackdropFilter(
                        filter: ImageFilter.blur(sigmaX: 12, sigmaY: 12),
                        child: Material(
                          color: palette.contextMenuBackground,
                          shape: BorderDirectional(
                            start: BorderSide(color: palette.border),
                          ),
                          child: SafeArea(child: child),
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
