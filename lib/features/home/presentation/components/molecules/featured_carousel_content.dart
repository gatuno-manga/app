import 'package:flutter/material.dart';
import '../../../../books/domain/entities/book.dart';
import '../../../../../shared/components/atoms/app_image.dart';
import '../../../../../shared/components/atoms/app_button.dart';
import '../../../../../shared/components/atoms/app_max_width.dart';
import '../../../../../core/di/injection.dart';
import '../../../../../core/image/image_loading_strategy.dart';
import '../../../../../core/layout/window_size_class.dart';
import 'package:gatuno/l10n/app_localizations.dart';
import 'package:gatuno/core/theme/semantic_colors.dart';
import '../../../../../core/router/shell_navigation.dart';
import '../../home_layout.dart';

/// What a hero slide says over its background: cover, title, description and
/// the read button. Phones lay it out along the bottom edge; from medium up it
/// sits in a centered glass panel (`Core/Organism/Home/Destaque`,
/// Platform=Tablet).
class FeaturedCarouselContent extends StatelessWidget {
  final Book book;

  const FeaturedCarouselContent({super.key, required this.book});

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);

    if (!context.windowSizeClass.isMediumUp) {
      return Padding(
        padding: const EdgeInsets.all(24.0),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.end,
          children: [
            _FeaturedCover(book: book, width: 100, height: 150),
            const SizedBox(width: 16),
            Expanded(
              child: _FeaturedInfo(
                book: book,
                alignment: MainAxisAlignment.end,
                descriptionStyle: theme.textTheme.bodyMedium,
                descriptionMaxLines: 2,
                // Space for the page dots.
                bottomSpacing: 16,
              ),
            ),
          ],
        ),
      );
    }

    // The bottom inset leaves room for the page dots under the panel.
    return Padding(
      padding: EdgeInsets.fromLTRB(
        context.homeSidePadding,
        16,
        context.homeSidePadding,
        44,
      ),
      child: AppMaxWidth(
        maxWidth: HomeLayout.carouselPanelMaxWidth,
        child: DecoratedBox(
          decoration: BoxDecoration(
            color: OnImageColors.scrim.withValues(alpha: 0.5),
            borderRadius: BorderRadius.circular(24),
            border: Border.all(
              color: OnImageColors.content.withValues(alpha: 0.2),
            ),
          ),
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 32, vertical: 30),
            child: Row(
              children: [
                _FeaturedCover(book: book, width: 160, height: 240),
                const SizedBox(width: 32),
                Expanded(
                  child: _FeaturedInfo(
                    book: book,
                    alignment: MainAxisAlignment.center,
                    descriptionStyle: theme.textTheme.bodyLarge,
                    descriptionMaxLines: 3,
                    bottomSpacing: 0,
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// The cover, shared with the book detail through the hero transition. Takes
/// no space when the book has none.
class _FeaturedCover extends StatelessWidget {
  final Book book;
  final double width;
  final double height;

  const _FeaturedCover({
    required this.book,
    required this.width,
    required this.height,
  });

  @override
  Widget build(BuildContext context) {
    if (book.cover == null) return const SizedBox.shrink();

    return Hero(
      tag: 'book_cover_${book.id.value}',
      child: ClipRRect(
        borderRadius: BorderRadius.circular(8),
        child: SizedBox(
          width: width,
          height: height,
          child: AppImage(
            imageUrl: book.cover!.value,
            blurHash: book.metadata?.blurHash,
            fit: BoxFit.cover,
            strategy: sl<ImageLoadingStrategy>(),
          ),
        ),
      ),
    );
  }
}

class _FeaturedInfo extends StatelessWidget {
  final Book book;
  final MainAxisAlignment alignment;
  final TextStyle? descriptionStyle;
  final int descriptionMaxLines;
  final double bottomSpacing;

  const _FeaturedInfo({
    required this.book,
    required this.alignment,
    required this.descriptionStyle,
    required this.descriptionMaxLines,
    required this.bottomSpacing,
  });

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context)!;
    final theme = Theme.of(context);
    final description = book.description?.value ?? '';

    return Column(
      mainAxisAlignment: alignment,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          book.title.value,
          style: theme.textTheme.headlineSmall?.copyWith(
            color: OnImageColors.content,
            fontWeight: FontWeight.bold,
          ),
          maxLines: 2,
          overflow: TextOverflow.ellipsis,
        ),
        const SizedBox(height: 8),
        if (description.isNotEmpty)
          // Flexible so a large text scale shortens the description instead
          // of overflowing the panel.
          Flexible(
            child: Text(
              description,
              style: descriptionStyle?.copyWith(
                color: OnImageColors.contentMuted,
              ),
              maxLines: descriptionMaxLines,
              overflow: TextOverflow.ellipsis,
            ),
          ),
        const SizedBox(height: 16),
        AppButton(
          text: l10n.homeFeaturedReadNow,
          onPressed: () => context.pushInTab('/books/${book.id.value}'),
        ),
        SizedBox(height: bottomSpacing),
      ],
    );
  }
}
