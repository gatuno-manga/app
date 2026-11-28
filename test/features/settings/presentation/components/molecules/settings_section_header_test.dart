import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/features/settings/presentation/components/molecules/settings_section_header.dart';

void main() {
  testWidgets('draws the title in the button style and the primary colour', (
    tester,
  ) async {
    await tester.pumpWidget(
      MaterialApp(
        theme: ThemeData(
          colorScheme: const ColorScheme.light(primary: Color(0xFFCC5500)),
          textTheme: const TextTheme(
            labelLarge: TextStyle(fontSize: 14, fontWeight: FontWeight.w600),
          ),
        ),
        home: const Scaffold(body: SettingsSectionHeader(title: 'General')),
      ),
    );

    final style = tester.widget<Text>(find.text('General')).style!;
    expect(style.color, const Color(0xFFCC5500));
    expect(style.fontSize, 14);
    expect(style.fontWeight, FontWeight.w600);
  });
}
