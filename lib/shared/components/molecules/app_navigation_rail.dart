import 'package:flutter/material.dart';
import 'package:gatuno/l10n/app_localizations.dart';
import '../atoms/app_nav_bar_item.dart';
import 'app_nav_destination.dart';

/// The navigation rail for medium and expanded windows: the same destinations
/// as [AppBottomNavBar], top-aligned in an 80 dp column (Figma
/// `Shell/Trilho de navegação`).
class AppNavigationRail extends StatelessWidget {
  static const double width = 80;
  static const double _itemExtent = 80;
  static const double _itemGap = 12;
  static const double _topPadding = 24;

  final int currentIndex;
  final ValueChanged<int> onTap;

  const AppNavigationRail({
    super.key,
    required this.currentIndex,
    required this.onTap,
  });

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final destinations = AppNavDestination.of(AppLocalizations.of(context)!);

    return Container(
      width: width,
      decoration: BoxDecoration(
        color: theme.scaffoldBackgroundColor,
        border: Border(
          right: BorderSide(
            color: theme.dividerTheme.color ?? theme.dividerColor,
            width: 1,
          ),
        ),
      ),
      child: SafeArea(
        right: false,
        // See AppBottomNavBar: the ink needs a Material above the opaque bar.
        child: Material(
          type: MaterialType.transparency,
          child: Padding(
            padding: const EdgeInsets.only(top: _topPadding),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (var i = 0; i < destinations.length; i++) ...[
                  if (i > 0) const SizedBox(height: _itemGap),
                  SizedBox(
                    height: _itemExtent,
                    child: AppNavBarItem(
                      icon: destinations[i].icon,
                      selectedIcon: destinations[i].selectedIcon,
                      label: destinations[i].label,
                      isSelected: currentIndex == i,
                      onTap: () => onTap(i),
                    ),
                  ),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}
