import 'package:flutter/material.dart';

/// The thin reading progress line under the top bar (Figma
/// `Core/Organism/Leitor/Progresso por página`). [value] is 0 to 1.
class ReaderProgressBar extends StatelessWidget {
  final double value;

  const ReaderProgressBar({super.key, required this.value});

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return ExcludeSemantics(
      child: LinearProgressIndicator(
        value: value.clamp(0.0, 1.0),
        minHeight: 3,
        color: scheme.primary,
        backgroundColor: scheme.onSurface.withValues(alpha: 0.2),
      ),
    );
  }
}
