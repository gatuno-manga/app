import 'package:flutter/material.dart';

import '../organisms/app_top_bar.dart';

/// Marks the subtree as a detail pane of a list-detail layout. A screen that
/// sits in the pane shows [AppPaneTopBar] as a heading instead of a bar: the
/// layout draws one bar above both panes.
class AppPaneScope extends InheritedWidget {
  const AppPaneScope({super.key, required super.child});

  static bool of(BuildContext context) =>
      context.getInheritedWidgetOfExactType<AppPaneScope>() != null;

  @override
  bool updateShouldNotify(AppPaneScope oldWidget) => false;
}

/// The top bar of a screen that can also sit in a detail pane
/// ([AppPaneScope]): the shared [AppTopBar] on its own, a plain heading in the
/// pane.
///
/// It is a sliver, like [AppTopBar].
class AppPaneTopBar extends StatelessWidget {
  final String title;
  final bool showBack;

  const AppPaneTopBar({super.key, required this.title, this.showBack = true});

  @override
  Widget build(BuildContext context) {
    if (!AppPaneScope.of(context)) {
      return AppTopBar(title: title, showBack: showBack);
    }
    return SliverToBoxAdapter(
      child: Padding(
        padding: const EdgeInsets.fromLTRB(24, 24, 24, 0),
        child: Semantics(
          header: true,
          child: Text(title, style: Theme.of(context).textTheme.headlineSmall),
        ),
      ),
    );
  }
}
