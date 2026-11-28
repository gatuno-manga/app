import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/core/layout/adaptive_columns.dart';

void main() {
  int columns(double width, double min, double gap) =>
      adaptiveColumnCount(availableWidth: width, minItemWidth: min, gap: gap);

  test('fits as many minimum-width columns as the width allows', () {
    // 160 dp cards, 16 dp gaps: n columns need 176n - 16.
    expect(columns(160, 160, 16), 1);
    expect(columns(335, 160, 16), 1);
    expect(columns(336, 160, 16), 2);
    expect(columns(706, 160, 16), 4); // 834 dp window, rail and padding off
    expect(columns(1066, 160, 16), 6); // 1194 dp window
  });

  test('list rows of 320 dp without gaps', () {
    expect(columns(706, 320, 0), 2);
    expect(columns(1066, 320, 0), 3);
  });

  test('is never below one column', () {
    expect(columns(50, 160, 16), 1);
    expect(columns(0, 160, 16), 1);
  });
}
