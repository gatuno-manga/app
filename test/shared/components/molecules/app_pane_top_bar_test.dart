import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/shared/components/molecules/app_pane_top_bar.dart';
import 'package:gatuno/shared/components/organisms/app_top_bar.dart';

void main() {
  Widget host({required bool inPane}) {
    Widget scroll = const CustomScrollView(
      slivers: [AppPaneTopBar(title: 'Profile')],
    );
    if (inPane) scroll = AppPaneScope(child: scroll);
    return MaterialApp(home: Scaffold(body: scroll));
  }

  testWidgets('is the shared top bar on its own', (tester) async {
    await tester.pumpWidget(host(inPane: false));

    expect(find.byType(AppTopBar), findsOneWidget);
    expect(find.text('Profile'), findsOneWidget);
  });

  testWidgets('is a plain heading in a detail pane', (tester) async {
    await tester.pumpWidget(host(inPane: true));

    expect(find.byType(AppTopBar), findsNothing);
    expect(find.text('Profile'), findsOneWidget);
  });
}
