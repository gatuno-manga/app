import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/features/books/domain/entities/book_page_options.dart';
import 'package:gatuno/features/books/presentation/components/molecules/books_active_filters.dart';
import 'package:gatuno/features/books/presentation/models/books_active_filter.dart';
import 'package:gatuno/shared/domain/value_objects/positive_int.dart';

import '../../../../../helpers/pump_app.dart';

void main() {
  Widget chips(
    BookPageOptions options, {
    Map<String, String> labels = const {},
    ValueChanged<BooksActiveFilter>? onRemove,
  }) => Scaffold(
    body: BooksActiveFilters(
      options: options,
      labels: labels,
      onRemove: onRemove ?? (_) {},
    ),
  );

  testWidgets('names tags, exclusions and authors from the labels', (
    tester,
  ) async {
    await tester.pumpApp(
      chips(
        const BookPageOptions(
          tags: ['t1'],
          excludeTags: ['t2'],
          authors: ['a1'],
        ),
        labels: {'t1': 'Action', 't2': 'Drama', 'a1': 'Oda'},
      ),
    );

    expect(find.text('Action'), findsOneWidget);
    expect(find.text('Not Drama'), findsOneWidget);
    expect(find.text('Oda'), findsOneWidget);
  });

  testWidgets('a value not named yet shows its id, one chip per filter', (
    tester,
  ) async {
    await tester.pumpApp(chips(const BookPageOptions(tags: ['t1', 't2'])));

    expect(find.byType(InputChip), findsNWidgets(2));
    expect(find.text('t1'), findsOneWidget);
  });

  testWidgets('the year chip shows its operator', (tester) async {
    await tester.pumpApp(
      chips(
        const BookPageOptions(
          publication: PositiveInt(2020),
          publicationOperator: 'gte',
        ),
      ),
    );

    expect(find.text('≥ 2020'), findsOneWidget);
  });

  testWidgets('removing a chip reports its filter', (tester) async {
    BooksActiveFilter? removed;
    await tester.pumpApp(
      chips(
        const BookPageOptions(tags: ['t1']),
        labels: {'t1': 'Action'},
        onRemove: (f) => removed = f,
      ),
    );

    await tester.tap(find.byTooltip('Remove filter Action'));

    expect(removed?.kind, BooksFilterKind.tag);
    expect(removed?.id, 't1');
  });
}
