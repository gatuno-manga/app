import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/features/authentication/presentation/components/templates/auth_template.dart';
import '../../../helpers/pump_app.dart';

void main() {
  group('AuthTemplate', () {
    testWidgets('renders logo, title, and form', (WidgetTester tester) async {
      await tester.pumpApp(
        Scaffold(
          body: AuthTemplate(
            logo: const Icon(Icons.logo_dev, key: Key('logo')),
            title: const Text('Welcome', key: Key('title')),
            form: const Text('Form Area', key: Key('form')),
          ),
        ),
      );

      expect(find.byKey(const Key('logo')), findsOneWidget);
      expect(find.byKey(const Key('title')), findsOneWidget);
      expect(find.byKey(const Key('form')), findsOneWidget);
    });

    testWidgets('keeps its content below the status bar', (tester) async {
      // FakeViewPadding is in physical pixels; keep the ratio at 1.
      tester.view.devicePixelRatio = 1;
      tester.view.padding = const FakeViewPadding(top: 40);
      tester.view.viewPadding = const FakeViewPadding(top: 40);
      addTearDown(tester.view.reset);

      await tester.pumpApp(
        AuthTemplate(
          logo: const Icon(Icons.logo_dev, key: Key('logo')),
          title: const Text('Welcome'),
          form: const Text('Form Area'),
        ),
      );

      expect(
        tester.getTopLeft(find.byKey(const Key('logo'))).dy,
        greaterThanOrEqualTo(40),
      );
    });

    testWidgets('is scrollable', (WidgetTester tester) async {
      await tester.pumpApp(
        Scaffold(
          body: AuthTemplate(
            logo: Container(height: 500, color: Colors.red),
            title: const Text('Welcome'),
            form: Container(height: 500, color: Colors.blue),
          ),
        ),
      );

      expect(find.byType(SingleChildScrollView), findsOneWidget);

      // Should be able to scroll
      await tester.drag(
        find.byType(SingleChildScrollView),
        const Offset(0, -300),
      );
      await tester.pump();
    });

    for (final c in const [
      (Size(390, 844), 342.0),
      (Size(834, 1194), 432.0),
      (Size(1194, 834), 432.0),
    ]) {
      testWidgets('form is ${c.$2} dp wide and centered at ${c.$1.width}', (
        tester,
      ) async {
        tester.view.physicalSize = c.$1;
        tester.view.devicePixelRatio = 1;
        addTearDown(tester.view.reset);
        await tester.pumpApp(
          AuthTemplate(
            logo: const SizedBox(height: 40),
            title: const Text('Welcome'),
            form: Container(key: const Key('form'), height: 40),
          ),
        );
        final rect = tester.getRect(find.byKey(const Key('form')));
        expect(rect.width, c.$2);
        expect(rect.center.dx, c.$1.width / 2);
      });
    }

    testWidgets('keeps input across rotation', (tester) async {
      tester.view.physicalSize = const Size(834, 1194);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      await tester.pumpApp(
        AuthTemplate(
          logo: const SizedBox(height: 40),
          title: const Text('Welcome'),
          form: const TextField(key: Key('field')),
        ),
      );
      await tester.enterText(find.byKey(const Key('field')), 'typed');
      tester.view.physicalSize = const Size(1194, 834);
      await tester.pump();
      expect(find.text('typed'), findsOneWidget);
    });
  });
}
