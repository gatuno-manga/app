import 'package:flutter/material.dart';

/// The 40 dp rounded icon tile that leads settings rows (Figma icon tile of
/// `Core/Molecule/Interruptor/Item` and `App/Molecule/Lista/Item`).
class AppIconTile extends StatelessWidget {
  final IconData icon;

  const AppIconTile({super.key, required this.icon});

  @override
  Widget build(BuildContext context) {
    final onSurface = Theme.of(context).colorScheme.onSurface;
    return DecoratedBox(
      decoration: BoxDecoration(
        // `color/hover`: text at 8%, visible on every surface.
        color: onSurface.withValues(alpha: 0.08),
        borderRadius: const BorderRadius.all(Radius.circular(8)),
      ),
      child: SizedBox.square(
        dimension: 40,
        child: Icon(icon, color: onSurface),
      ),
    );
  }
}
