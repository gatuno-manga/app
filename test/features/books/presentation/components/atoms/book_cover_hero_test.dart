import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/core/theme/theme.dart';
import 'package:gatuno/features/books/presentation/components/atoms/book_cover_hero.dart';

import '../../../../../helpers/overlay_style.dart';

void main() {
  Future<void> pump(WidgetTester tester, ThemeData theme) => tester.pumpWidget(
    MaterialApp(
      theme: theme,
      home: const Scaffold(
        body: Align(
          alignment: Alignment.topCenter,
          child: BookCoverHero(height: 300, statusBarInset: 40),
        ),
      ),
    ),
  );

  testWidgets('the scrim covers the status bar inset plus 8 dp', (
    tester,
  ) async {
    await pump(tester, AppTheme.lightTheme);

    final scrim = find.byKey(const ValueKey('book-cover-hero-scrim'));
    expect(tester.getSize(scrim).height, 40 + BookCoverHero.scrimExtra);
    expect(tester.getTopLeft(scrim).dy, 0);
  });

  testWidgets('only the scrim sets the icons, not the rest of the hero', (
    tester,
  ) async {
    await pump(tester, AppTheme.lightTheme);

    expect(overlayStyleAt(tester, const Offset(10, 200)), isNull);
  });

  testWidgets('the scrim stays solid through the icon row', (tester) async {
    await pump(tester, AppTheme.lightTheme);

    final box = tester.widget<DecoratedBox>(
      find.byKey(const ValueKey('book-cover-hero-scrim')),
    );
    final gradient =
        (box.decoration as BoxDecoration).gradient as LinearGradient;
    expect(gradient.stops, [0, 40 / 48, 1]);
    expect(gradient.colors[0], gradient.colors[1]);
  });

  testWidgets('the hero is as tall as asked', (tester) async {
    await pump(tester, AppTheme.darkTheme);

    expect(tester.getSize(find.byType(BookCoverHero)).height, 300);
  });

  for (final theme in [AppTheme.lightTheme, AppTheme.darkTheme]) {
    testWidgets('status bar icons are light on ${theme.brightness.name}', (
      tester,
    ) async {
      await pump(tester, theme);

      final style = overlayStyleAt(tester);
      expect(style?.statusBarIconBrightness, Brightness.light);
    });
  }
}
