import 'package:flutter/material.dart';
import 'package:gatuno/l10n/app_localizations.dart';
import '../atoms/app_nav_bar_item.dart';
import 'app_nav_destination.dart';

/// The phone bottom bar: Início, Biblioteca and Livros, in the order of the
/// shell's branches. 80 dp tall (Figma `Shell/Barra inferior`), plus the
/// system gesture inset below it.
class AppBottomNavBar extends StatelessWidget {
  static const double height = 80;

  final int currentIndex;
  final ValueChanged<int> onTap;

  const AppBottomNavBar({
    super.key,
    required this.currentIndex,
    required this.onTap,
  });

  @override
  Widget build(BuildContext context) {
    final destinations = AppNavDestination.of(AppLocalizations.of(context)!);
    final theme = Theme.of(context);

    return Container(
      decoration: BoxDecoration(
        color: theme.scaffoldBackgroundColor,
        border: Border(
          top: BorderSide(
            color: theme.dividerTheme.color ?? theme.dividerColor,
            width: 1,
          ),
        ),
      ),
      child: SafeArea(
        top: false,
        // The bar's opaque background would paint over the items' ink, so the
        // ink needs a Material of its own above it.
        child: Material(
          type: MaterialType.transparency,
          child: SizedBox(
            height: height,
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (var i = 0; i < destinations.length; i++)
                  Expanded(
                    child: AppNavBarItem(
                      icon: destinations[i].icon,
                      selectedIcon: destinations[i].selectedIcon,
                      label: destinations[i].label,
                      isSelected: currentIndex == i,
                      onTap: () => onTap(i),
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
