import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/features/books/presentation/components/atoms/book_cover_hero.dart';
import 'package:gatuno/features/books/presentation/components/templates/book_details_template.dart';
import 'package:gatuno/shared/components/organisms/app_top_bar.dart';

import '../../../../../helpers/window_size.dart';

void main() {
  const inset = 40.0;

  Future<void> pump(
    WidgetTester tester, {
    required Size size,
    required bool withHero,
  }) async {
    setWindowSize(tester, size);
    // FakeViewPadding is in physical pixels; the ratio is 1.
    tester.view.padding = const FakeViewPadding(top: inset);
    tester.view.viewPadding = const FakeViewPadding(top: inset);
    addTearDown(tester.view.resetPadding);
    addTearDown(tester.view.resetViewPadding);

    await tester.pumpWidget(
      MaterialApp(
        home: BookDetailsTemplate(
          topBar: const AppTopBar(
            showBack: true,
            transparent: true,
            pinned: true,
          ),
          cover: const SizedBox(height: 100),
          header: const SizedBox(height: 40),
          actionButtons: const SizedBox(height: 40),
          tags: const SizedBox(height: 40),
          description: const SizedBox(height: 40),
          chapterList: const SliverToBoxAdapter(child: SizedBox(height: 40)),
          coverHeight: 100,
          heroBuilder: withHero
              ? (height) => BookCoverHero(height: height, statusBarInset: inset)
              : null,
        ),
      ),
    );
  }

  for (final entry in {
    'compact': const Size(phoneWidth, 844),
    'medium': const Size(tabletPortraitWidth, 1194),
  }.entries) {
    testWidgets('the hero starts at the top of the window on ${entry.key}', (
      tester,
    ) async {
      await pump(tester, size: entry.value, withHero: true);

      expect(tester.getTopLeft(find.byType(BookCoverHero)).dy, 0);
      // The bar, the gap above the cover and the cover.
      final height = tester.getSize(find.byType(BookCoverHero)).height;
      expect(height, greaterThan(inset + AppTopBar.rowHeight + 100));
    });
  }

  testWidgets('expanded draws no hero', (tester) async {
    await pump(
      tester,
      size: const Size(tabletLandscapeWidth, 834),
      withHero: true,
    );

    expect(find.byType(BookCoverHero), findsNothing);
  });

  testWidgets('without a hero nothing is drawn behind the bar', (tester) async {
    await pump(tester, size: const Size(phoneWidth, 844), withHero: false);

    expect(find.byType(BookCoverHero), findsNothing);
  });
}
