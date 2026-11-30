import 'package:flutter/material.dart';

import '../atoms/books_filter_action.dart';
import '../atoms/books_sort_action.dart';
import '../atoms/books_view_options_action.dart';

/// The row above the list: sort, view options and filters (Figma #228).
/// The online/downloaded source toggle joins it on the left (#325).
class BooksControlsRow extends StatelessWidget {
  final VoidCallback onSort;
  final VoidCallback onViewOptions;
  final VoidCallback onFilters;
  final int activeFilterCount;

  const BooksControlsRow({
    super.key,
    required this.onSort,
    required this.onViewOptions,
    required this.onFilters,
    this.activeFilterCount = 0,
  });

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 4),
      child: Row(
        mainAxisAlignment: MainAxisAlignment.end,
        spacing: 8,
        children: [
          BooksSortAction(onPressed: onSort),
          BooksViewOptionsAction(onPressed: onViewOptions),
          BooksFilterAction(
            onPressed: onFilters,
            activeCount: activeFilterCount,
          ),
        ],
      ),
    );
  }
}
