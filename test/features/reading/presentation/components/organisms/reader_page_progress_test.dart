import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/features/reading/domain/entities/reading_chapter.dart';
import 'package:gatuno/features/reading/presentation/components/organisms/reader_page_progress.dart';
import 'package:gatuno/features/reading/presentation/view_models/page_progress.dart';
import 'package:gatuno/features/reading/presentation/view_models/reading_view_model.dart';
import 'package:mocktail/mocktail.dart';
import 'package:provider/provider.dart';

import '../../../../../helpers/pump_app.dart';

class _MockReadingViewModel extends Mock implements ReadingViewModel {}

class _FakePage extends Fake implements ReadingPage {}

class _FakeChapter extends Fake implements ReadingChapter {
  @override
  final List<ReadingPage> pages;

  _FakeChapter(int count) : pages = List.generate(count, (_) => _FakePage());
}

void main() {
  test('pageFraction and pagePercent agree and floor', () {
    expect(pageFraction(1, 4), 0.5);
    expect(pagePercent(0, 3), 33);
    expect(pagePercent(2, 3), 100);
  });

  group('ReaderPageProgress', () {
    late _MockReadingViewModel viewModel;

    setUp(() {
      viewModel = _MockReadingViewModel();
      const state = ReadingState(isLoading: false, currentPageIndex: 1);
      when(() => viewModel.state).thenReturn(state);
      when(() => viewModel.stateStream).thenAnswer((_) => Stream.value(state));
    });

    Future<void> pump(WidgetTester tester, int pages) => tester.pumpApp(
      Provider<ReadingViewModel>.value(
        value: viewModel,
        child: Scaffold(body: ReaderPageProgress(chapter: _FakeChapter(pages))),
      ),
    );

    testWidgets('follows the current page', (tester) async {
      await pump(tester, 4);

      expect(
        tester
            .widget<LinearProgressIndicator>(
              find.byType(LinearProgressIndicator),
            )
            .value,
        0.5,
      );
    });

    testWidgets('draws nothing without pages', (tester) async {
      await pump(tester, 0);

      expect(find.byType(LinearProgressIndicator), findsNothing);
    });
  });
}
