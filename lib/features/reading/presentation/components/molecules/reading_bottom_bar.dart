import 'package:flutter/material.dart';
import 'package:go_router/go_router.dart';
import 'package:provider/provider.dart';
import '../../../../../l10n/app_localizations.dart';
import '../atoms/reader_bar_item.dart';
import '../atoms/reader_page_pill.dart';
import '../../view_models/page_progress.dart';
import '../../../domain/entities/reading_chapter.dart';
import '../../view_models/reading_view_model.dart';

class ReadingBottomBar extends StatelessWidget {
  final ReadingChapter chapter;
  final double bottomPadding;

  /// Shows the settings action when set (readers with settings only).
  final VoidCallback? onSettingsPressed;

  const ReadingBottomBar({
    super.key,
    required this.chapter,
    required this.bottomPadding,
    this.onSettingsPressed,
  });

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context)!;
    final viewModel = context.read<ReadingViewModel>();
    final onSettingsPressed = this.onSettingsPressed;

    return StreamBuilder<ReadingState>(
      stream: viewModel.stateStream,
      initialData: viewModel.state,
      builder: (context, snapshot) {
        final state = snapshot.data!;
        final theme = Theme.of(context);

        // A Material, not a Container: the items' ink needs one, and it
        // must not be hidden by the translucent surface.
        return Material(
          color: theme.colorScheme.surface.withValues(alpha: 0.9),
          child: Padding(
            padding: EdgeInsets.only(
              bottom: bottomPadding + 8,
              left: 16,
              right: 16,
              top: 8,
            ),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (chapter.pages.isNotEmpty)
                  Padding(
                    padding: const EdgeInsets.only(bottom: 8),
                    child: ReaderPagePill(
                      label: l10n.readingPageProgress(
                        state.currentPageIndex + 1,
                        chapter.pages.length,
                        pagePercent(
                          state.currentPageIndex,
                          chapter.pages.length,
                        ),
                      ),
                    ),
                  ),
                Row(
                  children: [
                    Expanded(
                      child: ReaderBarItem(
                        icon: Icons.arrow_back,
                        label: l10n.readingBarPrevious,
                        semanticLabel: state.previousUnavailable
                            ? l10n.readingPreviousChapterNotDownloaded
                            : l10n.readingPreviousChapter,
                        // `!` is safe: hasPrevious/hasNext imply a non-null id.
                        onTap: chapter.hasPrevious && !state.previousUnavailable
                            ? () => context.pushReplacement(
                                '/chapters/${chapter.previous!.value}',
                              )
                            : null,
                      ),
                    ),
                    if (onSettingsPressed != null)
                      Expanded(
                        child: ReaderBarItem(
                          icon: Icons.settings_outlined,
                          label: l10n.readingSettingsAction,
                          onTap: onSettingsPressed,
                        ),
                      ),
                    Expanded(
                      child: ReaderBarItem(
                        icon: Icons.arrow_forward,
                        label: l10n.readingBarNext,
                        highlighted: true,
                        semanticLabel: state.nextUnavailable
                            ? l10n.readingNextChapterNotDownloaded
                            : l10n.readingNextChapter,
                        onTap: chapter.hasNext && !state.nextUnavailable
                            ? () => context.pushReplacement(
                                '/chapters/${chapter.next!.value}',
                              )
                            : null,
                      ),
                    ),
                  ],
                ),
              ],
            ),
          ),
        );
      },
    );
  }
}
