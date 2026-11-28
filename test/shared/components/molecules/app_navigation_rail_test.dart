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

  testWidgets('is 80 dp wide with the three labels top to bottom', (
    tester,
  ) async {
    await pumpRail(tester);

    expect(tester.getSize(find.byType(AppNavigationRail)).width, 80);
    final dy = [
      for (final l in ['Home', 'Library', 'Books'])
        tester.getCenter(find.text(l)).dy,
    ];
    expect(dy, orderedEquals([...dy]..sort()));
    expect(dy.first, lessThan(200));
  });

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
}
