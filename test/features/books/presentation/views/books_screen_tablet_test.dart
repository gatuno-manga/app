import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/shared/icons/icons.dart';
import 'package:gatuno/features/books/domain/entities/book.dart';
import 'package:gatuno/features/books/domain/entities/book_page_options.dart';
import 'package:gatuno/features/books/domain/entities/books_view_preferences.dart';
import 'package:gatuno/features/books/domain/value_objects/book_id.dart';
import 'package:gatuno/features/books/domain/value_objects/book_title.dart';
import 'package:gatuno/features/books/presentation/components/organisms/books_filter_sheet.dart';
import 'package:gatuno/features/books/presentation/view_models/books_view_model.dart';
import 'package:gatuno/features/books/presentation/views/books_screen.dart';
import 'package:gatuno/shared/components/organisms/app_side_sheet.dart';
import 'package:gatuno/shared/domain/value_objects/positive_int.dart';
import 'package:mocktail/mocktail.dart';
import 'package:provider/provider.dart';

import '../../../../helpers/pump_app.dart';
import '../../../../helpers/test_injection.dart';
import '../../../../helpers/window_size.dart';

class _MockBooksViewModel extends Mock implements BooksViewModel {}

void main() {
  late _MockBooksViewModel viewModel;
  late StreamController<BooksState> states;

  setUpAll(() {
    registerFallbackValue(const BookPageOptions());
  });

  setUp(() async {
    await initTestDI();
    viewModel = _MockBooksViewModel();
    final books = BookList(
      data: List.generate(
        60,
        (i) => Book(id: BookId('$i'), title: BookTitle('Book $i')),
      ),
      total: const PositiveInt(60),
      page: const PositiveInt(1),
      limit: const PositiveInt(60),
      totalPages: const PositiveInt(1),
    );
    final state = BooksState.initial().copyWith(bookList: () => books);
    states = StreamController<BooksState>.broadcast();
    when(() => viewModel.state).thenReturn(state);
    when(() => viewModel.stateStream).thenAnswer((_) => states.stream);
    when(() => viewModel.bookList).thenReturn(books);
    when(() => viewModel.options).thenReturn(const BookPageOptions());
    when(() => viewModel.preferences).thenReturn(const BooksViewPreferences());
    when(() => viewModel.isLoading).thenReturn(false);
    when(() => viewModel.error).thenReturn(null);
    when(() => viewModel.hasMore).thenReturn(false);
    when(() => viewModel.isLoadingMore).thenReturn(false);
    when(() => viewModel.loadMoreFailed).thenReturn(false);
    when(() => viewModel.filterLabels).thenReturn(const {});
    when(() => viewModel.isOffline).thenReturn(false);
    when(() => viewModel.isCacheList).thenReturn(false);
    when(() => viewModel.isPagingPaused).thenReturn(false);
    when(() => viewModel.isOfflineMiss).thenReturn(false);
    when(() => viewModel.isRefreshing).thenReturn(false);
    when(() => viewModel.loadTagOptions()).thenAnswer((_) async => const []);
    when(() => viewModel.loadAuthorOptions()).thenAnswer((_) async => const []);
    when(() => viewModel.clearFilters()).thenReturn(null);
  });

  tearDown(() => states.close());

  Future<void> pumpPage(WidgetTester tester, double width) async {
    setWindowSize(tester, Size(width, width > 1000 ? 834 : 1194));
    await tester.pumpApp(
      Provider<BooksViewModel>.value(
        value: viewModel,
        child: const BooksPage(),
      ),
    );
    await tester.pumpAndSettle();
  }

  Future<void> openFilters(WidgetTester tester) async {
    await tester.tap(find.byIcon(AppIcons.filter));
    await tester.pumpAndSettle();
  }

  group('filters', () {
    testWidgets('open as a bottom sheet on a phone', (tester) async {
      await pumpPage(tester, phoneWidth);
      await openFilters(tester);

      expect(find.byType(BooksFilterSheet), findsOneWidget);
      expect(find.byType(AppSideSheet), findsNothing);
      expect(find.byType(BottomSheet), findsOneWidget);
    });

    testWidgets('open as a bottom sheet on medium', (tester) async {
      await pumpPage(tester, tabletPortraitWidth);
      await openFilters(tester);

      expect(find.byType(BottomSheet), findsOneWidget);
      expect(find.byType(AppSideSheet), findsNothing);
    });

    testWidgets('open as a 360 dp side sheet on expanded', (tester) async {
      await pumpPage(tester, tabletLandscapeWidth);
      await openFilters(tester);

      expect(find.byType(AppSideSheet), findsOneWidget);
      expect(find.byType(BottomSheet), findsNothing);
      final panel = find
          .ancestor(
            of: find.byType(BooksFilterSheet),
            matching: find.byType(Material),
          )
          .first;
      expect(tester.getSize(panel).width, appSideSheetWidth);
    });

    testWidgets('the side sheet applies, then closes', (tester) async {
      when(
        () => viewModel.updateFilters(
          publication: any(named: 'publication'),
          publicationOperator: any(named: 'publicationOperator'),
          type: any(named: 'type'),
          tags: any(named: 'tags'),
          tagsLogic: any(named: 'tagsLogic'),
          excludeTags: any(named: 'excludeTags'),
          excludeTagsLogic: any(named: 'excludeTagsLogic'),
          authors: any(named: 'authors'),
          authorsLogic: any(named: 'authorsLogic'),
          sensitiveContent: any(named: 'sensitiveContent'),
        ),
      ).thenAnswer((_) async {});
      await pumpPage(tester, tabletLandscapeWidth);
      await openFilters(tester);

      await tester.tap(find.text('Apply'));
      await tester.pumpAndSettle();

      verify(
        () => viewModel.updateFilters(
          publication: any(named: 'publication'),
          publicationOperator: any(named: 'publicationOperator'),
          type: any(named: 'type'),
          tags: any(named: 'tags'),
          tagsLogic: any(named: 'tagsLogic'),
          excludeTags: any(named: 'excludeTags'),
          excludeTagsLogic: any(named: 'excludeTagsLogic'),
          authors: any(named: 'authors'),
          authorsLogic: any(named: 'authorsLogic'),
          sensitiveContent: any(named: 'sensitiveContent'),
        ),
      ).called(1);
      expect(find.byType(AppSideSheet), findsNothing);
    });

    testWidgets('the side sheet hides the page from screen readers', (
      tester,
    ) async {
      Finder excludedPage(bool excluding) => find.ancestor(
        of: find.text('Book 0'),
        matching: find.byWidgetPredicate(
          (w) => w is ExcludeSemantics && w.excluding == excluding,
        ),
      );
      await pumpPage(tester, tabletLandscapeWidth);
      expect(excludedPage(true), findsNothing);

      await openFilters(tester);

      expect(excludedPage(true), findsOneWidget);
    });

    testWidgets('the scrim closes the side sheet and drops the draft', (
      tester,
    ) async {
      await pumpPage(tester, tabletLandscapeWidth);
      await openFilters(tester);

      await tester.tap(find.text('Manga'));
      await tester.pumpAndSettle();
      await tester.tapAt(const Offset(100, 400));
      await tester.pumpAndSettle();
      expect(find.byType(AppSideSheet), findsNothing);

      await openFilters(tester);
      final chip = tester.widget<FilterChip>(
        find.widgetWithText(FilterChip, 'Manga'),
      );
      expect(chip.selected, isFalse);
    });

    testWidgets('a dismissed bottom sheet drops the draft too', (tester) async {
      await pumpPage(tester, tabletPortraitWidth);
      await openFilters(tester);
      await tester.tap(find.text('Manga'));
      await tester.pumpAndSettle();

      await tester.tapAt(const Offset(20, 20));
      await tester.pumpAndSettle();
      expect(find.byType(BooksFilterSheet), findsNothing);

      await openFilters(tester);
      final chip = tester.widget<FilterChip>(
        find.widgetWithText(FilterChip, 'Manga'),
      );
      expect(chip.selected, isFalse);
    });
  });

  group('columns', () {
    int columns(WidgetTester tester) =>
        (tester.widget<SliverGrid>(find.byType(SliverGrid)).gridDelegate
                as SliverGridDelegateWithFixedCrossAxisCount)
            .crossAxisCount;

    testWidgets('are the preference on a phone', (tester) async {
      when(
        () => viewModel.preferences,
      ).thenReturn(const BooksViewPreferences(columns: 3));
      await pumpPage(tester, phoneWidth);
      expect(columns(tester), 3);
    });

    testWidgets('follow the width on medium and expanded', (tester) async {
      await pumpPage(tester, tabletPortraitWidth);
      expect(columns(tester), 4);

      setWindowSize(tester, const Size(tabletLandscapeWidth, 834));
      await tester.pumpAndSettle();
      expect(columns(tester), 6);
    });
  });

  group('rotation', () {
    Future<void> rotate(WidgetTester tester, double width) async {
      setWindowSize(tester, Size(width, width > 1000 ? 834 : 1194));
      await tester.pumpAndSettle();
    }

    testWidgets('keeps the open filters and the draft, bottom to side', (
      tester,
    ) async {
      await pumpPage(tester, tabletPortraitWidth);
      await openFilters(tester);
      await tester.tap(find.text('Manga'));
      await tester.pumpAndSettle();

      await rotate(tester, tabletLandscapeWidth);

      expect(find.byType(BottomSheet), findsNothing);
      expect(find.byType(AppSideSheet), findsOneWidget);
      final chip = tester.widget<FilterChip>(
        find.widgetWithText(FilterChip, 'Manga'),
      );
      expect(chip.selected, isTrue);
    });

    testWidgets('keeps the open filters and the draft, side to bottom', (
      tester,
    ) async {
      await pumpPage(tester, tabletLandscapeWidth);
      await openFilters(tester);
      await tester.tap(find.text('Manga'));
      await tester.pumpAndSettle();

      await rotate(tester, tabletPortraitWidth);

      expect(find.byType(AppSideSheet), findsNothing);
      expect(find.byType(BottomSheet), findsOneWidget);
      final chip = tester.widget<FilterChip>(
        find.widgetWithText(FilterChip, 'Manga'),
      );
      expect(chip.selected, isTrue);
    });

    testWidgets('closed filters stay closed', (tester) async {
      await pumpPage(tester, tabletPortraitWidth);

      await rotate(tester, tabletLandscapeWidth);
      await rotate(tester, tabletPortraitWidth);

      expect(find.byType(BooksFilterSheet), findsNothing);
    });

    testWidgets('keeps the scroll position, also with the side sheet open', (
      tester,
    ) async {
      await pumpPage(tester, tabletPortraitWidth);
      final scrollable = find.byType(Scrollable).first;
      // The controls row scrolls with the list, so open the filters first and
      // scroll the list under the sheet.
      await openFilters(tester);
      tester.state<ScrollableState>(scrollable).position.jumpTo(800);
      await tester.pumpAndSettle();
      double offset() =>
          tester.state<ScrollableState>(scrollable).position.pixels;
      final before = offset();
      expect(before, greaterThan(0));
      expect(find.byType(BooksFilterSheet), findsOneWidget);
      await rotate(tester, tabletLandscapeWidth);

      expect(find.byType(AppSideSheet), findsOneWidget);
      expect(offset(), before);
    });
  });
}
