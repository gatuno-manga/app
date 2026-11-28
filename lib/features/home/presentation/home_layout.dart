import 'package:flutter/widgets.dart';

import '../../../core/layout/window_size_class.dart';

/// How Home lays out per window size class (DESIGN.md, "Window size classes
/// and tablets"). Compact keeps the phone values.
abstract final class HomeLayout {
  /// Side padding of the section headers, the rows and the CTA card.
  static double sidePadding(WindowSizeClass sizeClass) =>
      sizeClass.isMediumUp ? 24 : 16;

  /// Carousel height: capped on tablets instead of growing with the window.
  static double carouselHeight(WindowSizeClass sizeClass) =>
      sizeClass.isMediumUp ? 360 : 350;

  /// Cards shown at once in a book row, or null for the fixed phone card
  /// width.
  static int? cardsPerRow(WindowSizeClass sizeClass) => switch (sizeClass) {
    WindowSizeClass.compact => null,
    WindowSizeClass.medium => 4,
    WindowSizeClass.expanded => 6,
  };

  /// Widest the glass panel of the tablet carousel gets, side padding
  /// excluded.
  static const double carouselPanelMaxWidth = 646;
}

extension HomeLayoutContext on BuildContext {
  double get homeSidePadding => HomeLayout.sidePadding(windowSizeClass);
}
