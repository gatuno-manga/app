import 'package:flutter/material.dart';

import '../../../core/theme/semantic_colors.dart';
import '../atoms/app_tappable.dart';

/// A single-choice row (Figma `App/Molecule/Rádio/Item`): a radio and a
/// `Corpo/Grande` label, 56 dp high with 16 dp side padding. Tapping anywhere
/// on the row picks it, and a screen reader hears one radio button.
///
/// Place the rows under a [RadioGroup] of the same type, which owns the
/// selected value and the change callback; without one the row is inert.
class AppRadioRow<T> extends StatelessWidget {
  final T value;
  final String label;

  const AppRadioRow({super.key, required this.value, required this.label});

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final registry = RadioGroup.maybeOf<T>(context);
    return MergeSemantics(
      child: AppTappable(
        borderRadius: BorderRadius.zero,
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
                      fillColor: WidgetStateProperty.resolveWith(
                        (states) => states.contains(WidgetState.selected)
                            ? scheme.primary
                            : theme.mutedColor,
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
