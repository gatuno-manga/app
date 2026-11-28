import 'package:flutter/material.dart';
import 'package:gatuno/l10n/app_localizations.dart';
import '../../icons/icons.dart';
import '../atoms/app_nav_bar_item.dart';

/// Data for one top-level destination; it lives beside the two widgets that
/// draw it. One top-level destination of the shell. [AppBottomNavBar] and
/// [AppNavigationRail] draw the same list, in the order of the shell's
/// branches.
class AppNavDestination {
  final IconData icon;
  final String label;

  const AppNavDestination({required this.icon, required this.label});

  /// The item both bars draw for this destination.
  AppNavBarItem toItem({
    required bool isSelected,
    required VoidCallback onTap,
  }) => AppNavBarItem(
    icon: icon,
    label: label,
    isSelected: isSelected,
    onTap: onTap,
  );

  /// Início, Biblioteca and Livros.
  static List<AppNavDestination> of(AppLocalizations l10n) => [
    AppNavDestination(icon: AppIcons.home, label: l10n.homeTitle),
    AppNavDestination(icon: AppIcons.bookmark, label: l10n.libraryTitle),
    AppNavDestination(icon: AppIcons.bookOpen, label: l10n.booksTitle),
  ];
}
