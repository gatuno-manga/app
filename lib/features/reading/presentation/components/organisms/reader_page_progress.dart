import 'package:flutter/material.dart';
import 'package:provider/provider.dart';

import '../../../domain/entities/reading_chapter.dart';
import '../../view_models/page_progress.dart';
import '../../view_models/reading_view_model.dart';
import '../atoms/reader_progress_bar.dart';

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
