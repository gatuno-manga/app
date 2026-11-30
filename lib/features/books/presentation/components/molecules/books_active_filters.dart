import 'package:flutter/material.dart';
import 'package:gatuno/l10n/app_localizations.dart';

import '../../../domain/entities/book_page_options.dart';
import '../../../domain/entities/book_type.dart';
import '../../book_type_label.dart';
import '../../models/books_active_filter.dart';
import '../atoms/books_filter_chip.dart';

/// Removable chips for the applied filters, under the controls row.
///
/// [labels] names tag and author ids; a value without a name yet is left
/// out until it has one.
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

  String? _label(AppLocalizations l10n, BooksActiveFilter f) {
    switch (f.kind) {
      case BooksFilterKind.type:
        return bookTypeLabel(l10n, TypeBook.values.asNameMap()[f.id]);
      case BooksFilterKind.publication:
        final op = _operators[options.publicationOperator] ?? '=';
        return '$op ${options.publication!.value}';
      case BooksFilterKind.tag:
      case BooksFilterKind.author:
        return labels[f.id];
      case BooksFilterKind.excludeTag:
        final name = labels[f.id];
        return name == null ? null : l10n.booksFilterExcluded(name);
      case BooksFilterKind.sensitive:
        return f.id;
    }
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context)!;
    final chips = <Widget>[];
    for (final filter in BooksActiveFilter.of(options)) {
      final label = _label(l10n, filter);
      if (label == null) continue;
      chips.add(
        BooksFilterChip(label: label, onRemove: () => onRemove(filter)),
      );
    }
    if (chips.isEmpty) return const SizedBox.shrink();
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 4, 16, 8),
      child: Wrap(spacing: 8, runSpacing: 4, children: chips),
    );
  }
}
