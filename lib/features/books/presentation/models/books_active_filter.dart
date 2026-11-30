import '../../domain/entities/book_page_options.dart';
import '../../domain/entities/book_type.dart';

enum BooksFilterKind { type, publication, tag, excludeTag, author, sensitive }

/// One applied filter value, shown as a removable chip.
class BooksActiveFilter {
  final BooksFilterKind kind;

  /// The tag or author id, the type or sensitive-content name; unused for
  /// the publication filter.
  final String id;

  const BooksActiveFilter(this.kind, this.id);

  /// Every value [options] filters by, one per chip.
  static List<BooksActiveFilter> of(BookPageOptions options) => [
    for (final t in options.type ?? const <TypeBook>[])
      BooksActiveFilter(BooksFilterKind.type, t.name),
    if (options.publication != null)
      const BooksActiveFilter(BooksFilterKind.publication, ''),
    for (final t in options.tags ?? const <String>[])
      BooksActiveFilter(BooksFilterKind.tag, t),
    for (final t in options.excludeTags ?? const <String>[])
      BooksActiveFilter(BooksFilterKind.excludeTag, t),
    for (final a in options.authors ?? const <String>[])
      BooksActiveFilter(BooksFilterKind.author, a),
    for (final s in options.sensitiveContent ?? const <String>[])
      BooksActiveFilter(BooksFilterKind.sensitive, s),
  ];
}
