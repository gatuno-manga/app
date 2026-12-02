import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

/// The [SystemUiOverlayStyle] the engine would apply for the pixel at
/// [position] (the status bar sits at the top edge), found the way the
/// framework finds it: the deepest `AnnotatedRegion` covering that point.
SystemUiOverlayStyle? overlayStyleAt(
  WidgetTester tester, [
  Offset position = Offset.zero,
]) {
  final layer = tester.binding.renderViews.first.debugLayer;
  return layer?.find<SystemUiOverlayStyle>(position);
}
