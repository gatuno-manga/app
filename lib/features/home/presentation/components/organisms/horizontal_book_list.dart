import 'package:flutter/material.dart';
import '../../../../../core/layout/window_size_class.dart';
import '../../../../books/domain/entities/book.dart';
import '../../../../books/presentation/components/molecules/book_card.dart';
import '../../../../../shared/components/atoms/app_skeleton.dart';
import '../../home_layout.dart';

/// A horizontal row of book cards. On phones the cards have a fixed
/// [cardWidth]; from medium up the width is derived so
/// [HomeLayout.cardsPerRow] cards fit the viewport and the rest scroll in.
class HorizontalBookList extends StatelessWidget {
  static const double _gap = 12;

  final List<Book> books;
  final bool isLoading;
  final double cardWidth;

  const HorizontalBookList({
    super.key,
    required this.books,
    this.isLoading = false,
    this.cardWidth = 140,
  });

  @override
  Widget build(BuildContext context) {
    if (!isLoading && books.isEmpty) return const SizedBox.shrink();

    final sizeClass = context.windowSizeClass;
    final padding = HomeLayout.sidePadding(sizeClass);
    final perRow = HomeLayout.cardsPerRow(sizeClass);

    return LayoutBuilder(
      builder: (context, constraints) {
        final width = perRow == null
            ? cardWidth
            : (constraints.maxWidth - 2 * padding - (perRow - 1) * _gap) /
                  perRow;
        // The grid card's own ratio, so the title below the cover fits.
        final height = width / BookCard.aspectRatio;
        final count = isLoading ? (perRow ?? 5) : books.length;

        return SizedBox(
          height: height,
          child: ListView.separated(
            padding: EdgeInsets.symmetric(horizontal: padding),
            scrollDirection: Axis.horizontal,
            itemCount: count,
            separatorBuilder: (context, index) => const SizedBox(width: _gap),
            itemBuilder: (context, index) {
              if (isLoading) {
                return AppSkeleton.block(width: width, height: height);
              }
              return SizedBox(
                width: width,
                child: BookCard(book: books[index]),
              );
            },
          ),
        );
      },
    );
  }
}
