import 'package:flutter/material.dart';
import 'package:gatuno/core/layout/window_size_class.dart';
import 'package:gatuno/core/theme/theme.dart';

import '../../../../../shared/components/organisms/app_top_bar.dart';
import '../molecules/book_details_panel.dart';

/// Lays out the book detail by window size class (DESIGN.md, "Window size
/// classes and tablets"): one column on compact; on medium the same column
/// with the cover beside the info in a card; on expanded two panes that scroll
/// on their own, the cover and metadata at the start and the chapters at the
/// end.
class BookDetailsTemplate extends StatelessWidget {
  /// Width of the metadata pane on expanded (Figma `painel · capa e
  /// metadados`).
  static const double sidePaneWidth = 384;

  /// The first sliver: the pinned transparent top bar, or the selection bar.
  final Widget topBar;
  final Widget cover;

  /// Title, authors and counts.
  final Widget header;
  final Widget actionButtons;
  final Widget tags;
  final Widget description;

  /// The download summary, between the description and the chapters.
  final Widget? downloadSummary;

  /// Controls above the chapter list (the Select button).
  final Widget? chapterControls;
  final Widget chapterList;

  /// Builds the blurred cover that draws under the status bar on compact and
  /// medium, given its height (from the top of the window to the bottom of
  /// the cover). Null when there is no hero: a book without a cover, or the
  /// selection bar in place of the top bar. The hero scrolls away with the
  /// content.
  final Widget Function(double height)? heroBuilder;

  /// Height of the cover in [cover], which sizes the hero.
  final double coverHeight;

  /// A bar fixed to the bottom (selection actions).
  final Widget? bottomBar;

  /// Scrolls the whole page, or the chapters on expanded.
  final ScrollController? scrollController;

  /// Scrolls the metadata pane on expanded.
  final ScrollController? infoScrollController;

  /// Marks where the chapters section starts, so the page can carry the
  /// scroll position over when a rotation changes the layout.
  final GlobalKey? chaptersAnchorKey;

  const BookDetailsTemplate({
    super.key,
    required this.topBar,
    required this.cover,
    required this.header,
    required this.actionButtons,
    required this.tags,
    required this.description,
    this.downloadSummary,
    this.chapterControls,
    required this.chapterList,
    this.heroBuilder,
    required this.coverHeight,
    this.bottomBar,
    this.scrollController,
    this.infoScrollController,
    this.chaptersAnchorKey,
  });

  @override
  Widget build(BuildContext context) {
    final gatunoColors = Theme.of(context).extension<GatunoColors>();
    final sizeClass = context.windowSizeClass;

    if (sizeClass == WindowSizeClass.expanded) {
      return Scaffold(
        body: Container(
          decoration: BoxDecoration(gradient: gatunoColors?.degrader),
          child: _expanded(context),
        ),
      );
    }

    return Scaffold(
      // The selection bar floats over the list, which pads its end for it.
      extendBody: true,
      bottomNavigationBar: bottomBar,
      body: Container(
        decoration: BoxDecoration(gradient: gatunoColors?.degrader),
        child: sizeClass == WindowSizeClass.medium
            ? _medium(context)
            : _compact(context),
      ),
    );
  }

  /// Paints the hero built by [heroBuilder] from the top of the window,
  /// behind [child]: the content starts below the pinned bar, so the hero is
  /// lifted by the bar's height (the status bar inset plus its row).
  ///
  /// [above] is the space between the bar and this child; [gap] is the space
  /// between the top of the content and the cover.
  Widget _withHero(
    BuildContext context,
    Widget child, {
    required double above,
    required double gap,
  }) {
    final heroBuilder = this.heroBuilder;
    if (heroBuilder == null) return child;
    final barHeight = MediaQuery.paddingOf(context).top + AppTopBar.rowHeight;
    return Stack(
      clipBehavior: Clip.none,
      children: [
        Positioned(
          top: -(barHeight + above),
          left: 0,
          right: 0,
          child: heroBuilder(barHeight + above + gap + coverHeight),
        ),
        child,
      ],
    );
  }

  /// The summary and the Select button, anchored for the scroll carry-over.
  Widget _chaptersHeader() {
    final downloadSummary = this.downloadSummary;
    final chapterControls = this.chapterControls;
    return Column(
      key: chaptersAnchorKey,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (downloadSummary != null) ...[
          downloadSummary,
          const SizedBox(height: 16),
        ],
        if (chapterControls != null)
          Align(
            alignment: AlignmentDirectional.centerStart,
            child: chapterControls,
          ),
      ],
    );
  }

  Widget _compact(BuildContext context) {
    return CustomScrollView(
      controller: scrollController,
      slivers: [
        topBar,
        SliverToBoxAdapter(
          child: _withHero(
            context,
            above: 0,
            gap: 16,
            Padding(
              padding: const EdgeInsets.fromLTRB(24, 16, 24, 0),
              child: Column(
                children: [
                  Center(child: cover),
                  const SizedBox(height: 32),
                  header,
                  const SizedBox(height: 24),
                  actionButtons,
                  const SizedBox(height: 24),
                  tags,
                  const SizedBox(height: 24),
                  description,
                  const SizedBox(height: 32),
                  _chaptersHeader(),
                ],
              ),
            ),
          ),
        ),
        chapterList,
      ],
    );
  }

  Widget _medium(BuildContext context) {
    return CustomScrollView(
      controller: scrollController,
      slivers: [
        topBar,
        SliverPadding(
          padding: const EdgeInsets.fromLTRB(24, 8, 24, 0),
          sliver: SliverToBoxAdapter(
            child: _withHero(
              context,
              above: 8,
              gap: 0,
              Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  BookDetailsPanel(
                    horizontal: true,
                    cover: cover,
                    info: _info(),
                  ),
                  const SizedBox(height: 20),
                  tags,
                  const SizedBox(height: 20),
                  description,
                  const SizedBox(height: 24),
                  _chaptersHeader(),
                ],
              ),
            ),
          ),
        ),
        SliverPadding(
          padding: const EdgeInsets.symmetric(horizontal: 24),
          sliver: chapterList,
        ),
      ],
    );
  }

  Widget _expanded(BuildContext context) {
    return Column(
      children: [
        // The bar is a sliver; this shrink-wrapped view gives it a row.
        CustomScrollView(
          shrinkWrap: true,
          physics: const NeverScrollableScrollPhysics(),
          slivers: [topBar],
        ),
        Expanded(
          child: Padding(
            padding: const EdgeInsets.fromLTRB(24, 8, 24, 0),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                SizedBox(
                  width: sidePaneWidth,
                  child: SingleChildScrollView(
                    controller: infoScrollController,
                    padding: EdgeInsets.only(
                      bottom: 24 + MediaQuery.paddingOf(context).bottom,
                    ),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        BookDetailsPanel(
                          horizontal: false,
                          cover: cover,
                          info: _info(),
                        ),
                        const SizedBox(height: 16),
                        tags,
                        const SizedBox(height: 16),
                        description,
                      ],
                    ),
                  ),
                ),
                const SizedBox(width: 24),
                Expanded(
                  child: Column(
                    children: [
                      Expanded(
                        child: CustomScrollView(
                          controller: scrollController,
                          slivers: [
                            SliverToBoxAdapter(child: _chaptersHeader()),
                            chapterList,
                          ],
                        ),
                      ),
                      ?bottomBar,
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }

  Widget _info() => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [header, const SizedBox(height: 16), actionButtons],
  );
}
