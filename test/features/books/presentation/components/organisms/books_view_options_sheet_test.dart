import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/features/books/domain/entities/books_view_preferences.dart';
import 'package:gatuno/features/books/presentation/components/molecules/books_columns_picker.dart';
import 'package:gatuno/features/books/presentation/components/molecules/books_view_mode_selector.dart';
import 'package:gatuno/features/books/presentation/components/organisms/books_view_options_sheet.dart';

import '../../../../../helpers/pump_app.dart';
import '../../../../../helpers/window_size.dart';

void main() {
  late StreamController<BooksViewPreferences> states;

  setUp(() {
    states = StreamController<BooksViewPreferences>.broadcast();
  });

  tearDown(() => states.close());

  Future<void> pump(
    WidgetTester tester, {
    double width = phoneWidth,
    BooksViewPreferences prefs = const BooksViewPreferences(),
    ValueChanged<int>? onColumnsChanged,
    ValueChanged<BooksLayoutMode>? onLayoutChanged,
  }) {
    setWindowSize(tester, Size(width, 844));
    return tester.pumpApp(
      Scaffold(
        body: BooksViewOptionsSheet(
          preferences: states.stream,
          initial: prefs,
          onColumnsChanged: onColumnsChanged ?? (_) {},
          onLayoutChanged: onLayoutChanged ?? (_) {},
        ),
      ),
    );
  }

  testWidgets('shows the title, the layout selector and the Columns picker', (
    tester,
  ) async {
    await pump(tester);

    expect(find.text('View options'), findsOneWidget);
    expect(find.text('Columns'), findsOneWidget);
    expect(find.byType(BooksViewModeSelector), findsOneWidget);
    expect(find.text('Navigation'), findsNothing);
    expect(find.text('Pages'), findsNothing);
  });

  for (final width in [tabletPortraitWidth, tabletLandscapeWidth]) {
    testWidgets(
      'hides the Columns picker at $width dp, keeps the layout selector',
      (tester) async {
        await pump(tester, width: width);

        expect(find.byType(BooksColumnsPicker), findsNothing);
        expect(find.text('Columns'), findsNothing);
        expect(find.byType(BooksViewModeSelector), findsOneWidget);
      },
    );
  }

  testWidgets('shows the Columns picker on a phone', (tester) async {
    await pump(tester);

    expect(find.byType(BooksColumnsPicker), findsOneWidget);
  });

  testWidgets('tapping a column count reports it', (tester) async {
    int? columns;
    await pump(tester, onColumnsChanged: (v) => columns = v);

    await tester.tap(find.text('3'));

    expect(columns, 3);
  });

  testWidgets('tapping a layout reports it', (tester) async {
    BooksLayoutMode? layout;
    await pump(tester, onLayoutChanged: (v) => layout = v);

    await tester.tap(find.bySemanticsLabel('List'));

    expect(layout, BooksLayoutMode.list);
  });

  testWidgets('columns picker is disabled in list layout', (tester) async {
    await pump(
      tester,
      prefs: const BooksViewPreferences(layout: BooksLayoutMode.list),
    );

    final picker = tester.widget<BooksColumnsPicker>(
      find.byType(BooksColumnsPicker),
    );
    expect(picker.onChanged, isNull);
  });

  testWidgets('does not overflow on a short screen with large text', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(800, 320);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    tester.platformDispatcher.textScaleFactorTestValue = 2.0;
    addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);

    await pump(tester);

    expect(tester.takeException(), isNull);
    expect(find.byType(SingleChildScrollView), findsOneWidget);
  });

  testWidgets('dims the Columns label when the picker is disabled', (
    tester,
  ) async {
    await pump(
      tester,
      prefs: const BooksViewPreferences(layout: BooksLayoutMode.list),
    );

    final label = tester.widget<Text>(find.text('Columns'));
    final context = tester.element(find.text('Columns'));
    expect(
      label.style?.color,
      Theme.of(context).colorScheme.onSurface.withValues(alpha: 0.38),
    );
  });

  testWidgets('reflects a newer state from the stream', (tester) async {
    await pump(tester);

    states.add(const BooksViewPreferences(columns: 4));
    await tester.pump();

    final picker = tester.widget<BooksColumnsPicker>(
      find.byType(BooksColumnsPicker),
    );
    expect(picker.value, 4);
  });
}
