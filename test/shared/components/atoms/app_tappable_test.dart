import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/shared/components/atoms/app_tappable.dart';

void main() {
  Future<void> pump(WidgetTester tester, VoidCallback? onTap) =>
      tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: Center(
              child: AppTappable(onTap: onTap, child: const Text('Row')),
            ),
          ),
        ),
      );

  group('AppTappable', () {
    testWidgets('calls onTap', (tester) async {
      var taps = 0;
      await pump(tester, () => taps++);

      await tester.tap(find.text('Row'));
      expect(taps, 1);
    });

    testWidgets('does nothing without onTap', (tester) async {
      await pump(tester, null);

      await tester.tap(find.text('Row'));
      expect(tester.widget<InkWell>(find.byType(InkWell)).onTap, isNull);
    });
  });
}
