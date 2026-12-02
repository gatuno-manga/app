import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

/// System bar setup for the edge-to-edge window (DESIGN.md, "System bars,
/// edge to edge and immersive reading").
///
/// [enableEdgeToEdge] is the one entry point: `main` calls it once, and a
/// reader that hid the bars calls it again to bring them back.
abstract final class SystemUi {
  /// Draws the app under the status and navigation bars, both transparent.
  /// The icon brightness comes from [overlayStyleFor], not from here.
  static Future<void> enableEdgeToEdge() =>
      SystemChrome.setEnabledSystemUIMode(SystemUiMode.edgeToEdge);

  /// Bar style for a surface of [surface] brightness: light surfaces get dark
  /// icons and dark surfaces get light ones. Android reads the icon
  /// brightness; iOS reads `statusBarBrightness`, which describes the bar's
  /// background and is the opposite.
  static SystemUiOverlayStyle overlayStyleFor(Brightness surface) {
    final lightSurface = surface == Brightness.light;
    final icons = lightSurface ? Brightness.dark : Brightness.light;
    return SystemUiOverlayStyle(
      statusBarColor: Colors.transparent,
      systemNavigationBarColor: Colors.transparent,
      systemNavigationBarDividerColor: Colors.transparent,
      systemNavigationBarContrastEnforced: false,
      statusBarIconBrightness: icons,
      systemNavigationBarIconBrightness: icons,
      statusBarBrightness: surface,
    );
  }

  /// A hero under the status bar is darkened by its scrim, so its icons are
  /// light in every theme. Only the status bar changes; the gesture bar
  /// keeps following the theme.
  static SystemUiOverlayStyle heroOverlayStyle(Brightness surface) =>
      overlayStyleFor(surface).copyWith(
        statusBarIconBrightness: Brightness.light,
        statusBarBrightness: Brightness.dark,
      );
}

/// Applies [SystemUi.overlayStyleFor] for the ambient [Theme], so the bar
/// icons follow the app theme on every screen. Screens with their own
/// surface (a hero, a reader) nest their own `AnnotatedRegion`.
class ThemedSystemUi extends StatelessWidget {
  final Widget child;

  const ThemedSystemUi({super.key, required this.child});

  @override
  Widget build(BuildContext context) {
    return AnnotatedRegion<SystemUiOverlayStyle>(
      value: SystemUi.overlayStyleFor(Theme.of(context).brightness),
      child: child,
    );
  }
}
