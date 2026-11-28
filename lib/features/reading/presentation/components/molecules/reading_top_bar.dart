import 'package:flutter/material.dart';
import 'package:go_router/go_router.dart';
import '../../../../../core/theme/app_typography.dart';
import '../../../../../l10n/app_localizations.dart';
import '../../../../../shared/components/atoms/app_icon_button.dart';
import '../atoms/reader_progress_bar.dart';
import '../atoms/reader_settings_button.dart';
import '../../../domain/entities/reading_chapter.dart';

class ReadingTopBar extends StatelessWidget {
  final ReadingChapter chapter;
  final double topPadding;

  /// Shows the settings action when set (readers with settings only).
  final VoidCallback? onSettingsPressed;

  /// Reading progress from 0 to 1; null hides the progress line.
  final double? progress;

  const ReadingTopBar({
    super.key,
    this.progress,
    required this.chapter,
    required this.topPadding,
    this.onSettingsPressed,
  });

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final onSettingsPressed = this.onSettingsPressed;
    final progress = this.progress;
    return Container(
      color: theme.colorScheme.surface.withValues(alpha: 0.9),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          Padding(
            padding: EdgeInsets.only(
              top: topPadding,
              left: 8,
              right: 8,
              bottom: 8,
            ),
            child: Row(
              children: [
                AppIconButton(
                  icon: Icons.arrow_back,
                  color: theme.colorScheme.onSurface,
                  tooltip: AppLocalizations.of(context)!.errorBack,
                  onPressed: () {
                    if (context.canPop()) {
                      context.pop();
                    } else {
                      context.go('/home');
                    }
                  },
                ),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        chapter.bookTitle.value,
                        style: theme.textTheme.titleSmall?.copyWith(
                          color: theme.colorScheme.onSurface,
                          fontFamily: AppTypography.literata,
                        ),
                        overflow: TextOverflow.ellipsis,
                      ),
                      Text(
                        chapter.title?.value ??
                            'Chapter ${chapter.index.value}',
                        style: theme.textTheme.labelSmall?.copyWith(
                          color: theme.colorScheme.onSurface.withValues(
                            alpha: 0.7,
                          ),
                        ),
                        overflow: TextOverflow.ellipsis,
                      ),
                    ],
                  ),
                ),
                if (onSettingsPressed != null)
                  ReaderSettingsButton(onPressed: onSettingsPressed),
              ],
            ),
          ),
          if (progress != null) ReaderProgressBar(value: progress),
        ],
      ),
    );
  }
}
