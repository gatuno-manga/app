import 'package:flutter/material.dart';
import 'package:lucide_icons_flutter/lucide_icons.dart';

import '../components/atoms/app_logo.dart';

class AppIcons {
  /// Figma `Core/Atom/Ícone/lock` (Lucide). Features take Lucide glyphs from
  /// here so only this file imports the package.
  static const IconData lock = LucideIcons.lock;

  /// Shell destinations (Figma `Core/Atom/Ícone/home`, `bookmark` and the open
  /// book of Livros). Lucide has no filled variant, so a selected item keeps
  /// the same glyph.
  static const IconData home = LucideIcons.house;
  static const IconData bookmark = LucideIcons.bookmark;
  static const IconData bookOpen = LucideIcons.bookOpen;

  static Widget logo({double? height, double? width}) {
    return AppLogo(height: height, width: width);
  }
}
