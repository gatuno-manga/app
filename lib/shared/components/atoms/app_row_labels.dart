import 'package:flutter/material.dart';

/// The title and optional description of a settings row, in the label styles
/// of `Core/Molecule/Interruptor/Item` and `App/Molecule/Lista/Item`.
class AppRowLabels extends StatelessWidget {
  final String title;

  /// Null hides the description.
  final String? subtitle;

  const AppRowLabels({super.key, required this.title, this.subtitle});

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final subtitle = this.subtitle;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(title, style: theme.textTheme.labelLarge),
        if (subtitle != null)
          Text(
            subtitle,
            style: theme.textTheme.labelSmall?.copyWith(
              color: theme.colorScheme.onSurfaceVariant,
            ),
          ),
      ],
    );
  }
}
