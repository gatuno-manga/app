import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/features/settings/presentation/components/organisms/settings_api_form.dart';
import 'package:gatuno/l10n/app_localizations.dart';
import 'package:gatuno/shared/components/atoms/app_button.dart';
import 'package:gatuno/shared/components/atoms/app_text_field.dart';

void main() {
  Future<List<String>> pump(
    WidgetTester tester, {
    bool isLoading = false,
  }) async {
    final saved = <String>[];
    await tester.pumpWidget(
      MaterialApp(
        localizationsDelegates: AppLocalizations.localizationsDelegates,
        supportedLocales: AppLocalizations.supportedLocales,
        locale: const Locale('en'),
        home: Scaffold(
          body: SettingsApiForm(
            initialUrl: 'http://a/api',
            isLoading: isLoading,
            onSave: (url) async => saved.add(url),
          ),
        ),
      ),
    );
    return saved;
  }

  testWidgets('uses the field and button atoms', (tester) async {
    await pump(tester);

    expect(find.byType(AppTextField), findsOneWidget);
    expect(find.byType(AppButton), findsOneWidget);
    expect(find.text('http://a/api'), findsOneWidget);
  });

  testWidgets('saves the edited URL', (tester) async {
    final saved = await pump(tester);

    await tester.enterText(find.byType(TextField), 'http://b/api');
    await tester.tap(find.text('Connect'));

    expect(saved, ['http://b/api']);
  });

  testWidgets('loading disables the field and the button', (tester) async {
    final saved = await pump(tester, isLoading: true);

    expect(tester.widget<TextField>(find.byType(TextField)).enabled, isFalse);
    await tester.tap(find.byType(AppButton), warnIfMissed: false);
    expect(find.byType(CircularProgressIndicator), findsOneWidget);
    expect(saved, isEmpty);
  });
}
