import 'package:flutter/material.dart';
import '../../../../../core/layout/adaptive_columns.dart';
import '../../../domain/entities/book.dart';

/// A sliver grid of books; place it in a [CustomScrollView].
///
/// Give either [columns] (a fixed count, the phone) or [minCardWidth] (the
/// count follows the width, tablets).
class BookGrid extends StatelessWidget {
  /// Medium and expanded windows: 24 dp side padding and 16 dp gaps.
  static const double adaptiveSidePadding = 24;
  static const double gap = 16;

  final List<Book> books;
  final int? columns;
  final double? minCardWidth;
  final double childAspectRatio;
  final Widget Function(Book book) itemBuilder;
  final Widget? footer;

  const BookGrid({
    super.key,
    required this.books,
    this.columns,
    this.minCardWidth,
    required this.childAspectRatio,
    required this.itemBuilder,
    this.footer,
  }) : assert(
         (columns == null) != (minCardWidth == null),
         'Give columns or minCardWidth, not both',
       );

  @override
  Widget build(BuildContext context) {
    final minWidth = minCardWidth;
    return SliverMainAxisGroup(
      slivers: [
        SliverPadding(
          // Same side inset as the toolbar and the list rows.
          padding: EdgeInsets.symmetric(
            horizontal: minWidth == null ? 16 : adaptiveSidePadding,
            vertical: 8,
          ),
          sliver: minWidth == null
              ? _grid(columns!)
              : SliverLayoutBuilder(
                  builder: (context, constraints) => _grid(
                    adaptiveColumnCount(
                      availableWidth: constraints.crossAxisExtent,
                      minItemWidth: minWidth,
                      gap: gap,
                    ),
                  ),
                ),
        ),
        if (footer != null) SliverToBoxAdapter(child: footer),
      ],
    );
  }

  Widget _grid(int count) {
    return SliverGrid(
      gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
        crossAxisCount: count,
        childAspectRatio: childAspectRatio,
        // Figma gutters: 16 between columns, 20 between rows.
        crossAxisSpacing: gap,
        mainAxisSpacing: 20,
      ),
      delegate: SliverChildBuilderDelegate(
        (context, index) => itemBuilder(books[index]),
        childCount: books.length,
      ),
    );
  }
}
