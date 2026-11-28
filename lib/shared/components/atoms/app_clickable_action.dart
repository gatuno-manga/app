import 'package:flutter/material.dart';

import 'app_tappable.dart';

class AppClickableAction extends StatelessWidget {
  final Widget child;
  final String tooltip;
  final VoidCallback? onPressed;
  final EdgeInsets padding;

  /// Clips the ink; match the shape of the child.
  final BorderRadius borderRadius;

  const AppClickableAction({
    super.key,
    required this.child,
    required this.tooltip,
    this.onPressed,
    this.padding = const EdgeInsets.symmetric(horizontal: 12.0),
    this.borderRadius = const BorderRadius.all(Radius.circular(24)),
  });

  @override
  Widget build(BuildContext context) {
    return Semantics(
      button: onPressed != null,
      label: tooltip,
      child: Tooltip(
        message: tooltip,
        child: AppTappable(
          onTap: onPressed,
          borderRadius: borderRadius,
          child: Padding(
            padding: padding,
            child: Center(child: child),
          ),
        ),
      ),
    );
  }
}
