import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/core/theme/theme.dart';
import 'package:gatuno/features/reading/presentation/components/atoms/reader_bar_item.dart';
import 'package:gatuno/features/reading/presentation/components/atoms/reader_page_pill.dart';
import 'package:gatuno/features/reading/presentation/components/atoms/reader_progress_bar.dart';

void main() {
  Future<void> pump(WidgetTester tester, Widget child) => tester.pumpWidget(
    MaterialApp(
      theme: AppTheme.darkTheme,
      home: Scaffold(body: Center(child: child)),
    ),
  );

  group('ReaderBarItem', () {
    testWidgets('shows its label and calls onTap', (tester) async {
      var taps = 0;
      await pump(
        tester,
        ReaderBarItem(
          icon: Icons.arrow_forward,
          label: 'Next',
          onTap: () => taps++,
        ),
      );

      await tester.tap(find.text('Next'));
      expect(taps, 1);
      expect(
        tester.getSize(find.byType(ReaderBarItem)).height,
        greaterThanOrEqualTo(48),
      );
    });

    testWidgets('is muted and inert without onTap', (tester) async {
      await pump(
        tester,
        const ReaderBarItem(
          icon: Icons.arrow_back,
          label: 'Previous',
          onTap: null,
        ),
      );

      final icon = tester.widget<Icon>(find.byIcon(Icons.arrow_back));
      expect(icon.color!.a, lessThan(0.5));
      expect(tester.widget<InkWell>(find.byType(InkWell)).onTap, isNull);
    });

    testWidgets('highlighted uses the primary color', (tester) async {
      await pump(
        tester,
        ReaderBarItem(
          icon: Icons.arrow_forward,
          label: 'Next',
          highlighted: true,
          onTap: () {},
        ),
      );

      final icon = tester.widget<Icon>(find.byIcon(Icons.arrow_forward));
      expect(icon.color, AppTheme.darkTheme.colorScheme.primary);
    });
  });

  testWidgets('highlighted label stays legible as small text', (tester) async {
    for (final theme in [AppTheme.lightTheme, AppTheme.darkTheme]) {
      await tester.pumpWidget(
        MaterialApp(
          theme: theme,
          home: Scaffold(
            body: Center(
              child: ReaderBarItem(
                icon: Icons.arrow_forward,
                label: 'Next',
                highlighted: true,
                onTap: () {},
              ),
            ),
          ),
        ),
      );
      // The theme animates from the previous one.
      await tester.pumpAndSettle();
      final label = tester.widget<Text>(find.text('Next')).style!.color!;
      final surface = theme.colorScheme.surface;
      final l1 = label.computeLuminance();
      final l2 = surface.computeLuminance();
      final ratio =
          (l1 > l2 ? l1 + 0.05 : l2 + 0.05) / (l1 > l2 ? l2 + 0.05 : l1 + 0.05);
      expect(
        ratio,
        greaterThanOrEqualTo(4.5),
        reason: '${theme.brightness} $label on $surface',
      );
    }
  });

  testWidgets('ReaderPagePill shows its label', (tester) async {
    await pump(tester, const ReaderPagePill(label: 'Pág. 1 de 2 · 50%'));

    expect(find.text('Pág. 1 de 2 · 50%'), findsOneWidget);
  });

  testWidgets('ReaderProgressBar clamps its value', (tester) async {
    await pump(tester, const ReaderProgressBar(value: 1.7));

    expect(
      tester
          .widget<LinearProgressIndicator>(find.byType(LinearProgressIndicator))
          .value,
      1.0,
    );
  });
}
