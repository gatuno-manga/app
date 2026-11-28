import 'package:flutter/widgets.dart';

/// Material 3 window size classes, the breakpoints every adaptive layout in the
/// app reads (DESIGN.md, "Window size classes and tablets").
enum WindowSizeClass {
  /// Below [mediumMinWidth]: phones; bottom navigation bar.
  compact,

  /// [mediumMinWidth] to just below [expandedMinWidth]: navigation rail.
  medium,

  /// [expandedMinWidth] and up: navigation rail.
  expanded;

  static const double mediumMinWidth = 600;
  static const double expandedMinWidth = 840;

  /// The class for a window [width] in dp.
  static WindowSizeClass fromWidth(double width) {
    if (width >= expandedMinWidth) return WindowSizeClass.expanded;
    if (width >= mediumMinWidth) return WindowSizeClass.medium;
    return WindowSizeClass.compact;
  }

  bool get isCompact => this == WindowSizeClass.compact;

  /// Medium or expanded.
  bool get isMediumUp => this != WindowSizeClass.compact;
}

extension WindowSizeClassContext on BuildContext {
  /// The class of the current window width. Rebuilds only when the width
  /// changes.
  WindowSizeClass get windowSizeClass =>
      WindowSizeClass.fromWidth(MediaQuery.sizeOf(this).width);
}
