import 'package:flutter/material.dart';
import 'package:flutter_svg/flutter_svg.dart';

import '../../../l10n/app_localizations.dart';

/// The Gatuno mark (`Core/Atom/Marca/Logo`).
///
/// Brand art: it keeps its own colors in every theme, so it is never tinted.
/// Give [height] or [width] (or both); the 48:47 ratio is kept.
class AppLogo extends StatelessWidget {
  static const String assetPath = 'assets/logo.svg';

  final double? height;
  final double? width;

  const AppLogo({super.key, this.height, this.width});

  @override
  Widget build(BuildContext context) {
    return SvgPicture.asset(
      assetPath,
      height: height,
      width: width,
      semanticsLabel: AppLocalizations.of(context)!.commonLogoLabel,
    );
  }
}
