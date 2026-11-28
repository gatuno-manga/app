import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/shared/components/atoms/app_fill_sliver.dart';

import 'package:gatuno/shared/components/atoms/app_clickable_action.dart';

void main() {
  group('Atoms', () {
    testWidgets('AppClickableAction triggers onPressed', (tester) async {
      var pressed = false;
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: AppClickableAction(
              tooltip: 'Test',
              onPressed: () => pressed = true,
              child: const Text('Click me'),
            ),
          ),
        ),
      );

      await tester.tap(find.text('Click me'));
      expect(pressed, isTrue);
    });

    testWidgets('AppClickableAction shows clipped ink', (tester) async {
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: AppClickableAction(
              tooltip: 'Test',
              onPressed: () {},
              child: const Text('Click me'),
            ),
          ),
        ),
      );

      final ink = tester.widget<InkWell>(find.byType(InkWell));
      expect(ink.borderRadius, isNotNull);
      expect(ink.onTap, isNotNull);
      expect(find.byTooltip('Test'), findsOneWidget);
    });

    testWidgets('AppFillSliver fills the space under other slivers', (
      tester,
    ) async {
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: CustomScrollView(
              slivers: [
                const SliverToBoxAdapter(child: SizedBox(height: 100)),
                AppFillSliver(child: Container(key: const Key('fill'))),
              ],
            ),
          ),
        ),
      );

      final view = tester.getSize(find.byType(CustomScrollView)).height;
      expect(tester.getSize(find.byKey(const Key('fill'))).height, view - 100);
    });
  });
}
