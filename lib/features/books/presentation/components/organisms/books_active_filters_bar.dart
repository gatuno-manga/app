import 'package:flutter/material.dart';

import '../../../domain/entities/book_page_options.dart';
import '../../models/books_active_filter.dart';
import '../../models/filter_option.dart';
import '../molecules/books_active_filters.dart';

/// [BooksActiveFilters] with the tag and author names looked up from the
/// filter options (cached by the view model), so a chip reads "Action" and
/// not an id.
class BooksActiveFiltersBar extends StatefulWidget {
  final BookPageOptions options;
  final ValueChanged<BooksActiveFilter> onRemove;
  final Future<List<FilterOption>> Function() loadTags;
  final Future<List<FilterOption>> Function() loadAuthors;

  const BooksActiveFiltersBar({
    super.key,
    required this.options,
    required this.onRemove,
    required this.loadTags,
    required this.loadAuthors,
  });

  @override
  State<BooksActiveFiltersBar> createState() => _BooksActiveFiltersBarState();
}

class _BooksActiveFiltersBarState extends State<BooksActiveFiltersBar> {
  Map<String, String> _labels = const {};

  @override
  void initState() {
    super.initState();
    _resolve();
  }

  @override
  void didUpdateWidget(BooksActiveFiltersBar oldWidget) {
    super.didUpdateWidget(oldWidget);
    final o = widget.options;
    final old = oldWidget.options;
    if (o.tags != old.tags ||
        o.excludeTags != old.excludeTags ||
        o.authors != old.authors) {
      _resolve();
    }
  }

  Future<void> _resolve() async {
    final o = widget.options;
    final needsTags =
        (o.tags?.isNotEmpty ?? false) || (o.excludeTags?.isNotEmpty ?? false);
    final needsAuthors = o.authors?.isNotEmpty ?? false;
    if (!needsTags && !needsAuthors) return;
    // A failed lookup leaves those chips out; the filter still applies.
    Future<List<FilterOption>> safe(Future<List<FilterOption>> Function() f) =>
        f().catchError((Object _) => const <FilterOption>[]);
    final results = await Future.wait([
      if (needsTags) safe(widget.loadTags),
      if (needsAuthors) safe(widget.loadAuthors),
    ]);
    if (!mounted) return;
    setState(() {
      _labels = {
        for (final list in results)
          for (final option in list) option.id: option.label,
      };
    });
  }

  @override
  Widget build(BuildContext context) {
    return BooksActiveFilters(
      options: widget.options,
      labels: _labels,
      onRemove: widget.onRemove,
    );
  }
}
