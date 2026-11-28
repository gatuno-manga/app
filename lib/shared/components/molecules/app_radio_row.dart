import 'package:flutter/material.dart';

import '../../../core/theme/theme.dart';

/// A single-choice row (Figma `App/Molecule/Rádio/Item`): a radio and a
/// `Corpo/Grande` label, 56 dp high with 16 dp side padding. Tapping anywhere
/// on the row picks it, and a screen reader hears one radio button.
///
/// Place the rows under a [RadioGroup] of the same type, which owns the
/// selected value and the change callback.
class AppRadioRow<T> extends StatelessWidget {
  final T value;
  final String label;

  const AppRadioRow({super.key, required this.value, required this.label});

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final secondary =
        theme.extension<GatunoColors>()?.palette.textSecondary ??
        scheme.onSurfaceVariant;
    final registry = RadioGroup.maybeOf<T>(context);
    final selected = registry?.groupValue == value;
    return MergeSemantics(
      child: InkWell(
        onTap: registry == null ? null : () => registry.onChanged(value),
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 56),
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 16),
            child: Row(
              children: [
                // Decorative: the row itself is the tap target.
                ExcludeFocus(
                  child: IgnorePointer(
                    child: Radio<T>(
                      value: value,
                      activeColor: scheme.primary,
                      fillColor: WidgetStateProperty.all(
                        selected ? scheme.primary : secondary,
                      ),
                    ),
                  ),
                ),
                const SizedBox(width: 16),
                Expanded(child: Text(label, style: theme.textTheme.bodyLarge)),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
