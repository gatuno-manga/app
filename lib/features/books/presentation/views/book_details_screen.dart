import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:go_router/go_router.dart';
import 'package:provider/provider.dart';
import 'package:gatuno/l10n/app_localizations.dart';
import '../../../../core/layout/window_size_class.dart';
import '../../../../shared/components/atoms/app_text_button.dart';
import '../../../downloads/domain/entities/download_state.dart';
import '../../domain/entities/book.dart';
import '../../domain/entities/chapter.dart';
import '../components/molecules/book_downloads_summary.dart';
import '../components/molecules/chapter_selection_actions.dart';
import '../components/molecules/chapter_selection_bar.dart';
import '../components/organisms/book_details_content.dart';
import '../components/organisms/book_details_error.dart';
import '../components/organisms/book_details_loading.dart';
import '../view_models/book_details_view_model.dart';
import '../view_models/book_downloads_view_model.dart';
import 'book_downloads_flows.dart';

class BookDetailsPage extends StatefulWidget {
  const BookDetailsPage({super.key});

  @override
  State<BookDetailsPage> createState() => _BookDetailsPageState();
}

class _BookDetailsPageState extends State<BookDetailsPage> {
  late final BookDetailsViewModel _viewModel;
  late final BookDownloadsViewModel _downloads;
  late final BookDownloadsFlows _flows;
  late final StreamSubscription<BookDownloadsNotice?> _notices;
  final ScrollController _scrollController = ScrollController();
  final ScrollController _infoScrollController = ScrollController();
  final GlobalKey _chaptersAnchorKey = GlobalKey();

  /// The layout of the last build, to notice a rotation that swaps the panes.
  bool? _wasExpanded;

  @override
  void initState() {
    super.initState();
    _viewModel = context.read<BookDetailsViewModel>();
    _downloads = context.read<BookDownloadsViewModel>();
    _flows = BookDownloadsFlows(_downloads);
    _notices = _downloads.stateStream
        .map((s) => s.notice)
        .distinct()
        .listen(_showNotice);
    _scrollController.addListener(_onScroll);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      _viewModel.fetchBookDetails();
    });
  }

  @override
  void dispose() {
    unawaited(_notices.cancel());
    _scrollController.removeListener(_onScroll);
    _scrollController.dispose();
    _infoScrollController.dispose();
    super.dispose();
  }

  void _onScroll() {
    if (_scrollController.position.pixels >=
        _scrollController.position.maxScrollExtent - 200) {
      _viewModel.loadMoreChapters();
    }
  }

  /// Where the chapters section starts in the scroll view, or null when it is
  /// not on screen.
  double? _chaptersAnchorOffset() {
    final box = _chaptersAnchorKey.currentContext?.findRenderObject();
    if (box == null || !box.attached || !_scrollController.hasClients) {
      return null;
    }
    return RenderAbstractViewport.maybeOf(
      box,
    )?.getOffsetToReveal(box, 0).offset;
  }

  /// Keeps the chapters where the person was reading them when a rotation
  /// moves them between one column and the side pane: the offset inside the
  /// chapter list carries over, not the raw pixels.
  void _carryScrollOver(bool expanded) {
    final previous = _wasExpanded;
    _wasExpanded = expanded;
    if (previous == null || previous == expanded) return;
    final anchor = _chaptersAnchorOffset();
    if (anchor == null) return;
    final inChapters = (_scrollController.offset - anchor).clamp(
      0.0,
      double.infinity,
    );
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !_scrollController.hasClients) return;
      final next = expanded ? 0.0 : (_chaptersAnchorOffset() ?? 0.0);
      final position = _scrollController.position;
      _scrollController.jumpTo(
        (next + inChapters).clamp(0.0, position.maxScrollExtent),
      );
    });
  }

  void _showNotice(BookDownloadsNotice? notice) {
    if (notice == null || !mounted) return;
    final l10n = AppLocalizations.of(context)!;
    final router = GoRouter.of(context);
    ScaffoldMessenger.of(context)
      ..hideCurrentSnackBar()
      ..showSnackBar(switch (notice) {
        BookDownloadsNotice.signInRequired => SnackBar(
          content: Text(l10n.booksDownloadSignInRequired),
          action: SnackBarAction(
            label: l10n.booksDownloadSignIn,
            onPressed: () => router.push('/auth/signin'),
          ),
        ),
        BookDownloadsNotice.actionFailed => SnackBar(
          content: Text(l10n.booksDownloadActionFailed),
        ),
      });
    _downloads.clearNotice();
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context)!;

    return StreamBuilder<BookDetailsState>(
      stream: _viewModel.stateStream,
      initialData: _viewModel.state,
      builder: (context, snapshot) {
        final state = snapshot.data!;

        if (state.isLoading && state.book == null) {
          return const BookDetailsLoading();
        }

        if (state.error != null && state.book == null) {
          return BookDetailsError(
            error: state.error!,
            onRetry: _viewModel.fetchBookDetails,
          );
        }

        final book = state.book;
        if (book == null) {
          return BookDetailsError(
            error: l10n.booksNoBooksFound,
            onRetry: _viewModel.fetchBookDetails,
          );
        }

        return StreamBuilder<BookDownloadsState>(
          stream: _downloads.stateStream,
          initialData: _downloads.state,
          builder: (context, snapshot) =>
              _buildContent(context, book, snapshot.data!),
        );
      },
    );
  }

  Widget _buildContent(
    BuildContext context,
    Book book,
    BookDownloadsState downloads,
  ) {
    final l10n = AppLocalizations.of(context)!;
    // Only chapters the server has ready can be picked and downloaded.
    final selectable = [
      for (final c in _viewModel.chapterList?.data ?? const <Chapter>[])
        if (c.isReadable) c.id,
    ];
    final selecting = downloads.selecting;
    _carryScrollOver(context.windowSizeClass == WindowSizeClass.expanded);

    // Back leaves selection mode before it leaves the page.
    return PopScope(
      canPop: !selecting,
      onPopInvokedWithResult: (didPop, _) {
        if (!didPop) _downloads.clearSelection();
      },
      child: BookDetailsContent(
        viewModel: _viewModel,
        book: book,
        scrollController: _scrollController,
        infoScrollController: _infoScrollController,
        chaptersAnchorKey: _chaptersAnchorKey,
        onMenuPressed: () => _flows.openBookOptions(context),
        selectionBar: selecting
            ? ChapterSelectionBar(
                countLabel: l10n.booksSelectionCount(
                  downloads.selection.length,
                ),
                closeTooltip: l10n.booksSelectionClose,
                selectLoadedTooltip: l10n.booksSelectionSelectLoaded,
                onClose: _downloads.clearSelection,
                onSelectLoaded: selectable.every(downloads.selection.contains)
                    ? null
                    : () => _downloads.selectAll(selectable),
              )
            : null,
        downloadSummary: _summary(context, book, downloads),
        // Hidden while selecting but keeping its room, so the list does
        // not move when the mode toggles.
        chapterControls: selectable.isEmpty
            ? null
            : Visibility(
                visible: !selecting,
                maintainSize: true,
                maintainAnimation: true,
                maintainState: true,
                child: AppTextButton(
                  text: l10n.booksSelect,
                  icon: Icons.check_circle_outline,
                  onPressed: _downloads.startSelection,
                ),
              ),
        bottomBar: selecting ? _selectionActions(context, downloads) : null,
        chapterDownloads: ChapterListDownloads(
          displayOf: (chapter) => ChapterDownloadDisplay(
            status: downloads.statusOf(chapter.id),
            progress: downloads.chapter(chapter.id)?.progress ?? 0,
          ),
          selecting: selecting,
          isSelected: (chapter) => downloads.selection.contains(chapter.id),
          onToggleSelected: (chapter) => _downloads.toggleSelection(chapter.id),
          onLongPress: (chapter) => _downloads.startSelection(chapter.id),
          onIndicatorTap: (chapter) => _flows.tapIndicator(context, chapter),
        ),
      ),
    );
  }

  /// The summary strip, or null when the book has no downloads.
  BookDownloadsSummary? _summary(
    BuildContext context,
    Book book,
    BookDownloadsState state,
  ) {
    final phase = state.phase;
    if (phase == null) return null;
    final l10n = AppLocalizations.of(context)!;
    final done = state.count(DownloadState.done);
    final size = BookDownloadsFlows.sizeOf(context, state.download!.bytes);
    final total = book.totalChapters?.value;
    return BookDownloadsSummary(
      countLabel: total == null
          ? l10n.booksDownloadsSummary(done, size)
          : l10n.booksDownloadsSummaryOfTotal(done, total, size),
      statusLabel: switch (phase) {
        BookDownloadPhase.active => l10n.booksDownloadsPhaseActive(
          state.activeCount,
        ),
        BookDownloadPhase.waitingForWifi => l10n.booksDownloadsPhaseWaitingWifi,
        BookDownloadPhase.waitingForConnection =>
          l10n.booksDownloadsPhaseWaitingConnection,
        BookDownloadPhase.paused => l10n.booksDownloadsPhasePaused(
          state.count(DownloadState.paused),
        ),
        BookDownloadPhase.failed => l10n.booksDownloadsPhaseFailed(
          state.count(DownloadState.failed),
        ),
        BookDownloadPhase.done => null,
      },
      statusIsError: phase == BookDownloadPhase.failed,
      actionLabel: switch (state.stripAction) {
        BookDownloadAction.pauseAll => l10n.booksDownloadsPauseAll,
        BookDownloadAction.resumeAll => l10n.booksDownloadsResumeAll,
        BookDownloadAction.retryFailed => l10n.booksDownloadsRetryFailed(
          state.count(DownloadState.failed),
        ),
        null => null,
      },
      onAction: _downloads.runStripAction,
      progress: phase.hasActive ? state.activeProgress : null,
      progressMuted:
          phase == BookDownloadPhase.waitingForConnection ||
          phase == BookDownloadPhase.waitingForWifi,
    );
  }

  ChapterSelectionActions _selectionActions(
    BuildContext context,
    BookDownloadsState state,
  ) {
    final l10n = AppLocalizations.of(context)!;
    final picked = state.selection.isNotEmpty;
    return ChapterSelectionActions(
      actions: [
        SelectionAction(
          icon: Icons.download,
          label: l10n.booksSelectionDownload,
          onPressed: picked ? _downloads.downloadSelection : null,
        ),
        SelectionAction(
          icon: Icons.delete_outline,
          label: l10n.booksSelectionDelete,
          danger: true,
          onPressed: state.selectionHasDownload
              ? () => _flows.deleteSelection(context)
              : null,
        ),
        if (state.selectionHas({DownloadState.queued, DownloadState.running}))
          SelectionAction(
            icon: Icons.pause,
            label: l10n.booksSelectionPause,
            onPressed: _downloads.pauseSelection,
          ),
        if (state.selectionHas({DownloadState.paused}))
          SelectionAction(
            icon: Icons.play_arrow,
            label: l10n.booksSelectionResume,
            onPressed: _downloads.resumeSelection,
          ),
        if (state.selectionHas({DownloadState.failed}))
          SelectionAction(
            icon: Icons.refresh,
            label: l10n.booksSelectionRetry,
            onPressed: _downloads.retrySelection,
          ),
      ],
    );
  }
}
