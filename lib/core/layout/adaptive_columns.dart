import 'dart:math' as math;

/// How many columns of at least [minItemWidth] fit in [availableWidth] with
/// [gap] between them; always at least one. Adaptive grids use it instead of
/// a fixed column count (DESIGN.md, "Window size classes and tablets").
int adaptiveColumnCount({
  required double availableWidth,
  required double minItemWidth,
  required double gap,
}) {
  final columns = ((availableWidth + gap) / (minItemWidth + gap)).floor();
  return math.max(1, columns);
}
