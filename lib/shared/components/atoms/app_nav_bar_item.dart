import 'package:flutter/material.dart';
import '../../../core/theme/semantic_colors.dart';

/// One destination of the bottom bar or the rail: an icon in an indicator pill
/// over a label (Figma `Shell/Item da barra inferior`). It fills the space its
/// parent gives it; the bar wraps it in `Expanded`.
class AppNavBarItem extends StatelessWidget {
  final IconData icon;

  final String label;
  final bool isSelected;
  final VoidCallback onTap;

  /// Drawn over the icon's top right corner (an unread count, for example).
  final Widget? badge;

  const AppNavBarItem({
    super.key,
    required this.icon,
    required this.label,
    required this.isSelected,
    required this.onTap,
    this.badge,
  });

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    // Figma: only the icon takes the accent when selected; the label goes to
    // `color/text`.
    final iconColor = isSelected ? theme.colorScheme.primary : theme.mutedColor;
    final labelColor = isSelected
        ? theme.colorScheme.onSurface
        : theme.mutedColor;

    return Semantics(
      button: true,
      selected: isSelected,
      label: label,
      excludeSemantics: true,
      onTap: onTap,
      child: InkResponse(
        onTap: onTap,
        highlightShape: BoxShape.rectangle,
        borderRadius: BorderRadius.circular(16),
        // Figma pads 12 dp above and 16 dp below, not centred. Only the top is
        // padded: the 16 dp below is the slack of the parent's 80 dp, which can
        // give way when the text scale grows.
        child: Padding(
          padding: const EdgeInsets.only(top: 12),
          child: Column(
            children: [
              // `Ink`, not `Container`: a filled Container would paint over
              // the tap feedback.
              Ink(
                width: 64,
                height: 32,
                decoration: BoxDecoration(
                  color: isSelected
                      ? theme.selectedSubtleColor
                      : Colors.transparent,
                  borderRadius: BorderRadius.circular(16),
                ),
                child: Center(
                  child: Stack(
                    clipBehavior: Clip.none,
                    children: [
                      Icon(icon, size: 24, color: iconColor),
                      if (badge != null)
                        Positioned(top: -4, right: -6, child: badge!),
                    ],
                  ),
                ),
              ),
              const SizedBox(height: 4),
              Text(
                label,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: theme.textTheme.labelSmall?.copyWith(color: labelColor),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
