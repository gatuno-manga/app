import 'package:flutter/material.dart';
import 'package:gatuno/l10n/app_localizations.dart';

import '../../../../../shared/components/atoms/app_icon_button.dart';
import '../../../../../shared/icons/icons.dart';

/// Opens the filters. Filled, with the number of applied filters in a badge,
/// while any apply.
class BooksFilterAction extends StatelessWidget {
  final VoidCallback onPressed;
  final int activeCount;

  const BooksFilterAction({
    super.key,
    required this.onPressed,
    this.activeCount = 0,
  });

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context)!;

    return Badge(
      isLabelVisible: activeCount > 0,
      label: Text('$activeCount'),
      child: AppIconButton(
        icon: AppIcons.filter,
        tooltip: l10n.booksFilterTitle,
        filled: activeCount > 0,
        onPressed: onPressed,
      ),
    );
  }
}
