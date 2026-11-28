import 'dart:async';
import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import 'package:gatuno/l10n/app_localizations.dart';
import '../../../../core/layout/window_size_class.dart';
import '../../../../shared/components/organisms/app_side_sheet.dart';
import '../../../../shared/components/organisms/app_top_bar.dart';
import '../../../../shared/utils/bottom_sheet_utils.dart';
import '../../domain/entities/book_page_options.dart';
import '../../../../shared/components/organisms/tab_root_profile_action.dart';
import '../../books_launch_intent.dart';
import '../components/atoms/books_filter_action.dart';
import '../components/molecules/books_search_field.dart';
import '../components/molecules/books_sort_action.dart';
import '../components/organisms/books_content.dart';
import '../components/organisms/books_filter_sheet.dart';
import '../view_models/books_view_model.dart';

class BooksPage extends StatefulWidget {
  /// A request from another screen (Home's search and "view all" links).
  /// Applied once per [BooksLaunchIntent.nonce], also when this page was
  /// already open.
  final BooksLaunchIntent? intent;

  const BooksPage({super.key, this.intent});

  @override
  State<BooksPage> createState() => _BooksPageState();
}

class _BooksPageState extends State<BooksPage> {
  final TextEditingController _searchController = TextEditingController();
  final FocusNode _searchFocus = FocusNode();
  int? _appliedNonce;
  late final BooksViewModel _viewModel;
  late StreamSubscription<BooksState> _subscription;

  /// The unapplied filter selections while the filters are open, else null.
  /// Held here, not in a sheet, so a rotation across the expanded breakpoint
  /// can swap the bottom sheet for the side sheet and keep them.
  final ValueNotifier<BookPageOptions?> _draft = ValueNotifier(null);
  bool _bottomSheetOpen = false;

  /// What had focus when the filters opened; the side sheet is an overlay,
  /// not a route, so nothing hands focus back when it closes.
  FocusNode? _focusBeforeFilters;
  WindowSizeClass? _sizeClass;

  @override
  void initState() {
    super.initState();
    _viewModel = context.read<BooksViewModel>();
    _subscription = _viewModel.stateStream.listen(_onStateChanged);

    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (_viewModel.bookList == null) {
        _viewModel.fetchBooks();
      }
    });
    _applyIntent();
  }

  @override
  void didUpdateWidget(BooksPage oldWidget) {
    super.didUpdateWidget(oldWidget);
    _applyIntent();
  }

  void _applyIntent() {
    final intent = widget.intent;
    if (intent == null || intent.nonce == _appliedNonce) return;
    _appliedNonce = intent.nonce;
    if (intent.hasSort) {
      _viewModel.setSort(intent.orderBy!, intent.order!);
    }
    if (intent.focusSearch) {
      // After layout, so the revealed bar and the field exist.
      WidgetsBinding.instance.addPostFrameCallback((_) => _focusSearch());
    }
  }

  void _focusSearch() {
    if (!mounted) return;
    final controller = PrimaryScrollController.maybeOf(context);
    if (controller != null && controller.hasClients) {
      // The floating bar comes back when the list is at the top.
      controller.jumpTo(0);
    }
    // The bar is laid out again on the next frame; ask for one, since a
    // post-frame callback alone does not schedule it.
    WidgetsBinding.instance
      ..addPostFrameCallback((_) {
        if (mounted) _searchFocus.requestFocus();
      })
      ..scheduleFrame();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final sizeClass = context.windowSizeClass;
    final changed = _sizeClass != null && _sizeClass != sizeClass;
    _sizeClass = sizeClass;
    if (!changed || _draft.value == null) return;
    if (sizeClass == WindowSizeClass.expanded) {
      // The side sheet takes over from the bottom sheet.
      if (_bottomSheetOpen) {
        _bottomSheetOpen = false;
        // Not while building: this runs when the window size changes.
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (mounted) Navigator.of(context).pop();
        });
      }
    } else {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted && _draft.value != null && !_bottomSheetOpen) {
          _showBottomSheet();
        }
      });
    }
  }

  void _openFilters() {
    _focusBeforeFilters = FocusManager.instance.primaryFocus;
    _draft.value = _viewModel.options;
    if (context.windowSizeClass == WindowSizeClass.expanded) {
      setState(() {});
    } else {
      _showBottomSheet();
    }
  }

  void _closeFilters() {
    if (_bottomSheetOpen) {
      _bottomSheetOpen = false;
      Navigator.of(context).pop();
    }
    _draft.value = null;
    if (mounted) setState(() {});
    final previous = _focusBeforeFilters;
    _focusBeforeFilters = null;
    if (previous != null) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted && previous.context != null) previous.requestFocus();
      });
    }
  }

  void _applyFilters() {
    final o = _draft.value;
    if (o != null) {
      _viewModel.updateFilters(
        publication: o.publication?.value,
        publicationOperator: o.publicationOperator,
        type: o.type,
        tags: o.tags,
        tagsLogic: o.tagsLogic,
        excludeTags: o.excludeTags,
        excludeTagsLogic: o.excludeTagsLogic,
        authors: o.authors,
        authorsLogic: o.authorsLogic,
        sensitiveContent: o.sensitiveContent,
      );
    }
    _closeFilters();
  }

  void _clearFilters() {
    _viewModel.clearFilters();
    _closeFilters();
  }

  Widget _filterSheet({required bool side}) {
    return ValueListenableBuilder<BookPageOptions?>(
      valueListenable: _draft,
      builder: (context, options, _) {
        if (options == null) return const SizedBox.shrink();
        return BooksFilterSheet(
          options: options,
          onChanged: (value) => _draft.value = value,
          onApply: _applyFilters,
          onClear: _clearFilters,
          loadTags: _viewModel.loadTagOptions,
          loadAuthors: _viewModel.loadAuthorOptions,
          isOffline: _viewModel.isOffline,
          fillHeight: side,
        );
      },
    );
  }

  void _showBottomSheet() {
    _bottomSheetOpen = true;
    showAppModalBottomSheet<void>(
      context: context,
      builder: (_) => _filterSheet(side: false),
    ).whenComplete(() {
      // Dismissed by a drag or the scrim: drop the draft. A swap to the side
      // sheet or a close from the buttons clears the flag first.
      if (!_bottomSheetOpen) return;
      _bottomSheetOpen = false;
      _draft.value = null;
    });
  }

  @override
  void dispose() {
    _draft.dispose();
    _subscription.cancel();
    _searchController.dispose();
    _searchFocus.dispose();
    super.dispose();
  }

  void _onStateChanged(BooksState state) {
    if (state.error != null && mounted) {
      if (state.bookList != null && state.bookList!.data.isNotEmpty) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text(state.error!),
            backgroundColor: Theme.of(context).colorScheme.error,
          ),
        );
        _viewModel.clearError();
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context)!;
    return StreamBuilder<BooksState>(
      stream: _viewModel.stateStream,
      initialData: _viewModel.state,
      // Rebuilds the body on every state change; BooksContent reads the
      // view model directly.
      builder: (context, snapshot) {
        final content = BooksContent(
          viewModel: _viewModel,
          topBar: AppTopBar(
            title: l10n.booksTitle,
            searchField: BooksSearchField(
              controller: _searchController,
              focusNode: _searchFocus,
              onChanged: (value) => _viewModel.setSearch(value),
            ),
            actions: [
              BooksSortAction(
                onSortChanged: (orderBy, order) =>
                    _viewModel.setSort(orderBy, order),
              ),
              BooksFilterAction(onPressed: _openFilters),
              const TabRootProfileAction(),
            ],
          ),
        );
        final side =
            _draft.value != null &&
            context.windowSizeClass == WindowSizeClass.expanded;
        // One Stack either way, so opening the side sheet does not rebuild
        // the list under it (and lose its scroll position).
        return Stack(
          children: [
            // The page under a modal sheet is out of reach of screen readers.
            ExcludeSemantics(excluding: side, child: content),
            if (side)
              Positioned.fill(
                child: AppSideSheet(
                  semanticLabel: l10n.booksFilterTitle,
                  onDismiss: _closeFilters,
                  child: Padding(
                    padding: const EdgeInsets.only(top: 8),
                    child: _filterSheet(side: true),
                  ),
                ),
              ),
          ],
        );
      },
    );
  }
}
