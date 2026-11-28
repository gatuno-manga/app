import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/shared/components/atoms/app_button.dart';

void main() {
  group('AppButton', () {
    testWidgets('renders button with correct text', (
      WidgetTester tester,
    ) async {
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: AppButton(text: 'Click Me', onPressed: () {}),
          ),
        ),
      );

      expect(find.text('Click Me'), findsOneWidget);
    });

    testWidgets('calls onPressed when clicked', (WidgetTester tester) async {
      bool pressed = false;
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: AppButton(text: 'Click Me', onPressed: () => pressed = true),
          ),
        ),
      );

      await tester.tap(find.byType(ElevatedButton));
      expect(pressed, true);
    });

    testWidgets(
      'shows loading indicator and disables button when isLoading is true',
      (WidgetTester tester) async {
        bool pressed = false;
        await tester.pumpWidget(
          MaterialApp(
            home: Scaffold(
              body: AppButton(
                text: 'Click Me',
                onPressed: () => pressed = true,
                isLoading: true,
              ),
            ),
          ),
        );

        expect(find.byType(CircularProgressIndicator), findsOneWidget);
        expect(find.text('Click Me'), findsNothing);

        await tester.tap(find.byType(ElevatedButton));
        expect(pressed, false);
      },
    );

    testWidgets('shows the icon before the label', (tester) async {
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: AppButton(text: 'Go', icon: Icons.login, onPressed: () {}),
          ),
        ),
      );

      expect(find.byIcon(Icons.login), findsOneWidget);
      expect(find.text('Go'), findsOneWidget);
    });

    testWidgets('hides the icon while loading', (tester) async {
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: AppButton(
              text: 'Go',
              icon: Icons.login,
              isLoading: true,
              onPressed: () {},
            ),
          ),
        ),
      );

      expect(find.byIcon(Icons.login), findsNothing);
    });

    testWidgets('dims the primary fill to 60% while loading', (tester) async {
      await tester.pumpWidget(
        MaterialApp(
          theme: ThemeData(colorScheme: const ColorScheme.dark()),
          home: Scaffold(
            body: AppButton(text: 'Go', isLoading: true, onPressed: () {}),
          ),
        ),
      );

      final style = tester
          .widget<ElevatedButton>(find.byType(ElevatedButton))
          .style!;
      final primary = const ColorScheme.dark().primary;
      expect(
        style.backgroundColor?.resolve({WidgetState.disabled}),
        primary.withValues(alpha: 0.6),
      );
    });

    testWidgets('keeps the label for screen readers while loading', (
      tester,
    ) async {
      final handle = tester.ensureSemantics();
      await tester.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: AppButton(text: 'Go', isLoading: true, onPressed: () {}),
          ),
        ),
      );

      expect(find.bySemanticsLabel('Go'), findsOneWidget);
      handle.dispose();
    });

    testWidgets('a plain disabled button keeps the default disabled fill', (
      tester,
    ) async {
      await tester.pumpWidget(
        MaterialApp(
          theme: ThemeData(colorScheme: const ColorScheme.dark()),
          home: const Scaffold(body: AppButton(text: 'Go')),
        ),
      );

      final style = tester
          .widget<ElevatedButton>(find.byType(ElevatedButton))
          .style!;
      expect(
        style.backgroundColor?.resolve({WidgetState.disabled}),
        isNot(const ColorScheme.dark().primary.withValues(alpha: 0.6)),
      );
    });
  });
}
