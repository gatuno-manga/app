import 'package:flutter/material.dart';
import 'package:gatuno/l10n/app_localizations.dart';

import '../../../../../shared/components/atoms/app_fill_sliver.dart';
import '../../../../../shared/components/atoms/app_load_more_footer.dart';
import '../../../../../shared/components/molecules/app_offline_empty_view.dart';
import '../../../../../shared/utils/load_more_listener.dart';
import '../../../../../shared/components/templates/app_top_bar_scaffold.dart';
import '../../../domain/entities/book_page_options.dart';
import '../../models/books_active_filter.dart';
import '../../view_models/books_view_model.dart';
import '../atoms/books_list_note.dart';
import '../molecules/books_controls_row.dart';
import '../molecules/books_load_more_error.dart';
import '../molecules/books_offline_notice.dart';
import 'books_collection.dart';
import 'books_view_options_sheet.dart';
import 'books_active_filters_bar.dart';
import 'books_sort_sheet.dart';

/// Livros: the top bar over the controls row and the book list, with pull to
/// refresh and infinite loading around the list. The placeholders (loading,
/// error, offline miss, no books) fill the screen and do not pull.
class BooksContent extends StatelessWidget {
  final BooksViewModel viewModel;
  final Widget topBar;
  final VoidCallback onOpenFilters;

  const BooksContent({
    super.key,
    required this.viewModel,
    required this.topBar,
    required this.onOpenFilters,
  });

  bool get _hasBooks => viewModel.bookList?.data.isNotEmpty ?? false;

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context)!;
    final header = [
      SliverToBoxAdapter(
        child: BooksControlsRow(
          activeFilterCount: BooksActiveFilter.of(viewModel.options).length,
          onSort: () => BooksSortSheet.show(
            context,
            selected: SortOption(
              viewModel.options.orderBy,
              viewModel.options.order,
            ),
            onSelected: (o) => viewModel.setSort(o.orderBy, o.order),
          ),
          onViewOptions: () => BooksViewOptionsSheet.show(context, viewModel),
          onFilters: onOpenFilters,
        ),
      ),
      SliverToBoxAdapter(
        child: BooksActiveFiltersBar(
          options: viewModel.options,
          onRemove: viewModel.removeFilter,
          loadTags: viewModel.loadTagOptions,
          loadAuthors: viewModel.loadAuthorOptions,
        ),
      ),
      if (viewModel.isCacheList)
        const SliverToBoxAdapter(child: BooksOfflineNotice()),
    ];

    final placeholder = _placeholder(l10n);
    if (placeholder != null) {
      return AppTopBarScaffold(
        topBar: topBar,
        slivers: [
          ...header,
          AppFillSliver(child: placeholder),
        ],
      );
    }

    return AppTopBarScaffold(
      topBar: topBar,
      slivers: [
        ...header,
        BooksCollection(
          books: viewModel.bookList!.data,
          preferences: viewModel.preferences,
          footer: _footer(l10n),
        ),
      ],
      wrap: (scrollView) => LoadMoreListener(
        enabled:
            viewModel.hasMore &&
            !viewModel.isLoading &&
            !viewModel.loadMoreFailed &&
            !viewModel.isPagingPaused,
        onLoadMore: viewModel.loadMore,
        child: RefreshIndicator(
          onRefresh: viewModel.refresh,
          child: scrollView,
        ),
      ),
    );
  }

  /// What fills the screen instead of the list, or null when there are books.
  Widget? _placeholder(AppLocalizations l10n) {
    if (_hasBooks) return null;
    if (viewModel.isOfflineMiss) {
      return AppOfflineEmptyView(
        onRetry: viewModel.refresh,
        isRetrying: viewModel.isRefreshing || viewModel.isLoading,
      );
    }
    if (viewModel.isLoading) {
      return const Center(child: CircularProgressIndicator());
    }
    if (viewModel.error != null) {
      return Center(child: Text(viewModel.error!));
    }
    return BooksListNote(
      message: viewModel.isCacheList
          ? l10n.booksOfflineNoMatch
          : l10n.booksNoBooksFound,
    );
  }

  /// Pull to refresh has no accessibility action, so the note offers the
  /// refresh itself to screen readers. Reached by scrolling, so it is read
  /// in order; announcing it again each time it is rebuilt would only repeat
  /// the shell's banner.
  Widget _pausedNote(AppLocalizations l10n) {
    return BooksListNote(
      message: l10n.booksOfflinePagingPaused,
      announce: false,
      onAction: viewModel.refresh,
      actionHint: l10n.booksOfflineRefreshAction,
    );
  }

  Widget? _footer(AppLocalizations l10n) {
    if (viewModel.isLoadingMore) return const AppLoadMoreFooter();
    // Not auto-retried on scroll: the user retries, or it would loop offline.
    if (viewModel.loadMoreFailed) {
      return BooksLoadMoreError(onRetry: viewModel.loadMore);
    }
    if (viewModel.isPagingPaused) return _pausedNote(l10n);
    if (viewModel.isCacheList && !viewModel.hasMore) {
      return BooksListNote(message: l10n.booksOfflineEndOfList);
    }
    return null;
  }
}
