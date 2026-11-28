import 'package:flutter/material.dart';

import '../../../../../core/layout/window_size_class.dart';
import '../../../domain/entities/book.dart';
import '../../../domain/entities/books_view_preferences.dart';
import '../molecules/book_card.dart';
import '../molecules/book_cover_card.dart';
import 'book_grid.dart';
import 'book_list.dart';

/// The sliver book list in whichever layout the preferences ask for.
///
/// On compact windows the column count is the user's preference. From medium
/// up it follows the width instead (160 dp cards, 320 dp list rows).
class BooksCollection extends StatelessWidget {
  final List<Book> books;
  final BooksViewPreferences preferences;
  final Widget? footer;

  const BooksCollection({
    super.key,
    required this.books,
    required this.preferences,
    this.footer,
  });

  /// Smallest book card, and smallest list row, of the adaptive layouts.
  static const double minCardWidth = 160;
  static const double minListRowWidth = 320;

  @override
  Widget build(BuildContext context) {
    final adaptive = context.windowSizeClass.isMediumUp;
    return switch (preferences.layout) {
      BooksLayoutMode.grid => BookGrid(
        books: books,
        columns: adaptive ? null : preferences.columns,
        minCardWidth: adaptive ? minCardWidth : null,
        childAspectRatio: BookCard.aspectRatio,
        itemBuilder: (book) => BookCard(book: book),
        footer: footer,
      ),
      BooksLayoutMode.cover => BookGrid(
        books: books,
        columns: adaptive ? null : preferences.columns,
        minCardWidth: adaptive ? minCardWidth : null,
        childAspectRatio: BookCoverCard.aspectRatio,
        itemBuilder: (book) => BookCoverCard(book: book),
        footer: footer,
      ),
      BooksLayoutMode.list => BookListView(
        books: books,
        minRowWidth: adaptive ? minListRowWidth : null,
        footer: footer,
      ),
    };
  }
}
