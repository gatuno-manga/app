import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/features/books/domain/entities/book.dart';
import 'package:gatuno/features/books/domain/entities/books_view_preferences.dart';
import 'package:gatuno/features/books/domain/value_objects/book_id.dart';
import 'package:gatuno/features/books/domain/value_objects/book_title.dart';
import 'package:gatuno/features/books/presentation/components/molecules/book_card.dart';
import 'package:gatuno/features/books/presentation/components/molecules/book_cover_card.dart';
import 'package:gatuno/features/books/presentation/components/molecules/book_list_item.dart';
import 'package:gatuno/features/books/presentation/components/organisms/books_collection.dart';

import '../../../../../helpers/pump_app.dart';
import '../../../../../helpers/window_size.dart';

void main() {
  adaptiveTests();

  final books = List.generate(
    4,
    (i) => Book(id: BookId('$i'), title: BookTitle('Book $i')),
  );

  Future<void> pump(WidgetTester tester, BooksViewPreferences prefs) {
    usePhoneWindow(tester);
    return tester.pumpApp(
      Scaffold(
        body: CustomScrollView(
          slivers: [BooksCollection(books: books, preferences: prefs)],
        ),
      ),
    );
  }

  testWidgets('grid layout renders BookCard in the chosen columns', (
    tester,
  ) async {
    await pump(
      tester,
      const BooksViewPreferences(layout: BooksLayoutMode.grid, columns: 4),
    );

    expect(find.byType(BookCard), findsNWidgets(4));
    expect(find.byType(BookCoverCard), findsNothing);
    final padding = tester.widget<SliverPadding>(find.byType(SliverPadding));
    expect(padding.padding.horizontal, 32);
    final grid = tester.widget<SliverGrid>(find.byType(SliverGrid));
    final delegate =
        grid.gridDelegate as SliverGridDelegateWithFixedCrossAxisCount;
    expect(delegate.crossAxisCount, 4);
    expect(delegate.crossAxisSpacing, 16);
    expect(delegate.mainAxisSpacing, 20);
  });

  testWidgets('cover layout renders BookCoverCard', (tester) async {
    await pump(
      tester,
      const BooksViewPreferences(layout: BooksLayoutMode.cover, columns: 2),
    );

    expect(find.byType(BookCoverCard), findsNWidgets(4));
    expect(find.byType(BookCard), findsNothing);
  });

  testWidgets('list layout renders BookListItem', (tester) async {
    await pump(
      tester,
      const BooksViewPreferences(layout: BooksLayoutMode.list),
    );

    expect(find.byType(BookListItem), findsNWidgets(4));
    expect(find.byType(SliverGrid), findsNothing);
  });

  testWidgets('renders the footer after the items', (tester) async {
    await tester.pumpApp(
      Scaffold(
        body: CustomScrollView(
          slivers: [
            BooksCollection(
              books: books.take(2).toList(),
              preferences: const BooksViewPreferences(columns: 4),
              footer: const Text('footer'),
            ),
          ],
        ),
      ),
    );

    expect(find.text('footer'), findsOneWidget);
    expect(
      tester.getRect(find.text('footer')).top,
      greaterThan(tester.getRect(find.byType(BookCard).first).bottom),
    );
  });
}

void adaptiveTests() {
  final books = List.generate(
    12,
    (i) => Book(id: BookId('$i'), title: BookTitle('Book $i')),
  );

  Future<void> pumpAt(
    WidgetTester tester,
    double width,
    BooksViewPreferences prefs,
  ) {
    setWindowSize(tester, Size(width, 1194));
    return tester.pumpApp(
      Scaffold(
        body: CustomScrollView(
          slivers: [BooksCollection(books: books, preferences: prefs)],
        ),
      ),
    );
  }

  int gridColumns(WidgetTester tester) {
    final grid = tester.widget<SliverGrid>(find.byType(SliverGrid));
    return (grid.gridDelegate as SliverGridDelegateWithFixedCrossAxisCount)
        .crossAxisCount;
  }

  // The tests mount the collection alone, without the 80 dp rail, so the
  // widths are the window widths minus 2 x 24 dp padding.
  for (final (width, expected) in [(834.0, 4), (1194.0, 6)]) {
    testWidgets(
      'grid at $width dp takes $expected columns, not the preference',
      (tester) async {
        await pumpAt(
          tester,
          width,
          const BooksViewPreferences(layout: BooksLayoutMode.grid, columns: 2),
        );

        expect(gridColumns(tester), expected);
      },
    );

    testWidgets('cover layout at $width dp follows the width too', (
      tester,
    ) async {
      await pumpAt(
        tester,
        width,
        const BooksViewPreferences(layout: BooksLayoutMode.cover, columns: 1),
      );

      expect(gridColumns(tester), expected);
    });
  }

  for (final (width, expected) in [(834.0, 2), (1194.0, 3)]) {
    testWidgets('list at $width dp becomes $expected columns of rows', (
      tester,
    ) async {
      await pumpAt(
        tester,
        width,
        const BooksViewPreferences(layout: BooksLayoutMode.list),
      );

      expect(gridColumns(tester), expected);
      final delegate =
          tester.widget<SliverGrid>(find.byType(SliverGrid)).gridDelegate
              as SliverGridDelegateWithFixedCrossAxisCount;
      expect(delegate.mainAxisExtent, 116);
    });
  }

  testWidgets('a phone keeps the one-column list', (tester) async {
    await pumpAt(
      tester,
      phoneWidth,
      const BooksViewPreferences(layout: BooksLayoutMode.list),
    );

    expect(find.byType(SliverFixedExtentList), findsOneWidget);
    expect(find.byType(SliverGrid), findsNothing);
  });
}
