import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mocktail/mocktail.dart';
import 'package:gatuno/features/books/domain/entities/book.dart';
import 'package:gatuno/features/books/domain/value_objects/book_id.dart';
import 'package:gatuno/features/books/domain/value_objects/book_description.dart';
import 'package:gatuno/features/books/domain/value_objects/book_title.dart';
import 'package:gatuno/core/layout/window_size_class.dart';
import 'package:gatuno/features/home/presentation/home_layout.dart';
import 'package:gatuno/features/home/presentation/components/molecules/featured_carousel_content.dart';
import 'package:gatuno/shared/components/atoms/app_skeleton.dart';
import 'package:gatuno/features/books/presentation/components/molecules/book_card.dart';
import 'package:gatuno/features/home/presentation/components/organisms/featured_carousel.dart';
import 'package:gatuno/features/home/presentation/components/organisms/horizontal_book_list.dart';
import 'package:gatuno/features/home/presentation/view_models/home_view_model.dart';
import 'package:gatuno/features/home/presentation/views/home_screen.dart';
import 'package:gatuno/shared/components/atoms/app_max_width.dart';
import 'package:gatuno/shared/components/molecules/app_cta_card.dart';
import 'package:gatuno/shared/presentation/view_models/navigation_view_model.dart';

import '../../../helpers/pump_app.dart';
import '../../../helpers/test_injection.dart';

void main() {
  const phone = Size(390, 844);
  const medium = Size(834, 1194);
  const expanded = Size(1194, 834);

  late MockHomeViewModel viewModel;
  late MockNavigationViewModel navigation;

  List<Book> booksOf(int count, String prefix) => [
    for (var i = 0; i < count; i++)
      Book(id: BookId('$prefix$i'), title: BookTitle('$prefix $i')),
  ];

  late HomeState state;

  Future<void> pumpHome(WidgetTester tester, Size size) async {
    tester.view.physicalSize = size;
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    when(() => viewModel.stateStream).thenAnswer((_) => const Stream.empty());
    when(() => viewModel.state).thenReturn(state);
    when(() => navigation.stateStream).thenAnswer((_) => const Stream.empty());
    when(() => navigation.state).thenReturn(NavigationState.initial());
    await tester.pumpApp(const HomePage());
  }

  setUp(() async {
    viewModel = MockHomeViewModel();
    navigation = MockNavigationViewModel();
    await initTestDI(homeViewModel: viewModel, navigationViewModel: navigation);
    state = HomeState.initial().copyWith(
      continueReadingBooks: booksOf(10, 'C'),
      latestUpdated: HomeBookSection(books: booksOf(10, 'L')),
      recentlyAdded: HomeBookSection(books: booksOf(10, 'R')),
    );
  });

  group('carousel height', () {
    for (final (size, height) in [
      (phone, 350.0),
      (medium, 360.0),
      (expanded, 360.0),
    ]) {
      testWidgets('is $height dp at ${size.width.toInt()} dp', (tester) async {
        await pumpHome(tester, size);

        expect(tester.getSize(find.byType(FeaturedCarousel)).height, height);
      });
    }
  });

  group('cards per row', () {
    // The viewport shows the first row's cards; count those fully inside it.
    int visibleCards(WidgetTester tester, Size size) {
      final list = find.byType(HorizontalBookList).first;
      final cards = tester.widgetList(
        find.descendant(of: list, matching: find.byType(BookCard)),
      );
      var visible = 0;
      for (var i = 0; i < cards.length; i++) {
        final rect = tester.getRect(
          find.descendant(of: list, matching: find.byType(BookCard)).at(i),
        );
        if (rect.right <= size.width) visible++;
      }
      return visible;
    }

    testWidgets('phone keeps 140 dp cards', (tester) async {
      await pumpHome(tester, phone);

      final card = tester.getSize(find.byType(BookCard).first);
      expect(card.width, 140);
    });

    testWidgets('medium shows 4 cards', (tester) async {
      await pumpHome(tester, medium);

      expect(visibleCards(tester, medium), 4);
    });

    testWidgets('expanded shows 6 cards', (tester) async {
      await pumpHome(tester, expanded);

      expect(visibleCards(tester, expanded), 6);
    });

    testWidgets('the cards keep the grid ratio', (tester) async {
      await pumpHome(tester, medium);

      final card = tester.getSize(find.byType(BookCard).first);
      expect(card.width / card.height, closeTo(BookCard.aspectRatio, 0.01));
    });
  });

  testWidgets('the CTA card is capped at the text width on tablets', (
    tester,
  ) async {
    await pumpHome(tester, expanded);
    final cta = find.byType(AppCtaCard);
    await tester.scrollUntilVisible(
      cta,
      200,
      scrollable: find.byType(Scrollable).first,
    );

    expect(tester.getSize(cta).width, AppMaxWidth.text);
    expect(tester.getCenter(cta).dx, closeTo(expanded.width / 2, 0.5));
  });

  testWidgets('the CTA card fills the width on a phone', (tester) async {
    await pumpHome(tester, phone);
    final cta = find.byType(AppCtaCard);
    await tester.scrollUntilVisible(
      cta,
      200,
      scrollable: find.byType(Scrollable).first,
    );

    expect(tester.getSize(cta).width, phone.width - 32);
  });

  testWidgets('rotation keeps the scroll position', (tester) async {
    await pumpHome(tester, medium);
    final scrollable = find.byType(Scrollable).first;
    await tester.drag(scrollable, const Offset(0, -150));
    await tester.pumpAndSettle();
    double offset() =>
        tester.state<ScrollableState>(scrollable).position.pixels;
    final before = offset();
    expect(before, greaterThan(0));

    tester.view.physicalSize = expanded;
    await tester.pumpAndSettle();

    expect(offset(), before);
  });

  group('carousel panel', () {
    final longBook = Book(
      id: const BookId('long'),
      title: BookTitle('A very long title ' * 8),
      description: BookDescription('A long description of the book. ' * 40),
    );

    for (final (size, scale) in [
      (medium, 1.0),
      (expanded, 1.0),
      (medium, 2.0),
    ]) {
      testWidgets(
        'fits ${size.width.toInt()} dp at text scale $scale, capped at 646 dp',
        (tester) async {
          tester.view.physicalSize = size;
          tester.view.devicePixelRatio = 1;
          addTearDown(tester.view.reset);
          await tester.pumpApp(
            Builder(
              builder: (context) => MediaQuery(
                data: MediaQuery.of(
                  context,
                ).copyWith(textScaler: TextScaler.linear(scale)),
                child: Scaffold(
                  body: SizedBox(
                    height: HomeLayout.carouselHeight(WindowSizeClass.medium),
                    child: FeaturedCarouselContent(book: longBook),
                  ),
                ),
              ),
            ),
          );

          expect(tester.takeException(), isNull);
          final panel = find.descendant(
            of: find.byType(FeaturedCarouselContent),
            matching: find.byType(DecoratedBox),
          );
          expect(
            tester.getSize(panel.first).width,
            lessThanOrEqualTo(HomeLayout.carouselPanelMaxWidth),
          );
        },
      );
    }
  });

  group('HomeLayout', () {
    test('picks the values per size class', () {
      expect(HomeLayout.cardsPerRow(WindowSizeClass.compact), isNull);
      expect(HomeLayout.cardsPerRow(WindowSizeClass.medium), 4);
      expect(HomeLayout.cardsPerRow(WindowSizeClass.expanded), 6);
      expect(HomeLayout.carouselHeight(WindowSizeClass.compact), 350);
      expect(HomeLayout.carouselHeight(WindowSizeClass.medium), 360);
      expect(HomeLayout.sidePadding(WindowSizeClass.compact), 16);
      expect(HomeLayout.sidePadding(WindowSizeClass.expanded), 24);
    });
  });

  group('HorizontalBookList', () {
    testWidgets('loading shows one skeleton per card of the row', (
      tester,
    ) async {
      tester.view.physicalSize = medium;
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      await tester.pumpApp(
        const Scaffold(body: HorizontalBookList(books: [], isLoading: true)),
      );

      expect(find.byType(AppSkeleton), findsNWidgets(4));
    });

    testWidgets('an empty idle row takes no space', (tester) async {
      await tester.pumpApp(const Scaffold(body: HorizontalBookList(books: [])));

      expect(tester.getSize(find.byType(HorizontalBookList)).height, 0);
    });

    testWidgets('fits the 4 cards in a parent narrower than the window', (
      tester,
    ) async {
      tester.view.physicalSize = medium;
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      await tester.pumpApp(
        Scaffold(
          body: Align(
            alignment: Alignment.topLeft,
            child: SizedBox(
              width: 500,
              child: HorizontalBookList(books: booksOf(10, 'N')),
            ),
          ),
        ),
      );

      final cards = find.byType(BookCard);
      expect(tester.getRect(cards.at(3)).right, lessThanOrEqualTo(500 - 24));
      expect(tester.getRect(cards.at(4)).left, greaterThan(500 - 24));
    });
  });
}
