import 'dart:async';

import 'package:dio/dio.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/features/books/domain/entities/author.dart';
import 'package:gatuno/features/books/domain/entities/book.dart';
import 'package:gatuno/features/books/domain/entities/chapter.dart' as entity;
import 'package:gatuno/features/books/domain/value_objects/author_id.dart';
import 'package:gatuno/features/books/domain/value_objects/author_name.dart';
import 'package:gatuno/features/books/domain/value_objects/book_description.dart';
import 'package:gatuno/features/books/domain/value_objects/book_id.dart';
import 'package:gatuno/features/books/domain/value_objects/book_title.dart';
import 'package:gatuno/features/books/domain/value_objects/chapter_id.dart';
import 'package:gatuno/features/books/domain/value_objects/chapter_index.dart';
import 'package:gatuno/features/books/domain/value_objects/chapter_title.dart';
import 'package:gatuno/features/books/presentation/components/atoms/book_cover_hero.dart';
import 'package:gatuno/features/books/presentation/components/molecules/book_details_panel.dart';
import 'package:gatuno/features/books/presentation/components/molecules/chapter_selection_bar.dart';
import 'package:gatuno/features/books/presentation/view_models/book_details_view_model.dart';
import 'package:gatuno/features/books/presentation/view_models/book_downloads_view_model.dart';
import 'package:gatuno/features/books/presentation/views/book_details_screen.dart';
import 'package:gatuno/shared/domain/value_objects/positive_int.dart';
import 'package:mocktail/mocktail.dart';
import 'package:provider/provider.dart';

import '../../../../helpers/pump_app.dart';
import '../../../../helpers/test_injection.dart';
import '../../../../helpers/window_size.dart';
import '../../helpers/book_downloads_fixture.dart';

class _MockBookDetailsViewModel extends Mock implements BookDetailsViewModel {}

void main() {
  late _MockBookDetailsViewModel viewModel;
  late MockDioClient dioClient;
  final downloads = BookDownloadsFixture();
  late BookDownloadsViewModel downloadsViewModel;

  setUpAll(BookDownloadsFixture.registerFallbacks);

  setUp(() async {
    dioClient = MockDioClient();
    await initTestDI(dioClient: dioClient);
    downloads.setUp();
    downloadsViewModel = downloads.build();

    final book = Book(
      id: const BookId('1'),
      title: const BookTitle('Test Book'),
      authors: [
        Author(id: const AuthorId('1'), name: const AuthorName('Test Author')),
      ],
      description: const BookDescription('Test Description'),
      totalChapters: const PositiveInt(60),
      createdAt: DateTime.now(),
      updatedAt: DateTime.now(),
    );
    final chapters = entity.ChapterList(
      data: [
        for (var i = 1; i <= 60; i++)
          entity.Chapter(
            id: ChapterId('c$i'),
            index: ChapterIndex(i.toDouble()),
            title: ChapterTitle('Title $i'),
            read: false,
          ),
      ],
      nextCursor: null,
      hasNextPage: false,
    );
    final state = BookDetailsState.initial().copyWith(
      book: () => book,
      chapterList: () => chapters,
    );
    viewModel = _MockBookDetailsViewModel();
    when(() => viewModel.state).thenReturn(state);
    when(() => viewModel.stateStream).thenAnswer((_) => const Stream.empty());
    when(() => viewModel.isLoadingChapters).thenReturn(false);
    when(() => viewModel.hasReadingProgress).thenReturn(false);
    when(() => viewModel.chaptersError).thenReturn(null);
    when(() => viewModel.chapterList).thenReturn(chapters);
    when(() => viewModel.fetchBookDetails()).thenAnswer((_) async {});
    when(() => viewModel.loadMoreChapters()).thenAnswer((_) async {});

    registerFallbackValue(RequestOptions(path: ''));
    when(
      () => (dioClient.dio as MockDio).get<List<int>>(
        any(),
        options: any(named: 'options'),
      ),
    ).thenAnswer(
      (_) async => Response(
        data: [],
        statusCode: 200,
        requestOptions: RequestOptions(path: ''),
      ),
    );
  });

  tearDown(() async {
    downloadsViewModel.dispose();
    await downloads.tearDown();
  });

  Widget page() => Provider<BookDetailsViewModel>.value(
    value: viewModel,
    child: Provider<BookDownloadsViewModel>.value(
      value: downloadsViewModel,
      child: const BookDetailsPage(),
    ),
  );

  Future<void> pumpAt(WidgetTester tester, Size size) async {
    setWindowSize(tester, size);
    await tester.pumpApp(page());
    await tester.pumpAndSettle();
  }

  const phone = Size(phoneWidth, 844);
  const portrait = Size(tabletPortraitWidth, 1194);
  const landscape = Size(tabletLandscapeWidth, 834);

  BookDetailsPanel panel(WidgetTester tester) =>
      tester.widget<BookDetailsPanel>(find.byType(BookDetailsPanel));

  testWidgets('390 dp: the phone column has no panel', (tester) async {
    await pumpAt(tester, phone);

    expect(find.byType(BookDetailsPanel), findsNothing);
    expect(find.text('Test Book'), findsOneWidget);
  });

  testWidgets('834 dp: one column, the cover beside the info', (tester) async {
    await pumpAt(tester, portrait);

    expect(panel(tester).horizontal, isTrue);
    final cover = tester.getRect(find.byType(BookDetailsPanel));
    final chapter = tester.getRect(find.text('Chapter 1'));
    expect(chapter.top, greaterThan(cover.bottom));
    expect(find.text('Test Book'), findsOneWidget);
  });

  testWidgets('1194 dp: the metadata at the start, the chapters at the end', (
    tester,
  ) async {
    await pumpAt(tester, landscape);

    expect(panel(tester).horizontal, isFalse);
    final side = tester.getRect(find.byType(BookDetailsPanel));
    final chapter = tester.getRect(find.text('Chapter 1'));
    expect(side.width, 384);
    expect(chapter.left, greaterThanOrEqualTo(side.right));
    // Level with the panel, not under it.
    expect(chapter.top, lessThan(side.bottom));
    // Expanded stays below the status bar: no hero.
    expect(find.byType(BookCoverHero), findsNothing);
  });

  testWidgets('the panes scroll on their own', (tester) async {
    await pumpAt(tester, landscape);

    await tester.drag(find.text('Chapter 3'), const Offset(0, -300));
    await tester.pumpAndSettle();

    expect(tester.getRect(find.byType(BookDetailsPanel)).top, lessThan(100));
    expect(find.text('Chapter 1').hitTestable(), findsNothing);
  });

  testWidgets('selection mode survives a rotation between the layouts', (
    tester,
  ) async {
    await pumpAt(tester, portrait);
    downloadsViewModel.startSelection(const ChapterId('c2'));
    await tester.pumpAndSettle();
    expect(find.byType(ChapterSelectionBar), findsOneWidget);

    setWindowSize(tester, landscape);
    await tester.pumpAndSettle();
    expect(find.byType(ChapterSelectionBar), findsOneWidget);
    expect(downloadsViewModel.state.selection, {const ChapterId('c2')});

    setWindowSize(tester, portrait);
    await tester.pumpAndSettle();
    expect(find.byType(ChapterSelectionBar), findsOneWidget);
    expect(downloadsViewModel.state.selection, {const ChapterId('c2')});
  });

  testWidgets('the chapters keep their place when a rotation swaps panes', (
    tester,
  ) async {
    await pumpAt(tester, portrait);
    await tester.scrollUntilVisible(
      find.text('Chapter 30'),
      300,
      scrollable: find.byType(Scrollable).first,
    );
    await tester.pumpAndSettle();

    setWindowSize(tester, landscape);
    await tester.pumpAndSettle();
    expect(find.text('Chapter 30').hitTestable(), findsOneWidget);

    setWindowSize(tester, portrait);
    await tester.pumpAndSettle();
    expect(find.text('Chapter 30').hitTestable(), findsOneWidget);
  });
}
