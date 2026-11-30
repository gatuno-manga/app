import 'package:flutter/material.dart';
import 'package:gatuno/l10n/app_localizations.dart';

import '../../../../../shared/components/atoms/app_outlined_button.dart';

/// Footer of the list when loading the next page failed (Figma #228).
class BooksLoadMoreError extends StatelessWidget {
  final VoidCallback onRetry;

  const BooksLoadMoreError({super.key, required this.onRetry});

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context)!;

    return Padding(
      padding: const EdgeInsets.all(16),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        spacing: 12,
        children: [
          Semantics(
            liveRegion: true,
            child: Text(
              l10n.booksLoadMoreError,
              textAlign: TextAlign.center,
              style: Theme.of(context).textTheme.bodyMedium,
            ),
          ),
          AppOutlinedButton(text: l10n.booksFilterRetry, onPressed: onRetry),
        ],
      ),
    );
  }
}
