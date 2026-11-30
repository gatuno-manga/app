import 'package:flutter/material.dart';
import '../../../domain/entities/book.dart';
import '../atoms/book_cover.dart';
import '../atoms/book_type_badge.dart';
import 'book_info.dart';
import '../../../../../core/router/shell_navigation.dart';

class BookListItem extends StatelessWidget {
  /// The side padding of phone rows; grids set it to 0 and space the cells
  /// themselves, so two columns are 16 dp apart as in Figma.
  static const double phoneHorizontalPadding = 16;

  final Book book;
  final double horizontalPadding;

  const BookListItem({
    super.key,
    required this.book,
    this.horizontalPadding = phoneHorizontalPadding,
  });

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);

    return InkWell(
      onTap: () => context.pushInTab('/books/${book.id}'),
      child: Padding(
        padding: EdgeInsets.symmetric(
          horizontal: horizontalPadding,
          vertical: 8,
        ),
        child: SizedBox(
          height: 100,
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              SizedBox(
                width: 70,
                height: 100,
                child: Stack(
                  fit: StackFit.expand,
                  children: [
                    BookCover(
                      imageUrl: book.cover?.value,
                      blurHash: book.metadata?.blurHash,
                      width: 70,
                      height: 100,
                    ),
                    PositionedBookTypeBadge(type: book.type, inset: 4),
                  ],
                ),
              ),
              const SizedBox(width: 16),
              Expanded(
                child: BookInfo(
                  title: book.title.value,
                  description: book.description?.value,
                  titleStyle: theme.textTheme.titleMedium?.copyWith(
                    fontWeight: FontWeight.bold,
                    fontSize: 16,
                  ),
                  descriptionStyle: theme.textTheme.bodySmall?.copyWith(
                    color: theme.colorScheme.onSurfaceVariant,
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
