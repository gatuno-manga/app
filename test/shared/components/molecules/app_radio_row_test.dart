import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/shared/components/molecules/app_radio_row.dart';

void main() {
  Future<List<int?>> pump(WidgetTester tester, {int? selected = 1}) async {
    final changes = <int?>[];
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: RadioGroup<int>(
            groupValue: selected,
            onChanged: changes.add,
            child: const Column(
              children: [
                AppRadioRow<int>(value: 1, label: 'One minute'),
                AppRadioRow<int>(value: 5, label: 'Five minutes'),
              ],
            ),
          ),
        ),
      ),
    );
    return changes;
  }

  testWidgets('shows a label per row and marks the selected one', (
    tester,
  ) async {
    await pump(tester);

    expect(find.text('One minute'), findsOneWidget);
    expect(find.text('Five minutes'), findsOneWidget);
    Color? fill(int value, Set<WidgetState> states) => tester
        .widget<Radio<int>>(
          find.byWidgetPredicate((w) => w is Radio<int> && w.value == value),
        )
        .fillColor
        ?.resolve(states);
    final primary = Theme.of(
      tester.element(find.text('One minute')),
    ).colorScheme.primary;
    expect(fill(1, {WidgetState.selected}), primary);
    expect(fill(5, <WidgetState>{}), isNot(primary));
  });

  testWidgets('a tap anywhere on the row picks its value', (tester) async {
    final changes = await pump(tester);

    await tester.tap(find.text('Five minutes'));

    expect(changes, [5]);
  });

  testWidgets('is at least 56 dp high', (tester) async {
    await pump(tester);

    final size = tester.getSize(find.byType(AppRadioRow<int>).first);
    expect(size.height, greaterThanOrEqualTo(56));
  });

  testWidgets('without a RadioGroup the tap does nothing and does not throw', (
    tester,
  ) async {
    await tester.pumpWidget(
      const MaterialApp(
        home: Scaffold(body: AppRadioRow<int>(value: 1, label: 'Solo')),
      ),
    );

    await tester.tap(find.text('Solo'));

    expect(tester.takeException(), isNull);
  });
}
