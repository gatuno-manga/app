import 'dart:ui';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../../../../../core/theme/semantic_colors.dart';
import '../../../../../core/theme/system_ui.dart';
import 'book_cover.dart';

/// The blurred cover behind the book detail (Figma `903:637`). It is the one
/// hero that draws under the status bar: a scrim darkens its top edge and the
/// status bar icons are light in every theme.
///
/// It fades into the page background at the bottom. Place it so it starts at
/// the top of the window; [height] counts from there.
class BookCoverHero extends StatelessWidget {
  /// The scrim reaches this far below the status bar (DESIGN.md: the inset
  /// plus 8 dp).
  static const double scrimExtra = 8;

  final String? coverUrl;
  final String? blurHash;
  final double height;

  /// Height of the status bar, from `MediaQuery.paddingOf(context).top`.
  final double statusBarInset;

  const BookCoverHero({
    super.key,
    this.coverUrl,
    this.blurHash,
    required this.height,
    required this.statusBarInset,
  });

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final background = theme.scaffoldBackgroundColor;
    return ExcludeSemantics(
      child: IgnorePointer(
        child: SizedBox(
          height: height,
          width: double.infinity,
          child: Stack(
            fit: StackFit.expand,
            children: [
              // The page behind is a gradient, not a flat color, so the
              // image dissolves with a mask instead of fading to a color.
              ShaderMask(
                blendMode: BlendMode.dstIn,
                shaderCallback: (bounds) => LinearGradient(
                  begin: Alignment.topCenter,
                  end: Alignment.bottomCenter,
                  // dstIn reads only the alpha, so any opaque color works.
                  colors: [background, background.withValues(alpha: 0)],
                ).createShader(bounds),
                child: Stack(
                  fit: StackFit.expand,
                  children: [
                    ClipRect(
                      child: ImageFiltered(
                        imageFilter: ImageFilter.blur(sigmaX: 24, sigmaY: 24),
                        child: BookCover(
                          imageUrl: coverUrl,
                          blurHash: blurHash,
                          borderRadius: 0,
                        ),
                      ),
                    ),
                    ColoredBox(color: background.withValues(alpha: 0.35)),
                  ],
                ),
              ),
              Align(
                alignment: Alignment.topCenter,
                // Only the scrim decides the icons: past it, whatever
                // scrolls under the status bar is the page, and the theme
                // icons read on it.
                child: AnnotatedRegion<SystemUiOverlayStyle>(
                  value: SystemUi.heroOverlayStyle(theme.brightness),
                  child: DecoratedBox(
                    key: const ValueKey('book-cover-hero-scrim'),
                    decoration: BoxDecoration(
                      gradient: LinearGradient(
                        begin: Alignment.topCenter,
                        end: Alignment.bottomCenter,
                        // Solid through the icon row, then a fade over the
                        // extra 8 dp, so light icons stay readable on a
                        // bright cover.
                        colors: [
                          OnImageColors.scrim.withValues(alpha: 0.45),
                          OnImageColors.scrim.withValues(alpha: 0.45),
                          OnImageColors.scrim.withValues(alpha: 0),
                        ],
                        stops: [
                          0,
                          statusBarInset / (statusBarInset + scrimExtra),
                          1,
                        ],
                      ),
                    ),
                    child: SizedBox(
                      height: statusBarInset + scrimExtra,
                      width: double.infinity,
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
