import 'package:flutter/material.dart';
import 'package:gatuno/l10n/app_localizations.dart';

import '../../../../../shared/icons/icons.dart';

/// An applied filter value with a remove button (Figma `Filtro/Ativo`).
class BooksFilterChip extends StatelessWidget {
  final String label;
  final VoidCallback onRemove;

  const BooksFilterChip({
    super.key,
    required this.label,
    required this.onRemove,
  });

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context)!;

    return InputChip(
      label: Text(label),
      deleteIcon: const Icon(AppIcons.close, size: 16),
      deleteButtonTooltipMessage: l10n.booksFilterRemove(label),
      onDeleted: onRemove,
    );
  }
}
