import 'package:flutter/material.dart';
import 'package:lucide_icons_flutter/lucide_icons.dart';

class AppIcons {
  static const String _path = 'assets';

  static const String logoPath = '$_path/icon.png';

  /// Figma `Core/Atom/Ícone/lock` (Lucide). Features take Lucide glyphs from
  /// here so only this file imports the package.
  static const IconData lock = LucideIcons.lock;

  static Widget logo({double? height, double? width}) {
    return Image.asset(logoPath, height: height, width: width);
  }
}
