import 'package:flutter/material.dart';
import 'package:go_router/go_router.dart';
import 'package:gatuno/l10n/app_localizations.dart';

import '../../../../../core/layout/window_size_class.dart';
import '../../../../../shared/components/organisms/app_top_bar.dart';
import '../../../domain/entities/book.dart';
import '../../models/download_display.dart';
import '../../view_models/book_details_view_model.dart';
import '../atoms/book_cover_hero.dart';
import '../atoms/book_cover_large.dart';
import '../molecules/book_action_buttons.dart';
import '../molecules/book_details_header.dart';
import '../molecules/book_tags_list.dart';
import '../molecules/book_description.dart';
import '../templates/book_details_template.dart';
import 'chapter_list.dart';

class BookDetailsContent extends StatelessWidget {
  final BookDetailsViewModel viewModel;
  final Book book;
  final ScrollController scrollController;

  /// Scrolls the metadata pane on expanded.
  final ScrollController? infoScrollController;

  /// Marks the start of the chapters section (see [BookDetailsTemplate]).
  final GlobalKey? chaptersAnchorKey;

  /// Replaces the back button while selection mode is on.
  final PreferredSizeWidget? selectionBar;

  /// The download summary, between the description and the chapters.
  final Widget? downloadSummary;

  /// Controls above the chapter list (the Select button).
  final Widget? chapterControls;

  /// Fixed to the bottom (the selection actions).
  final Widget? bottomBar;

  /// Download indicators and selection mode of the chapter list.
  final ChapterListDownloads? chapterDownloads;

  /// Opens the book's ⋮ sheet.
  final VoidCallback? onMenuPressed;

  const BookDetailsContent({
    super.key,
    required this.viewModel,
    required this.book,
    required this.scrollController,
    this.infoScrollController,
    this.chaptersAnchorKey,
    this.selectionBar,
    this.downloadSummary,
    this.chapterControls,
    this.bottomBar,
    this.chapterDownloads,
    this.onMenuPressed,
  });

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context)!;
    final sizeClass = context.windowSizeClass;
    final tablet = sizeClass.isMediumUp;
    final coverHeight = tablet ? 240.0 : 360.0;

    return BookDetailsTemplate(
      scrollController: scrollController,
      infoScrollController: infoScrollController,
      chaptersAnchorKey: chaptersAnchorKey,
      coverHeight: coverHeight,
      heroBuilder:
          book.cover == null ||
              selectionBar != null ||
              sizeClass == WindowSizeClass.expanded
          ? null
          : (height) => BookCoverHero(
              coverUrl: book.cover!.value,
              statusBarInset: MediaQuery.paddingOf(context).top,
              height: height,
            ),
      topBar: selectionBar == null
          ? AppTopBar(
              showBack: true,
              transparent: true,
              pinned: true,
              overHero:
                  book.cover != null && sizeClass != WindowSizeClass.expanded,
            )
          : AppPinnedBarSliver(bar: selectionBar!),
      cover: tablet
          ? BookCoverLarge(
              coverUrl: book.cover?.value,
              width: 160,
              height: coverHeight,
            )
          : BookCoverLarge(coverUrl: book.cover?.value, height: coverHeight),
      header: BookDetailsHeader(
        title: book.title.value,
        authors: book.authors,
        totalChapters: book.totalChapters?.value,
        publicationYear: book.publication?.value,
        centered: sizeClass != WindowSizeClass.medium,
      ),
      actionButtons: BookActionButtons(
        hasProgress: viewModel.hasReadingProgress,
        onStartReading: () async {
          final chapterId = viewModel.getResumeChapterId();
          if (chapterId != null) {
            final pageIndex = viewModel.getResumePageIndex();
            if (pageIndex > 0) {
              await context.push('/chapters/$chapterId/page/$pageIndex');
            } else {
              await context.push('/chapters/$chapterId');
            }
            await viewModel.refreshReadStatus();
          }
        },
        onMenuPressed: onMenuPressed,
        menuTooltip: l10n.booksMoreOptions,
      ),
      tags: BookTagsList(
        tags: book.tags,
        alignment: tablet ? WrapAlignment.start : WrapAlignment.center,
      ),
      description: BookDescription(description: book.description?.value),
      downloadSummary: downloadSummary,
      chapterControls: chapterControls,
      chapterList: ChapterList(
        chapters: viewModel.chapterList?.data ?? [],
        isLoading: viewModel.isLoadingChapters,
        hasNextPage: viewModel.chapterList?.hasNextPage ?? false,
        onChapterTap: (chapter) async {
          if (chapter.lastPage.value > 0 && !chapter.completed) {
            await context.push(
              '/chapters/${chapter.id}/page/${chapter.lastPage.value}',
            );
          } else {
            await context.push('/chapters/${chapter.id}');
          }
          await viewModel.refreshReadStatus();
        },
        error: viewModel.chaptersError,
        onRetry: viewModel.fetchChapters,
        downloads: chapterDownloads,
      ),
      bottomBar: bottomBar,
    );
  }
}
