import 'package:flutter/material.dart';

/// A sliver that fills the space left under the other slivers, for loading,
/// error and empty placeholders that sit in the middle of the screen. It never
/// scrolls on its own (`hasScrollBody: false`).
class AppFillSliver extends StatelessWidget {
  final Widget child;

  const AppFillSliver({super.key, required this.child});

  @override
  Widget build(BuildContext context) {
    return SliverFillRemaining(hasScrollBody: false, child: child);
  }
}
