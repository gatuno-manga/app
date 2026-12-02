import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/core/theme/system_ui.dart';
import 'package:gatuno/core/theme/theme.dart';

import '../../helpers/overlay_style.dart';

void main() {
  group('SystemUi.overlayStyleFor', () {
    test('a light surface gets dark icons on both bars', () {
      final style = SystemUi.overlayStyleFor(Brightness.light);
      expect(style.statusBarIconBrightness, Brightness.dark);
      expect(style.systemNavigationBarIconBrightness, Brightness.dark);
      expect(style.statusBarBrightness, Brightness.light);
    });

    test('a dark surface gets light icons on both bars', () {
      final style = SystemUi.overlayStyleFor(Brightness.dark);
      expect(style.statusBarIconBrightness, Brightness.light);
      expect(style.systemNavigationBarIconBrightness, Brightness.light);
      expect(style.statusBarBrightness, Brightness.dark);
    });

    test('both bars are transparent without a contrast scrim', () {
      final style = SystemUi.overlayStyleFor(Brightness.dark);
      expect(style.statusBarColor, Colors.transparent);
      expect(style.systemNavigationBarColor, Colors.transparent);
      expect(style.systemNavigationBarContrastEnforced, isFalse);
    });
  });

  test(
    'a hero keeps light status icons but the gesture bar follows the theme',
    () {
      final style = SystemUi.heroOverlayStyle(Brightness.light);
      expect(style.statusBarIconBrightness, Brightness.light);
      expect(style.systemNavigationBarIconBrightness, Brightness.dark);
    },
  );

  test('enableEdgeToEdge asks the platform for edge-to-edge mode', () async {
    TestWidgetsFlutterBinding.ensureInitialized();
    final calls = <MethodCall>[];
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(SystemChannels.platform, (call) async {
          calls.add(call);
          return null;
        });
    addTearDown(
      () => TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(SystemChannels.platform, null),
    );

    await SystemUi.enableEdgeToEdge();

    final call = calls.singleWhere(
      (c) => c.method == 'SystemChrome.setEnabledSystemUIMode',
    );
    expect(call.arguments, 'SystemUiMode.edgeToEdge');
  });

  group('ThemedSystemUi', () {
    final themes = {
      'light': AppTheme.lightTheme,
      'dark': AppTheme.darkTheme,
      'true dark': AppTheme.trueDarkTheme,
      'dracula': AppTheme.draculaTheme,
      'slate': AppTheme.slateTheme,
    };
    for (final entry in themes.entries) {
      testWidgets('icons are readable on the ${entry.key} theme', (
        tester,
      ) async {
        await tester.pumpWidget(
          MaterialApp(
            theme: entry.value,
            home: const ThemedSystemUi(child: SizedBox.expand()),
          ),
        );

        final style = overlayStyleAt(tester);
        final dark = entry.value.brightness == Brightness.dark;
        expect(
          style?.statusBarIconBrightness,
          dark ? Brightness.light : Brightness.dark,
        );
      });
    }
  });
}
