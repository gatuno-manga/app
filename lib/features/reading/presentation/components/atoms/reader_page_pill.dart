import 'package:flutter/material.dart';

/// The rounded progress label of the reader, such as "Pág. 12 de 19 · 63%"
/// (Figma `Core/Atom/Leitor/Indicador de página`).
class ReaderPagePill extends StatelessWidget {
  final String label;

  const ReaderPagePill({super.key, required this.label});

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    return DecoratedBox(
      decoration: BoxDecoration(
        color: scheme.surface.withValues(alpha: 0.9),
        border: Border.all(color: scheme.outlineVariant),
        borderRadius: const BorderRadius.all(Radius.circular(999)),
      ),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
        child: Text(
          label,
          style: theme.textTheme.labelMedium?.copyWith(color: scheme.onSurface),
        ),
      ),
    );
  }
}
