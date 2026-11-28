import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/features/books/domain/value_objects/chapter_id.dart';
import 'package:gatuno/features/books/domain/value_objects/book_id.dart';
import 'package:gatuno/features/books/domain/value_objects/book_title.dart';
import 'package:gatuno/features/books/domain/value_objects/chapter_index.dart';
import 'package:gatuno/features/reading/domain/entities/reading_enums.dart';
import 'package:gatuno/features/reading/domain/value_objects/original_url.dart';
import 'package:gatuno/shared/domain/value_objects/positive_int.dart';

import 'package:gatuno/features/reading/domain/entities/reading_chapter.dart';
import 'package:gatuno/features/reading/presentation/components/atoms/reader_bar_item.dart';
import 'package:gatuno/features/reading/presentation/components/molecules/reading_bottom_bar.dart';
import 'package:gatuno/features/reading/presentation/view_models/reading_view_model.dart';
import 'package:mocktail/mocktail.dart';

import 'package:provider/provider.dart';
import '../../../../../helpers/pump_app.dart';

class MockReadingViewModel extends Mock implements ReadingViewModel {}

ReadingChapter _chapter({
  List<ReadingPage> pages = const [],
  ChapterId? previous,
  ChapterId? next,
}) => ReadingChapter(
  id: const ChapterId('1'),
  originalUrl: const OriginalUrl('https://example.com/original.pdf'),
  index: const ChapterIndex(1.0),
  contentType: ContentType.image,
  retries: const PositiveInt(0),
  isFinal: true,
  previous: previous,
  next: next,
  bookId: const BookId('b1'),
  bookTitle: const BookTitle('Book'),
  totalChapters: const PositiveInt(10),
  pages: pages,
  comments: const <ChapterComment>[],
);

class FakeReadingPage extends Fake implements ReadingPage {}

void main() {
  late MockReadingViewModel mockViewModel;

  setUpAll(() {
    registerFallbackValue(ChapterId('dummy'));
  });

  setUp(() {
    mockViewModel = MockReadingViewModel();
    when(() => mockViewModel.state).thenReturn(ReadingState.initial());
    when(
      () => mockViewModel.stateStream,
    ).thenAnswer((_) => Stream.value(ReadingState.initial()));
    when(() => mockViewModel.currentPageIndex).thenReturn(0);
  });

  group('ReadingBottomBar', () {
    testWidgets('renders page indicator and navigation buttons', (
      tester,
    ) async {
      final chapter = _chapter(
        pages: [FakeReadingPage(), FakeReadingPage()],
        previous: const ChapterId('prev-id'),
        next: const ChapterId('next-id'),
      );

      await tester.pumpApp(
        Provider<ReadingViewModel>.value(
          value: mockViewModel,
          child: Scaffold(
            body: ReadingBottomBar(chapter: chapter, bottomPadding: 20.0),
          ),
        ),
      );

      expect(find.text('Page 1 of 2 · 50%'), findsOneWidget);
      expect(find.text('Previous'), findsOneWidget);
      expect(find.text('Next'), findsOneWidget);
    });

    for (final c in [(0, 3, '33'), (2, 3, '100')]) {
      testWidgets('floors the pill percent (page ${c.$1 + 1} of ${c.$2})', (
        tester,
      ) async {
        final state = ReadingState(isLoading: false, currentPageIndex: c.$1);
        when(() => mockViewModel.state).thenReturn(state);
        when(
          () => mockViewModel.stateStream,
        ).thenAnswer((_) => Stream.value(state));
        await tester.pumpApp(
          Provider<ReadingViewModel>.value(
            value: mockViewModel,
            child: Scaffold(
              body: ReadingBottomBar(
                chapter: _chapter(
                  pages: List.generate(c.$2, (_) => FakeReadingPage()),
                ),
                bottomPadding: 0.0,
              ),
            ),
          ),
        );

        expect(
          find.text('Page ${c.$1 + 1} of ${c.$2} · ${c.$3}%'),
          findsOneWidget,
        );
      });
    }

    testWidgets('disables previous button when no previous chapter', (
      tester,
    ) async {
      final chapter = _chapter(pages: [], previous: null);

      await tester.pumpApp(
        Provider<ReadingViewModel>.value(
          value: mockViewModel,
          child: Scaffold(
            body: ReadingBottomBar(chapter: chapter, bottomPadding: 0.0),
          ),
        ),
      );

      final prevButton = tester.widget<ReaderBarItem>(
        find.widgetWithText(ReaderBarItem, 'Previous'),
      );
      expect(prevButton.onTap, isNull);
    });

    testWidgets('disables next button when no next chapter', (tester) async {
      final chapter = _chapter(pages: [], next: null);

      await tester.pumpApp(
        Provider<ReadingViewModel>.value(
          value: mockViewModel,
          child: Scaffold(
            body: ReadingBottomBar(chapter: chapter, bottomPadding: 0.0),
          ),
        ),
      );

      final nextButton = tester.widget<ReaderBarItem>(
        find.widgetWithText(ReaderBarItem, 'Next'),
      );
      expect(nextButton.onTap, isNull);
    });

    for (final blank in ['', '   ']) {
      testWidgets('disables both buttons for blank id "$blank"', (
        tester,
      ) async {
        final chapter = _chapter(
          pages: [],
          previous: ChapterId(blank),
          next: ChapterId(blank),
        );

        await tester.pumpApp(
          Provider<ReadingViewModel>.value(
            value: mockViewModel,
            child: Scaffold(
              body: ReadingBottomBar(chapter: chapter, bottomPadding: 0.0),
            ),
          ),
        );

        expect(
          tester
              .widget<ReaderBarItem>(
                find.widgetWithText(ReaderBarItem, 'Previous'),
              )
              .onTap,
          isNull,
        );
        expect(
          tester
              .widget<ReaderBarItem>(find.widgetWithText(ReaderBarItem, 'Next'))
              .onTap,
          isNull,
        );
      });
    }

    testWidgets('enables both buttons for valid ids', (tester) async {
      final chapter = _chapter(
        pages: [],
        previous: const ChapterId('prev-id'),
        next: const ChapterId('next-id'),
      );

      await tester.pumpApp(
        Provider<ReadingViewModel>.value(
          value: mockViewModel,
          child: Scaffold(
            body: ReadingBottomBar(chapter: chapter, bottomPadding: 0.0),
          ),
        ),
      );

      expect(
        tester
            .widget<ReaderBarItem>(
              find.widgetWithText(ReaderBarItem, 'Previous'),
            )
            .onTap,
        isNotNull,
      );
      expect(
        tester
            .widget<ReaderBarItem>(find.widgetWithText(ReaderBarItem, 'Next'))
            .onTap,
        isNotNull,
      );
    });

    testWidgets('shows a settings action only when a callback is given', (
      tester,
    ) async {
      final chapter = _chapter(pages: []);
      await tester.pumpApp(
        Provider<ReadingViewModel>.value(
          value: mockViewModel,
          child: Scaffold(
            body: ReadingBottomBar(chapter: chapter, bottomPadding: 0.0),
          ),
        ),
      );
      expect(find.text('Settings'), findsNothing);

      var taps = 0;
      await tester.pumpApp(
        Provider<ReadingViewModel>.value(
          value: mockViewModel,
          child: Scaffold(
            body: ReadingBottomBar(
              chapter: chapter,
              bottomPadding: 0.0,
              onSettingsPressed: () => taps++,
            ),
          ),
        ),
      );
      await tester.tap(find.text('Settings'));
      expect(taps, 1);
    });

    group('offline', () {
      const offline = ReadingState(
        isLoading: false,
        currentPageIndex: 0,
        isOffline: true,
        previousDownloaded: false,
        nextDownloaded: true,
      );

      Future<void> pumpOffline(WidgetTester tester) async {
        when(() => mockViewModel.state).thenReturn(offline);
        when(
          () => mockViewModel.stateStream,
        ).thenAnswer((_) => Stream.value(offline));
        await tester.pumpApp(
          Provider<ReadingViewModel>.value(
            value: mockViewModel,
            child: Scaffold(
              body: ReadingBottomBar(
                chapter: _chapter(
                  previous: const ChapterId('prev-id'),
                  next: const ChapterId('next-id'),
                ),
                bottomPadding: 0.0,
              ),
            ),
          ),
        );
        await tester.pump();
      }

      testWidgets('a neighbour that is not downloaded is disabled and says '
          'why', (tester) async {
        final semantics = tester.ensureSemantics();
        await pumpOffline(tester);

        final previous = tester.widget<ReaderBarItem>(
          find.widgetWithText(ReaderBarItem, 'Previous'),
        );
        expect(previous.onTap, isNull);
        expect(previous.semanticLabel, 'Previous Chapter (not downloaded)');
        // What a screen reader announces for the disabled button.
        expect(
          tester.getSemantics(find.widgetWithText(ReaderBarItem, 'Previous')),
          isSemantics(
            label: 'Previous Chapter (not downloaded)',
            isButton: true,
            hasEnabledState: true,
            isEnabled: false,
          ),
        );
        semantics.dispose();
      });

      testWidgets('an unchecked neighbour stays enabled', (tester) async {
        const unchecked = ReadingState(
          isLoading: false,
          currentPageIndex: 0,
          isOffline: true,
        );
        when(() => mockViewModel.state).thenReturn(unchecked);
        when(
          () => mockViewModel.stateStream,
        ).thenAnswer((_) => Stream.value(unchecked));
        await tester.pumpApp(
          Provider<ReadingViewModel>.value(
            value: mockViewModel,
            child: Scaffold(
              body: ReadingBottomBar(
                chapter: _chapter(previous: const ChapterId('prev-id')),
                bottomPadding: 0.0,
              ),
            ),
          ),
        );
        await tester.pump();

        final previous = tester.widget<ReaderBarItem>(
          find.widgetWithText(ReaderBarItem, 'Previous'),
        );
        expect(previous.onTap, isNotNull);
        expect(previous.semanticLabel, 'Previous Chapter');
      });

      testWidgets('a downloaded neighbour stays enabled', (tester) async {
        await pumpOffline(tester);

        final next = tester.widget<ReaderBarItem>(
          find.widgetWithText(ReaderBarItem, 'Next'),
        );
        expect(next.onTap, isNotNull);
        expect(next.semanticLabel, 'Next Chapter');
      });
    });
  });
}
