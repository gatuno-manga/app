import 'package:flutter/material.dart';
import 'package:gatuno/l10n/app_localizations.dart';

import '../../../../../core/layout/window_size_class.dart';
import '../../../../../shared/components/atoms/app_sheet_handle.dart';
import '../../../../../shared/components/atoms/app_sheet_title.dart';
import '../../../../../shared/utils/bottom_sheet_utils.dart';
import '../../../domain/entities/books_view_preferences.dart';
import '../../view_models/books_view_model.dart';
import '../molecules/books_columns_picker.dart';
import '../molecules/books_view_mode_selector.dart';

/// Layout and columns; every change applies at once.
class BooksViewOptionsSheet extends StatelessWidget {
  final Stream<BooksViewPreferences> preferences;
  final BooksViewPreferences initial;
  final ValueChanged<BooksLayoutMode> onLayoutChanged;
  final ValueChanged<int> onColumnsChanged;

  const BooksViewOptionsSheet({
    super.key,
    required this.preferences,
    required this.initial,
    required this.onLayoutChanged,
    required this.onColumnsChanged,
  });

  static Future<void> show(BuildContext context, BooksViewModel viewModel) {
    return showAppModalBottomSheet<void>(
      context: context,
      glass: true,
      builder: (_) => BooksViewOptionsSheet(
        // Rebuild only when the preferences change, not on every fetch.
        preferences: viewModel.stateStream.map((s) => s.preferences).distinct(),
        initial: viewModel.preferences,
        onLayoutChanged: viewModel.setLayoutMode,
        onColumnsChanged: viewModel.setColumns,
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context)!;

    return StreamBuilder<BooksViewPreferences>(
      stream: preferences,
      initialData: initial,
      builder: (context, snapshot) {
        final preferences = snapshot.data!;
        final hasColumns = preferences.layout != BooksLayoutMode.list;
        // From medium up the columns follow the window width.
        final showColumns = !context.windowSizeClass.isMediumUp;

        return SingleChildScrollView(
          padding: const EdgeInsets.fromLTRB(16, 0, 16, 16),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: 16,
            children: [
              const AppSheetHandle(),
              AppSheetTitle(text: l10n.booksViewOptions),
              Align(
                alignment: Alignment.centerLeft,
                child: BooksViewModeSelector(
                  value: preferences.layout,
                  onChanged: onLayoutChanged,
                ),
              ),
              if (showColumns)
                BooksColumnsPicker(
                  value: preferences.columns,
                  onChanged: hasColumns ? onColumnsChanged : null,
                ),
            ],
          ),
        );
      },
    );
  }
}
