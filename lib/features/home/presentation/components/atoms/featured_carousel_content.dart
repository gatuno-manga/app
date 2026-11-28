import 'package:flutter/material.dart';
import '../../../../books/domain/entities/book.dart';
import '../../../../../shared/components/atoms/app_image.dart';
import '../../../../../shared/components/atoms/app_button.dart';
import '../../../../../core/di/injection.dart';
import '../../../../../core/image/image_loading_strategy.dart';
import 'package:gatuno/l10n/app_localizations.dart';
import 'package:gatuno/core/theme/semantic_colors.dart';
import '../../../../../core/layout/window_size_class.dart';
import '../../../../../core/router/shell_navigation.dart';
import '../../../../../shared/components/atoms/app_max_width.dart';
import '../../home_layout.dart';

class FeaturedCarouselContent extends StatelessWidget {
  final Book book;

  const FeaturedCarouselContent({super.key, required this.book});

  @override
  Widget build(BuildContext context) {
    if (context.windowSizeClass.isMediumUp) {
      return _TabletPanel(book: book);
    }

    final l10n = AppLocalizations.of(context)!;
    final theme = Theme.of(context);

    return Padding(
      padding: const EdgeInsets.all(24.0),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.end,
        children: [
          // Cover
          if (book.cover != null)
            Hero(
              tag: 'book_cover_${book.id.value}',
              child: ClipRRect(
                borderRadius: BorderRadius.circular(8),
                child: SizedBox(
                  width: 100,
                  height: 150,
                  child: AppImage(
                    imageUrl: book.cover!.value,
                    blurHash: book.metadata?.blurHash,
                    fit: BoxFit.cover,
                    strategy: sl<ImageLoadingStrategy>(),
                  ),
                ),
              ),
            ),
          const SizedBox(width: 16),

          // Info
          Expanded(
            child: Column(
              mainAxisAlignment: MainAxisAlignment.end,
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
                if (book.description != null &&
                    book.description!.value.isNotEmpty)
                  Text(
                    book.description!.value,
                    style: theme.textTheme.bodyMedium?.copyWith(
                      color: OnImageColors.contentMuted,
                    ),
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                  ),
                const SizedBox(height: 16),
                AppButton(
                  text: l10n.homeFeaturedReadNow,
                  onPressed: () => context.pushInTab('/books/${book.id.value}'),
                ),
                const SizedBox(height: 16), // space for dots
              ],
            ),
          ),
        ],
      ),
    );
  }
}

/// The tablet hero: a centered glass panel with the cover beside the text
/// (`Core/Organism/Home/Destaque`, Platform=Tablet). The bottom inset leaves
/// room for the page dots under the panel.
class _TabletPanel extends StatelessWidget {
  final Book book;

  const _TabletPanel({required this.book});

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context)!;
    final theme = Theme.of(context);
    final description = book.description?.value ?? '';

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
                if (book.cover != null) ...[
                  Hero(
                    tag: 'book_cover_${book.id.value}',
                    child: ClipRRect(
                      borderRadius: BorderRadius.circular(8),
                      child: SizedBox(
                        width: 160,
                        height: 240,
                        child: AppImage(
                          imageUrl: book.cover!.value,
                          blurHash: book.metadata?.blurHash,
                          fit: BoxFit.cover,
                          strategy: sl<ImageLoadingStrategy>(),
                        ),
                      ),
                    ),
                  ),
                  const SizedBox(width: 32),
                ],
                Expanded(
                  child: Column(
                    mainAxisAlignment: MainAxisAlignment.center,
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
                      if (description.isNotEmpty) ...[
                        const SizedBox(height: 8),
                        Flexible(
                          child: Text(
                            description,
                            style: theme.textTheme.bodyLarge?.copyWith(
                              color: OnImageColors.contentMuted,
                            ),
                            maxLines: 3,
                            overflow: TextOverflow.ellipsis,
                          ),
                        ),
                      ],
                      const SizedBox(height: 16),
                      AppButton(
                        text: l10n.homeFeaturedReadNow,
                        onPressed: () =>
                            context.pushInTab('/books/${book.id.value}'),
                      ),
                    ],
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
