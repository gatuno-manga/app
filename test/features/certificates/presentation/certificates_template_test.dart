import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/features/certificates/presentation/components/templates/certificates_template.dart';

void main() {
  Widget host() => MaterialApp(
    home: CertificatesTemplate(
      title: 'Certs',
      tabs: const [
        Tab(text: 'A'),
        Tab(text: 'B'),
      ],
      tabViews: [
        ListView(
          children: [for (var i = 0; i < 40; i++) ListTile(title: Text('a$i'))],
        ),
        const Text('second'),
      ],
      onAddPressed: () {},
    ),
  );

  testWidgets('hides the top bar when a tab list scrolls down and brings it '
      'back on scroll up', (tester) async {
    await tester.pumpWidget(host());
    final title = find.text('Certs');
    expect(tester.getTopLeft(title).dy, greaterThanOrEqualTo(0));
    final shown = tester.getTopLeft(title).dy;

    await tester.drag(find.byType(ListView), const Offset(0, -400));
    await tester.pumpAndSettle();
    expect(title, findsNothing);

    await tester.drag(find.byType(ListView), const Offset(0, 200));
    await tester.pumpAndSettle();
    expect(tester.getTopLeft(title).dy, shown);
  });

  testWidgets('switches tabs', (tester) async {
    await tester.pumpWidget(host());
    await tester.tap(find.text('B'));
    await tester.pumpAndSettle();
    expect(find.text('second'), findsOneWidget);
  });
}
