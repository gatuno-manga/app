import 'package:flutter/material.dart';
import 'package:gatuno/features/books/domain/entities/author.dart';
import 'package:gatuno/l10n/app_localizations.dart';

class BookDetailsHeader extends StatelessWidget {
  final String title;
  final List<Author> authors;
  final int? totalChapters;
  final int? publicationYear;

  /// Centers the text (phones and the expanded pane); false aligns it to the
  /// start, beside the cover.
  final bool centered;

  const BookDetailsHeader({
    super.key,
    required this.title,
    required this.authors,
    this.totalChapters,
    this.publicationYear,
    this.centered = true,
  });

  @override
  Widget build(BuildContext context) {
    final textTheme = Theme.of(context).textTheme;
    final colorScheme = Theme.of(context).colorScheme;
    final l10n = AppLocalizations.of(context)!;

    final textAlign = centered ? TextAlign.center : TextAlign.start;

    return Column(
      crossAxisAlignment: centered
          ? CrossAxisAlignment.center
          : CrossAxisAlignment.start,
      children: [
        Text(
          title,
          style: textTheme.headlineMedium?.copyWith(
            fontWeight: FontWeight.bold,
            color: colorScheme.onSurface,
          ),
          textAlign: textAlign,
        ),
        const SizedBox(height: 8),
        Text(
          authors.map((e) => e.name.value).join(', '),
          style: textTheme.bodyLarge?.copyWith(
            fontWeight: FontWeight.w600,
            color: colorScheme.onSurface.withValues(alpha: 0.8),
          ),
          textAlign: textAlign,
        ),
        const SizedBox(height: 12),
        if (totalChapters != null) ...[
          Text(
            '$totalChapters ${l10n.booksChapterCount}',
            style: textTheme.bodyMedium?.copyWith(
              color: colorScheme.onSurface.withValues(alpha: 0.7),
            ),
          ),
          const SizedBox(height: 4),
        ],
        if (publicationYear != null)
          Text(
            '${l10n.booksPublicationYear} $publicationYear',
            style: textTheme.bodyMedium?.copyWith(
              color: colorScheme.onSurface.withValues(alpha: 0.7),
            ),
          ),
      ],
    );
  }
}
