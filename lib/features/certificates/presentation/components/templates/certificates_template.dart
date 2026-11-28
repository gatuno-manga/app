import 'package:flutter/material.dart';

import '../../../../../shared/components/organisms/app_top_bar.dart';

class CertificatesTemplate extends StatelessWidget {
  final String title;
  final List<Widget> tabs;
  final List<Widget> tabViews;
  final VoidCallback onAddPressed;

  const CertificatesTemplate({
    super.key,
    required this.title,
    required this.tabs,
    required this.tabViews,
    required this.onAddPressed,
  }) : assert(
         tabs.length == tabViews.length,
         'The number of tabs must match the number of tabViews.',
       );

  @override
  Widget build(BuildContext context) {
    return DefaultTabController(
      length: tabs.length,
      child: Scaffold(
        // Same shell as AppTopBarScaffold, but each tab owns a list, so the
        // floating bar hides through a NestedScrollView whose inner
        // controller the tab lists share.
        body: SafeArea(
          bottom: false,
          child: NestedScrollView(
            floatHeaderSlivers: true,
            headerSliverBuilder: (context, innerBoxIsScrolled) => [
              AppTopBar(title: title, showBack: true),
            ],
            body: Column(
              children: [
                TabBar(tabs: tabs),
                Expanded(child: TabBarView(children: tabViews)),
              ],
            ),
          ),
        ),
        floatingActionButton: FloatingActionButton(
          onPressed: onAddPressed,
          child: const Icon(Icons.add),
        ),
      ),
    );
  }
}
