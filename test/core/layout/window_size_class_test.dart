import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/core/layout/window_size_class.dart';

void main() {
  group('WindowSizeClass.fromWidth', () {
    test('maps widths and the 600 / 840 dp edges', () {
      expect(WindowSizeClass.fromWidth(390), WindowSizeClass.compact);
      expect(WindowSizeClass.fromWidth(599.9), WindowSizeClass.compact);
      expect(WindowSizeClass.fromWidth(600), WindowSizeClass.medium);
      expect(WindowSizeClass.fromWidth(834), WindowSizeClass.medium);
      expect(WindowSizeClass.fromWidth(839.9), WindowSizeClass.medium);
      expect(WindowSizeClass.fromWidth(840), WindowSizeClass.expanded);
      expect(WindowSizeClass.fromWidth(1194), WindowSizeClass.expanded);
    });

    test('isMediumUp is false only for compact', () {
      expect(WindowSizeClass.compact.isMediumUp, isFalse);
      expect(WindowSizeClass.medium.isMediumUp, isTrue);
      expect(WindowSizeClass.expanded.isMediumUp, isTrue);
    });
  });

  testWidgets('context.windowSizeClass reads the window width', (tester) async {
    addTearDown(tester.view.reset);
    tester.view.devicePixelRatio = 1;
    late WindowSizeClass seen;
    Future<void> pumpAt(double width) async {
      tester.view.physicalSize = Size(width, 800);
      await tester.pumpWidget(
        MaterialApp(
          home: Builder(
            builder: (context) {
              seen = context.windowSizeClass;
              return const SizedBox();
            },
          ),
        ),
      );
    }

    await pumpAt(390);
    expect(seen, WindowSizeClass.compact);
    await pumpAt(834);
    expect(seen, WindowSizeClass.medium);
    await pumpAt(1194);
    expect(seen, WindowSizeClass.expanded);
  });
}
