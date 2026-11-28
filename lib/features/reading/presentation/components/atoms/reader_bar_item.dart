import 'package:flutter/material.dart';

import '../../../../../core/theme/semantic_colors.dart';
import '../../../../../shared/components/atoms/app_tappable.dart';

/// One action of the reader's bottom bar: an icon over a label (Figma
/// `App/Organism/Leitor/Barra inferior`). [highlighted] paints it in
/// `color/primary` (the forward action); a null [onTap] mutes it.
class ReaderBarItem extends StatelessWidget {
  final IconData icon;
  final String label;
  final VoidCallback? onTap;
  final bool highlighted;

  /// Read instead of [label] by a screen reader (for example a
  /// "not downloaded" explanation).
  final String? semanticLabel;

  const ReaderBarItem({
    super.key,
    required this.icon,
    required this.label,
    required this.onTap,
    this.highlighted = false,
    this.semanticLabel,
  });

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final enabled = onTap != null;
    final restingColor = theme.mutedColor;
    final color = !enabled
        ? scheme.onSurface.withValues(alpha: 0.38)
        : highlighted
        ? scheme.primary
        : restingColor;
    // `color/primary` is not 4.5:1 as small text on every theme (DESIGN.md
    // figma-contrast); only the icon, which needs 3:1, keeps it and the label uses `color/text`.
    final labelColor = enabled && highlighted ? scheme.onSurface : color;
    return Semantics(
      button: true,
      enabled: enabled,
      label: semanticLabel ?? label,
      excludeSemantics: true,
      onTap: onTap,
      child: AppTappable(
        onTap: onTap,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 48, minWidth: 48),
          child: Padding(
            padding: const EdgeInsets.symmetric(vertical: 4, horizontal: 8),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                Icon(icon, color: color),
                const SizedBox(height: 2),
                Text(
                  label,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: theme.textTheme.labelSmall?.copyWith(
                    color: labelColor,
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
