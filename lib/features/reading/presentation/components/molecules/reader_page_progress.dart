import 'package:flutter/material.dart';

import '../../../domain/entities/reading_chapter.dart';
import '../../view_models/reading_view_model.dart';
import 'package:provider/provider.dart';
import '../atoms/reader_progress_bar.dart';

/// Where [pageIndex] (0-based) sits in a chapter of [total] pages.
double pageFraction(int pageIndex, int total) => (pageIndex + 1) / total;

/// [pageFraction] as a whole percent, rounded down.
int pagePercent(int pageIndex, int total) => (pageIndex + 1) * 100 ~/ total;

/// The reading progress line for [chapter], following the current page. It
/// listens to the view model itself so only the line rebuilds on a page
/// change. Draws nothing for a chapter without pages.
class ReaderPageProgress extends StatelessWidget {
  final ReadingChapter chapter;

  const ReaderPageProgress({super.key, required this.chapter});

  @override
  Widget build(BuildContext context) {
    final total = chapter.pages.length;
    if (total == 0) return const SizedBox.shrink();
    final viewModel = context.read<ReadingViewModel>();
    return StreamBuilder<ReadingState>(
      stream: viewModel.stateStream,
      initialData: viewModel.state,
      builder: (context, snapshot) => ReaderProgressBar(
        value: pageFraction(snapshot.data!.currentPageIndex, total),
      ),
    );
  }
}
