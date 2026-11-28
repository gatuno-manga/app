import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/core/theme/semantic_colors.dart';
import 'package:gatuno/shared/components/atoms/app_nav_bar_item.dart';
import 'package:gatuno/shared/icons/icons.dart';
import '../../../helpers/pump_app.dart';

void main() {
  Future<void> pumpItem(
    WidgetTester tester, {
    required bool isSelected,
    VoidCallback? onTap,
  }) => tester.pumpApp(
    Scaffold(
      body: SizedBox(
        width: 96,
        height: 80,
        child: Material(
          child: AppNavBarItem(
            icon: AppIcons.home,
            label: 'Home',
            isSelected: isSelected,
            onTap: onTap ?? () {},
          ),
        ),
      ),
    ),
  );

  Color labelColor(WidgetTester tester) =>
      tester.widget<Text>(find.text('Home')).style!.color!;

  Color iconColor(WidgetTester tester) =>
      tester.widget<Icon>(find.byType(Icon)).color!;

  group('AppNavBarItem', () {
    testWidgets('selected: primary icon, text-colored label', (tester) async {
      await pumpItem(tester, isSelected: true);
      final theme = Theme.of(tester.element(find.byType(AppNavBarItem)));

      expect(tester.widget<Icon>(find.byType(Icon)).icon, AppIcons.home);
      expect(iconColor(tester), theme.colorScheme.primary);
      expect(labelColor(tester), theme.colorScheme.onSurface);
      expect(labelColor(tester), isNot(theme.colorScheme.primary));
    });

    testWidgets('unselected: muted icon and label, same glyph', (tester) async {
      await pumpItem(tester, isSelected: false);
      final theme = Theme.of(tester.element(find.byType(AppNavBarItem)));

      expect(tester.widget<Icon>(find.byType(Icon)).icon, AppIcons.home);
      expect(iconColor(tester), theme.mutedColor);
      expect(labelColor(tester), theme.mutedColor);
    });

    testWidgets('pads 12 dp above and 16 dp below the content', (tester) async {
      await pumpItem(tester, isSelected: false);

      final item = tester.getRect(find.byType(AppNavBarItem));
      final pill = tester.getRect(find.byType(Ink));
      final label = tester.getRect(find.text('Home'));
      expect(pill.top - item.top, 12);
      expect(pill.size, const Size(64, 32));
      expect(label.top - pill.bottom, 4);
      expect(item.bottom - label.bottom, closeTo(16, 0.5));
    });

    testWidgets('does not overflow at a larger text scale', (tester) async {
      await tester.pumpApp(
        MediaQuery(
          data: const MediaQueryData(textScaler: TextScaler.linear(1.3)),
          child: Scaffold(
            body: SizedBox(
              width: 96,
              height: 80,
              child: Material(
                child: AppNavBarItem(
                  icon: AppIcons.home,
                  label: 'Home',
                  isSelected: true,
                  onTap: () {},
                ),
              ),
            ),
          ),
        ),
      );

      expect(tester.takeException(), isNull);
    });

    testWidgets('calls onTap', (tester) async {
      var taps = 0;
      await pumpItem(tester, isSelected: false, onTap: () => taps++);

      await tester.tap(find.byType(AppNavBarItem));
      expect(taps, 1);
    });
  });
}
