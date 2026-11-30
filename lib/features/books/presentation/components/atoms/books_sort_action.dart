import 'package:flutter/material.dart';
import 'package:gatuno/l10n/app_localizations.dart';

import '../../../../../shared/components/atoms/app_icon_button.dart';
import '../../../../../shared/icons/icons.dart';

/// Opens the sort sheet.
class BooksSortAction extends StatelessWidget {
  final VoidCallback onPressed;

  const BooksSortAction({super.key, required this.onPressed});

  @override
  Widget build(BuildContext context) {
    return AppIconButton(
      icon: AppIcons.sort,
      tooltip: AppLocalizations.of(context)!.booksSortTitle,
      onPressed: onPressed,
    );
  }
}
