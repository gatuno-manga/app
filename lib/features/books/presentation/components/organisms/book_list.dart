import 'package:flutter/material.dart';
import '../../../../../core/layout/adaptive_columns.dart';
import '../../../domain/entities/book.dart';
import '../molecules/book_list_item.dart';

/// A sliver list of books; place it in a [CustomScrollView].
///
/// With [minRowWidth] the rows form a grid whose column count follows the
/// width (tablets); without it they are one column.
class BookListView extends StatelessWidget {
  static const double rowExtent = 116;

  final List<Book> books;
  final double? minRowWidth;
  final Widget? footer;

  const BookListView({
    super.key,
    required this.books,
    this.minRowWidth,
    this.footer,
  });

  @override
  Widget build(BuildContext context) {
    final minWidth = minRowWidth;
    final delegate = SliverChildBuilderDelegate(
      (context, index) => BookListItem(book: books[index]),
      childCount: books.length,
    );
    return SliverMainAxisGroup(
      slivers: [
        if (minWidth == null)
          SliverFixedExtentList(itemExtent: rowExtent, delegate: delegate)
        else
          // Each row already pads itself 16 dp, so 8 dp here gives the 24 dp
          // side inset of the grids.
          SliverPadding(
            padding: const EdgeInsets.symmetric(horizontal: 8),
            sliver: SliverLayoutBuilder(
              builder: (context, constraints) => SliverGrid(
                gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
                  crossAxisCount: adaptiveColumnCount(
                    availableWidth: constraints.crossAxisExtent,
                    minItemWidth: minWidth,
                    gap: 0,
                  ),
                  mainAxisExtent: rowExtent,
                ),
                delegate: delegate,
              ),
            ),
          ),
        if (footer != null) SliverToBoxAdapter(child: footer),
      ],
    );
  }
}
