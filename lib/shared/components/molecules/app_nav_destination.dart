import 'package:flutter/material.dart';
import 'package:gatuno/l10n/app_localizations.dart';

/// One top-level destination of the shell. [AppBottomNavBar] and
/// [AppNavigationRail] draw the same list, in the order of the shell's
/// branches.
class AppNavDestination {
  final IconData icon;
  final IconData selectedIcon;
  final String label;

  const AppNavDestination({
    required this.icon,
    required this.selectedIcon,
    required this.label,
  });

  /// Início, Biblioteca and Livros.
  static List<AppNavDestination> of(AppLocalizations l10n) => [
    AppNavDestination(
      icon: Icons.home_outlined,
      selectedIcon: Icons.home,
      label: l10n.homeTitle,
    ),
    AppNavDestination(
      icon: Icons.bookmark_border,
      selectedIcon: Icons.bookmark,
      label: l10n.libraryTitle,
    ),
    AppNavDestination(
      icon: Icons.book_outlined,
      selectedIcon: Icons.book,
      label: l10n.booksTitle,
    ),
  ];
}
