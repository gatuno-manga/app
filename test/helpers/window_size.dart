import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

/// Phone, tablet portrait and tablet landscape widths from the #171 frames.
const double phoneWidth = 390;
const double tabletPortraitWidth = 834;
const double tabletLandscapeWidth = 1194;

/// Sizes the test window to [size] logical pixels (device pixel ratio 1) and
/// restores the default when the test ends. The test binding's default
/// window is 800 dp wide, which is a medium window.
void setWindowSize(WidgetTester tester, Size size) {
  tester.view.devicePixelRatio = 1;
  tester.view.physicalSize = size;
  addTearDown(tester.view.reset);
}

/// A phone: 390 dp wide, compact.
void usePhoneWindow(WidgetTester tester) =>
    setWindowSize(tester, const Size(phoneWidth, 844));
