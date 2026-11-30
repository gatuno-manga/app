import 'package:flutter/material.dart';

import '../../../../../shared/components/atoms/app_surface_card.dart';

/// The card that opens the book detail on tablets (Figma `glass-panel` of the
/// #171 frames): the cover and the info (title, authors, counts, actions).
///
/// [horizontal] puts the cover beside the info (medium); otherwise the info
/// sits under the cover (the expanded side pane).
class BookDetailsPanel extends StatelessWidget {
  final Widget cover;
  final Widget info;
  final bool horizontal;

  const BookDetailsPanel({
    super.key,
    required this.cover,
    required this.info,
    required this.horizontal,
  });

  @override
  Widget build(BuildContext context) {
    return SizedBox(
      width: double.infinity,
      child: AppSurfaceCard(
        padding: const EdgeInsets.all(21),
        child: horizontal
            ? Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  cover,
                  const SizedBox(width: 24),
                  Expanded(child: info),
                ],
              )
            : Column(children: [cover, const SizedBox(height: 16), info]),
      ),
    );
  }
}
