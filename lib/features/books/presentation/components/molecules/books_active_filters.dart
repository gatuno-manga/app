import 'package:flutter/material.dart';
import 'package:gatuno/l10n/app_localizations.dart';

import '../../../domain/entities/book_page_options.dart';
import '../../../domain/entities/book_type.dart';
import '../../book_type_label.dart';
import '../../models/books_active_filter.dart';
import '../atoms/books_filter_chip.dart';

/// Removable chips for the applied filters, under the controls row.
///
/// [labels] names tag and author ids; one not named yet shows its id, so the
/// chips always match the count on the filter button.
class BooksActiveFilters extends StatelessWidget {
  final BookPageOptions options;
  final Map<String, String> labels;
  final ValueChanged<BooksActiveFilter> onRemove;

  const BooksActiveFilters({
    super.key,
    required this.options,
    required this.labels,
    required this.onRemove,
  });

  static const _operators = {
    'eq': '=',
    'gt': '>',
    'lt': '<',
    'gte': '≥',
    'lte': '≤',
  };

  String _label(AppLocalizations l10n, BooksActiveFilter f) {
    switch (f.kind) {
      case BooksFilterKind.type:
        return bookTypeLabel(l10n, TypeBook.values.asNameMap()[f.id]);
      case BooksFilterKind.publication:
        final op = _operators[options.publicationOperator] ?? '=';
        return '$op ${options.publication!.value}';
      case BooksFilterKind.tag:
      case BooksFilterKind.author:
        return labels[f.id] ?? f.id;
      case BooksFilterKind.excludeTag:
        return l10n.booksFilterExcluded(labels[f.id] ?? f.id);
      case BooksFilterKind.sensitive:
        return f.id;
    }
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context)!;
    final chips = <Widget>[];
    for (final filter in BooksActiveFilter.of(options)) {
      chips.add(
        BooksFilterChip(
          label: _label(l10n, filter),
          onRemove: () => onRemove(filter),
        ),
      );
    }
    if (chips.isEmpty) return const SizedBox.shrink();
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 4, 16, 8),
      child: Wrap(spacing: 8, runSpacing: 4, children: chips),
    );
  }
}
