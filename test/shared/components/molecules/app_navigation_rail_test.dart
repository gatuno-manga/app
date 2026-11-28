import 'dart:ui' show Tristate;
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/shared/components/molecules/app_navigation_rail.dart';
import '../../../helpers/pump_app.dart';

void main() {
  Future<void> pumpRail(
    WidgetTester tester, {
    int currentIndex = 0,
    ValueChanged<int>? onTap,
  }) => tester.pumpApp(
    Scaffold(
      body: Row(
        children: [
          AppNavigationRail(currentIndex: currentIndex, onTap: onTap ?? (_) {}),
          const Expanded(child: SizedBox()),
        ],
      ),
    ),
  );

  testWidgets(
    'is 80 dp wide (plus its line) with the three labels top to bottom',
    (tester) async {
      await pumpRail(tester);

      // 80 dp of items plus the 1 dp line on the right.
      expect(tester.getSize(find.byType(AppNavigationRail)).width, 81);
      final dy = [
        for (final l in ['Home', 'Library', 'Books'])
          tester.getCenter(find.text(l)).dy,
      ];
      expect(dy, orderedEquals([...dy]..sort()));
      expect(
        dy.first - tester.getTopLeft(find.byType(AppNavigationRail)).dy,
        lessThan(100),
      );
    },
  );

  testWidgets('reports the tapped destination', (tester) async {
    final taps = <int>[];
    await pumpRail(tester, onTap: taps.add);

    await tester.tap(find.text('Library'));
    await tester.tap(find.text('Books'));

    expect(taps, [1, 2]);
  });

  testWidgets('marks the current destination selected', (tester) async {
    await pumpRail(tester, currentIndex: 2);

    final selected = tester.getSemantics(find.text('Books'));
    expect(selected.flagsCollection.isSelected, Tristate.isTrue);
  });
  testWidgets('gives the items the full 80 dp beside a cutout inset', (
    tester,
  ) async {
    await tester.pumpApp(
      MediaQuery(
        data: const MediaQueryData(padding: EdgeInsets.only(left: 47)),
        child: Scaffold(
          body: Row(
            children: [
              AppNavigationRail(currentIndex: 0, onTap: (_) {}),
              const Expanded(child: SizedBox()),
            ],
          ),
        ),
      ),
    );

    expect(tester.getSize(find.byType(AppNavigationRail)).width, 47 + 80 + 1);
    expect(tester.getSize(find.text('Library')).width, lessThanOrEqualTo(80));
  });
}
