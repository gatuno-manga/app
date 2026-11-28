import 'package:flutter/material.dart';

/// A tappable surface with ink feedback clipped to [borderRadius]. Use it to
/// make a card, row or swatch tappable instead of building `InkWell` inline.
///
/// It adds no semantics: the caller wraps it in `Semantics` with the label
/// and role that fit.
class AppTappable extends StatelessWidget {
  final Widget child;

  /// Null disables the tap and its feedback.
  final VoidCallback? onTap;
  final BorderRadius borderRadius;

  const AppTappable({
    super.key,
    required this.child,
    required this.onTap,
    this.borderRadius = const BorderRadius.all(Radius.circular(8)),
  });

  @override
  Widget build(BuildContext context) {
    return InkWell(onTap: onTap, borderRadius: borderRadius, child: child);
  }
}
