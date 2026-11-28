import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/shared/components/molecules/app_list_item.dart';

void main() {
  Future<void> pump(
    WidgetTester tester, {
    VoidCallback? onTap,
    bool showChevron = true,
    String? subtitle = 'Description',
  }) {
    return tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: AppListItem(
            icon: Icons.lock_outline,
            title: 'Title',
            subtitle: subtitle,
            onTap: onTap,
            showChevron: showChevron,
          ),
        ),
      ),
    );
  }

  testWidgets('shows icon, texts and chevron', (tester) async {
    await pump(tester, onTap: () {});

    expect(find.byIcon(Icons.lock_outline), findsOneWidget);
    expect(find.text('Title'), findsOneWidget);
    expect(find.text('Description'), findsOneWidget);
    expect(find.byIcon(Icons.chevron_right), findsOneWidget);
  });

  testWidgets('hides the chevron and the description on request', (
    tester,
  ) async {
    await pump(tester, onTap: () {}, showChevron: false, subtitle: null);

    expect(find.byIcon(Icons.chevron_right), findsNothing);
    expect(find.text('Description'), findsNothing);
  });

  testWidgets('without an icon the tile is dropped', (tester) async {
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: AppListItem(title: 'Title', onTap: () {}),
        ),
      ),
    );

    expect(find.byType(Icon), findsOneWidget); // the chevron only
  });

  testWidgets('a tap on the row calls onTap', (tester) async {
    var taps = 0;
    await pump(tester, onTap: () => taps++);

    await tester.tap(find.text('Description'));

    expect(taps, 1);
  });

  testWidgets('a null onTap disables the row', (tester) async {
    await pump(tester);

    expect(tester.widget<InkWell>(find.byType(InkWell)).onTap, isNull);
  });

  testWidgets('the row is one button for a screen reader', (tester) async {
    final handle = tester.ensureSemantics();
    await pump(tester, onTap: () {});

    expect(
      tester.getSemantics(find.byType(AppListItem)),
      matchesSemantics(
        label: 'Title\nDescription',
        isButton: true,
        isFocusable: true,
        hasTapAction: true,
        hasFocusAction: true,
        hasEnabledState: true,
        isEnabled: true,
      ),
    );
    handle.dispose();
  });

  testWidgets('a selected row is announced as selected', (tester) async {
    final handle = tester.ensureSemantics();
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: AppListItem(title: 'Title', onTap: () {}, selected: true),
        ),
      ),
    );

    expect(
      tester.getSemantics(find.byType(AppListItem)),
      matchesSemantics(
        label: 'Title',
        isButton: true,
        isSelected: true,
        isEnabled: true,
        hasEnabledState: true,
        hasSelectedState: true,
        hasTapAction: true,
        hasFocusAction: true,
        isFocusable: true,
      ),
    );
    handle.dispose();
  });
}
