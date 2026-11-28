import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/core/theme/theme.dart';
import 'package:gatuno/shared/components/atoms/app_switch.dart';

void main() {
  Future<void> pump(WidgetTester tester, AppSwitch control) =>
      tester.pumpWidget(
        MaterialApp(
          theme: AppTheme.darkTheme,
          home: Scaffold(body: Center(child: control)),
        ),
      );

  group('AppSwitch', () {
    testWidgets('reports the toggled value', (tester) async {
      bool? received;
      await pump(
        tester,
        AppSwitch(value: false, onChanged: (v) => received = v),
      );

      await tester.tap(find.byType(Switch));
      expect(received, isTrue);
    });

    testWidgets('is disabled without onChanged', (tester) async {
      await pump(tester, const AppSwitch(value: true, onChanged: null));

      expect(tester.widget<Switch>(find.byType(Switch)).onChanged, isNull);
    });

    testWidgets('exposes the semantic label when given', (tester) async {
      await pump(
        tester,
        AppSwitch(value: true, onChanged: (_) {}, semanticLabel: 'Dyslexia'),
      );

      expect(find.bySemanticsLabel('Dyslexia'), findsOneWidget);
    });
  });
}
