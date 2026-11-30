import 'package:flutter/material.dart';
import 'package:gatuno/l10n/app_localizations.dart';

import '../../../../../shared/components/atoms/app_sheet_handle.dart';
import '../../../../../shared/components/atoms/app_sheet_title.dart';
import '../../../../../shared/components/molecules/app_radio_row.dart';
import '../../../../../shared/utils/bottom_sheet_utils.dart';
import '../../../domain/entities/book_page_options.dart';

/// The sort choices as radio rows; picking one applies it and closes.
class BooksSortSheet extends StatelessWidget {
  final SortOption selected;
  final ValueChanged<SortOption> onSelected;

  const BooksSortSheet({
    super.key,
    required this.selected,
    required this.onSelected,
  });

  static Future<void> show(
    BuildContext context, {
    required SortOption selected,
    required ValueChanged<SortOption> onSelected,
  }) {
    return showAppModalBottomSheet<void>(
      context: context,
      glass: true,
      builder: (sheetContext) => BooksSortSheet(
        selected: selected,
        onSelected: (option) {
          Navigator.pop(sheetContext);
          onSelected(option);
        },
      ),
    );
  }

  static List<(SortOption, String)> _choices(AppLocalizations l10n) => [
    (
      const SortOption('createdAt', SortOrder.desc),
      l10n.booksSortMostRecentAdded,
    ),
    (const SortOption('createdAt', SortOrder.asc), l10n.booksSortOldestAdded),
    (const SortOption('title', SortOrder.asc), l10n.booksSortAlphabeticalAZ),
    (const SortOption('title', SortOrder.desc), l10n.booksSortAlphabeticalZA),
    (
      const SortOption('updatedAt', SortOrder.desc),
      l10n.booksSortMostRecentUpdate,
    ),
    (const SortOption('updatedAt', SortOrder.asc), l10n.booksSortOldestUpdate),
    (
      const SortOption('publication', SortOrder.desc),
      l10n.booksSortMostRecentPublished,
    ),
    (
      const SortOption('publication', SortOrder.asc),
      l10n.booksSortOldestPublished,
    ),
  ];

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context)!;

    return SingleChildScrollView(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          const AppSheetHandle(),
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 0, 16, 8),
            child: AppSheetTitle(text: l10n.booksSortTitle),
          ),
          RadioGroup<SortOption>(
            groupValue: selected,
            onChanged: (option) {
              if (option != null) onSelected(option);
            },
            child: Column(
              children: [
                for (final (option, label) in _choices(l10n))
                  AppRadioRow<SortOption>(value: option, label: label),
              ],
            ),
          ),
          const SizedBox(height: 8),
        ],
      ),
    );
  }
}
