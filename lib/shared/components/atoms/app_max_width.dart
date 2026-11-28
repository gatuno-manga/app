import 'package:flutter/widgets.dart';

/// Centers [child] and caps its width at [maxWidth]. A column narrower than
/// the cap fills the available width, so phones are unaffected.
///
/// The widths are the "Content widths" of DESIGN.md.
class AppMaxWidth extends StatelessWidget {
  /// Forms: sign in, sign up, MFA challenge, welcome.
  static const double form = 480;

  /// Text-heavy pages: settings sub-pages, certificates, synopsis.
  static const double text = 720;

  final double maxWidth;
  final Widget child;

  const AppMaxWidth({super.key, this.maxWidth = form, required this.child});

  @override
  Widget build(BuildContext context) {
    return Center(
      heightFactor: 1,
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: maxWidth),
        child: child,
      ),
    );
  }
}
