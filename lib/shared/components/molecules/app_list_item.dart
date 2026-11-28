import 'package:flutter/material.dart';

/// A tappable list row (Figma `App/Molecule/Lista/Item`): icon tile, title,
/// description and, by default, a chevron on the trailing edge. A screen
/// reader hears the row as one button.
///
/// The row has no horizontal padding; the caller pads it like its neighbours.
// TODO: draw the tap surface with `AppTappable` once #122 lands it.
class AppListItem extends StatelessWidget {
  /// Null drops the icon tile.
  final IconData? icon;
  final String title;

  /// Null hides the description.
  final String? subtitle;

  /// Null disables the row.
  final VoidCallback? onTap;

  /// Hide the chevron for rows that act in place (share, open).
  final bool showChevron;

  const AppListItem({
    super.key,
    this.icon,
    required this.title,
    this.subtitle,
    required this.onTap,
    this.showChevron = true,
  });

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final icon = this.icon;
    final subtitle = this.subtitle;
    return MergeSemantics(
      child: Semantics(
        button: true,
        enabled: onTap != null,
        child: InkWell(
          onTap: onTap,
          child: ConstrainedBox(
            constraints: const BoxConstraints(minHeight: 56),
            child: Padding(
              padding: const EdgeInsets.symmetric(vertical: 12),
              child: Row(
                children: [
                  if (icon != null) ...[
                    DecoratedBox(
                      decoration: BoxDecoration(
                        // `color/hover`: text at 8%, visible on every surface.
                        color: scheme.onSurface.withValues(alpha: 0.08),
                        borderRadius: const BorderRadius.all(
                          Radius.circular(8),
                        ),
                      ),
                      child: SizedBox.square(
                        dimension: 40,
                        child: Icon(icon, color: scheme.onSurface),
                      ),
                    ),
                    const SizedBox(width: 12),
                  ],
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(title, style: theme.textTheme.labelLarge),
                        if (subtitle != null)
                          Text(
                            subtitle,
                            style: theme.textTheme.labelSmall?.copyWith(
                              color: scheme.onSurfaceVariant,
                            ),
                          ),
                      ],
                    ),
                  ),
                  if (showChevron) ...[
                    const SizedBox(width: 12),
                    Icon(Icons.chevron_right, color: scheme.onSurfaceVariant),
                  ],
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
