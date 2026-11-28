import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/shared/components/atoms/app_max_width.dart';

Future<void> _pump(WidgetTester tester, Size size, {double? maxWidth}) async {
  tester.view.physicalSize = size;
  tester.view.devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  await tester.pumpWidget(
    MaterialApp(
      home: Scaffold(
        body: SingleChildScrollView(
          child: AppMaxWidth(
            maxWidth: maxWidth ?? AppMaxWidth.form,
            child: const SizedBox(
              key: Key('content'),
              width: double.infinity,
              height: 40,
            ),
          ),
        ),
      ),
    ),
  );
}

void main() {
  group('AppMaxWidth', () {
    testWidgets('fills a narrow window', (tester) async {
      await _pump(tester, const Size(390, 844));
      expect(tester.getSize(find.byKey(const Key('content'))).width, 390);
    });

    for (final size in const [Size(834, 1194), Size(1194, 834)]) {
      testWidgets('caps at the form width and centers at ${size.width}', (
        tester,
      ) async {
        await _pump(tester, size);
        final rect = tester.getRect(find.byKey(const Key('content')));
        expect(rect.width, AppMaxWidth.form);
        expect(rect.center.dx, size.width / 2);
      });
    }

    testWidgets('takes a custom width', (tester) async {
      await _pump(tester, const Size(1194, 834), maxWidth: AppMaxWidth.text);
      expect(
        tester.getSize(find.byKey(const Key('content'))).width,
        AppMaxWidth.text,
      );
    });
  });
}
