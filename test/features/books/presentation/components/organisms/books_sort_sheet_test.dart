import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/features/books/domain/entities/book_page_options.dart';
import 'package:gatuno/features/books/presentation/components/organisms/books_sort_sheet.dart';

import '../../../../../helpers/pump_app.dart';

void main() {
  testWidgets('lists the eight options with the current one selected', (
    tester,
  ) async {
    await tester.pumpApp(
      Scaffold(
        body: BooksSortSheet(
          selected: const SortOption('title', SortOrder.asc),
          onSelected: (_) {},
        ),
      ),
    );

    expect(find.byType(Radio<SortOption>), findsNWidgets(8));
    final group = tester.widget<RadioGroup<SortOption>>(
      find.byType(RadioGroup<SortOption>),
    );
    expect(group.groupValue, const SortOption('title', SortOrder.asc));
    expect(find.text('Most Recent Published'), findsOneWidget);
  });

  testWidgets('tapping a row reports that option', (tester) async {
    SortOption? picked;
    await tester.pumpApp(
      Scaffold(
        body: BooksSortSheet(
          selected: const SortOption('createdAt', SortOrder.desc),
          onSelected: (o) => picked = o,
        ),
      ),
    );

    await tester.tap(find.text('Oldest Update'));

    expect(picked, const SortOption('updatedAt', SortOrder.asc));
  });
}
