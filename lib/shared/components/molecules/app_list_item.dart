import 'package:flutter/material.dart';

import '../../../core/theme/semantic_colors.dart';
import '../atoms/app_icon_tile.dart';
import '../atoms/app_row_labels.dart';
import '../atoms/app_tappable.dart';

/// A tappable list row (Figma `App/Molecule/Lista/Item`): icon tile, title,
/// description and, by default, a chevron on the trailing edge. A screen
/// reader hears the row as one button.
///
/// The row has no horizontal padding; the caller pads it like its neighbours.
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

  /// The row whose page is open beside the list (list-detail layouts): drawn
  /// with a `primary-15` fill and announced as selected.
  final bool selected;

  const AppListItem({
    super.key,
    this.icon,
    required this.title,
    this.subtitle,
    required this.onTap,
    this.showChevron = true,
    this.selected = false,
  });

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final icon = this.icon;
    return MergeSemantics(
      child: Semantics(
        button: true,
        enabled: onTap != null,
        // Null, not false: only the open row of a list-detail layout speaks.
        selected: selected ? true : null,
        // The fill is the Material under the ink, so the ripple shows on the
        // selected row too.
        child: Material(
          color: selected
              ? Theme.of(context).selectedSubtleColor
              : Colors.transparent,
          child: AppTappable(
            onTap: onTap,
            // Rows run edge to edge: the ink is not rounded.
            borderRadius: BorderRadius.zero,
            child: ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 56),
              child: Padding(
                padding: const EdgeInsets.symmetric(vertical: 12),
                child: Row(
                  children: [
                    if (icon != null) ...[
                      AppIconTile(icon: icon),
                      const SizedBox(width: 12),
                    ],
                    Expanded(
                      child: AppRowLabels(title: title, subtitle: subtitle),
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
      ),
    );
  }
}
