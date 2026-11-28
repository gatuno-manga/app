import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:flutter_svg/flutter_svg.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/l10n/app_localizations.dart';
import 'package:gatuno/shared/components/atoms/app_logo.dart';

Widget _app(Widget child, {ThemeData? theme}) => MaterialApp(
  theme: theme,
  localizationsDelegates: const [
    AppLocalizations.delegate,
    GlobalMaterialLocalizations.delegate,
    GlobalWidgetsLocalizations.delegate,
  ],
  supportedLocales: AppLocalizations.supportedLocales,
  home: Scaffold(body: Center(child: child)),
);

void main() {
  group('AppLogo', () {
    testWidgets('draws the bundled SVG at the given height', (tester) async {
      await tester.pumpWidget(_app(const AppLogo(height: 32)));
      await tester.pump();

      final picture = tester.widget<SvgPicture>(find.byType(SvgPicture));
      expect(picture.height, 32);
      expect(tester.takeException(), isNull);
    });

    testWidgets('is not tinted by the theme', (tester) async {
      await tester.pumpWidget(
        _app(const AppLogo(height: 32), theme: ThemeData.dark()),
      );
      await tester.pump();

      final picture = tester.widget<SvgPicture>(find.byType(SvgPicture));
      expect(picture.colorFilter, isNull);
    });

    testWidgets('exposes the Gatuno label to screen readers', (tester) async {
      final handle = tester.ensureSemantics();
      await tester.pumpWidget(_app(const AppLogo(height: 32)));
      await tester.pump();

      expect(find.bySemanticsLabel('Gatuno'), findsOneWidget);
      handle.dispose();
    });
  });
}
