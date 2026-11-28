import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/shared/components/organisms/app_side_sheet.dart';

import '../../../helpers/pump_app.dart';
import '../../../helpers/window_size.dart';

void main() {
  Future<void> pump(WidgetTester tester, VoidCallback onDismiss) {
    setWindowSize(tester, const Size(tabletLandscapeWidth, 834));
    return tester.pumpApp(
      Scaffold(
        body: Stack(
          children: [
            const Center(child: Text('page')),
            Positioned.fill(
              child: AppSideSheet(
                semanticLabel: 'Filters',
                onDismiss: onDismiss,
                child: const Text('sheet body'),
              ),
            ),
          ],
        ),
      ),
    );
  }

  testWidgets('is 360 dp wide on the right edge', (tester) async {
    await pump(tester, () {});

    final panel = tester.getRect(
      find
          .ancestor(
            of: find.text('sheet body'),
            matching: find.byType(Material),
          )
          .first,
    );
    expect(panel.width, appSideSheetWidth);
    expect(panel.right, tabletLandscapeWidth);
  });

  testWidgets('the scrim dismisses it, the panel does not', (tester) async {
    var dismissed = 0;
    await pump(tester, () => dismissed++);

    await tester.tap(find.text('sheet body'));
    expect(dismissed, 0);

    await tester.tapAt(const Offset(100, 400));
    expect(dismissed, 1);
  });

  testWidgets('Escape dismisses it', (tester) async {
    var dismissed = 0;
    await pump(tester, () => dismissed++);

    await tester.sendKeyEvent(LogicalKeyboardKey.escape);

    expect(dismissed, 1);
  });

  testWidgets('system back dismisses it instead of leaving the page', (
    tester,
  ) async {
    var dismissed = 0;
    await pump(tester, () => dismissed++);

    await tester.binding.handlePopRoute();
    await tester.pump();

    expect(dismissed, 1);
    expect(find.text('page'), findsOneWidget);
  });

  testWidgets('is announced as a named route', (tester) async {
    final handle = tester.ensureSemantics();
    await pump(tester, () {});

    expect(find.bySemanticsLabel('Filters'), findsOneWidget);
    handle.dispose();
  });
}
