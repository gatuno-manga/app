import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/features/books/domain/entities/book_page_options.dart';
import 'package:gatuno/features/books/domain/entities/book_type.dart';
import 'package:gatuno/features/books/presentation/models/books_active_filter.dart';
import 'package:gatuno/shared/domain/value_objects/positive_int.dart';

void main() {
  test('no filters, no chips', () {
    expect(BooksActiveFilter.of(const BookPageOptions()), isEmpty);
  });

  test('one entry per value, in the order of the filter sheet', () {
    final filters = BooksActiveFilter.of(
      const BookPageOptions(
        type: [TypeBook.manga, TypeBook.book],
        publication: PositiveInt(2020),
        tags: ['t1'],
        excludeTags: ['t2'],
        authors: ['a1'],
        sensitiveContent: ['Gore'],
      ),
    );

    expect(filters.map((f) => (f.kind, f.id)), [
      (BooksFilterKind.type, 'manga'),
      (BooksFilterKind.type, 'book'),
      (BooksFilterKind.publication, ''),
      (BooksFilterKind.tag, 't1'),
      (BooksFilterKind.excludeTag, 't2'),
      (BooksFilterKind.author, 'a1'),
      (BooksFilterKind.sensitive, 'Gore'),
    ]);
  });

  test('search and sort are not filters', () {
    expect(
      BooksActiveFilter.of(
        const BookPageOptions(search: 'one', orderBy: 'title'),
      ),
      isEmpty,
    );
  });
}
