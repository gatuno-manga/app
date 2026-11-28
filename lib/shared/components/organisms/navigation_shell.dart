import 'package:flutter/material.dart';
import 'package:go_router/go_router.dart';
import 'package:provider/provider.dart';

import '../../presentation/branch_scroll_scope.dart';
import '../../presentation/view_models/navigation_view_model.dart';
import '../../../core/di/injection.dart';
import '../../../core/layout/window_size_class.dart';
import '../molecules/app_bottom_nav_bar.dart';
import '../molecules/app_navigation_rail.dart';
import '../molecules/app_offline_banner.dart';

/// `StatefulShellRoute.navigatorContainerBuilder` for [NavigationShell]: the
/// default indexed stack, with each branch inside its [BranchScrollScope].
Widget buildShellBranches(
  BuildContext context,
  StatefulNavigationShell navigationShell,
  List<Widget> children,
) {
  final registry = BranchScrollRegistryScope.maybeOf(context);
  return IndexedStack(
    index: navigationShell.currentIndex,
    children: [
      for (var i = 0; i < children.length; i++)
        Offstage(
          offstage: i != navigationShell.currentIndex,
          child: TickerMode(
            enabled: i == navigationShell.currentIndex,
            child: registry == null
                ? children[i]
                : BranchScrollScope(
                    controller: registry.controllerFor(i),
                    child: children[i],
                  ),
          ),
        ),
    ],
  );
}

class NavigationShell extends StatefulWidget {
  final StatefulNavigationShell navigationShell;

  const NavigationShell({super.key, required this.navigationShell});

  @override
  State<NavigationShell> createState() => _NavigationShellState();
}

class _NavigationShellState extends State<NavigationShell> {
  final BranchScrollRegistry _scrollRegistry = BranchScrollRegistry();

  @override
  void dispose() {
    _scrollRegistry.dispose();
    super.dispose();
  }

  void _onTap(int index) {
    final shell = widget.navigationShell;
    if (index != shell.currentIndex) {
      shell.goBranch(index);
      return;
    }
    // Re-tap: pop to the tab root, and once there scroll it to the top.
    final navigator = shell.route.branches[index].navigatorKey.currentState;
    if (navigator != null && navigator.canPop()) {
      shell.goBranch(index, initialLocation: true);
    } else {
      _scrollRegistry.scrollToTop(index);
    }
  }

  @override
  Widget build(BuildContext context) {
    return Provider<NavigationViewModel>(
      create: (_) => sl<NavigationViewModel>(),
      dispose: (_, viewModel) => viewModel.dispose(),
      child: Builder(
        builder: (context) {
          final viewModel = context.read<NavigationViewModel>();
          return StreamBuilder<NavigationState>(
            stream: viewModel.stateStream,
            initialData: viewModel.state,
            builder: (context, snapshot) {
              // Crossing 600 dp moves this subtree between the two layouts below;
              // the tabs' navigator state survives because go_router keys its
              // branch navigators with GlobalKeys.
              final content = BranchScrollRegistryScope(
                registry: _scrollRegistry,
                child: widget.navigationShell,
              );
              final offline = AppOfflineBanner(
                offline: snapshot.data!.isOffline,
              );
              if (context.windowSizeClass.isMediumUp) {
                // The rail keeps the full height; the banner spans the
                // content beside it.
                return Scaffold(
                  body: Row(
                    children: [
                      AppNavigationRail(
                        currentIndex: widget.navigationShell.currentIndex,
                        onTap: _onTap,
                      ),
                      Expanded(
                        // The rail took the left cutout inset; screens
                        // beside it must not add it again.
                        child: MediaQuery.removePadding(
                          context: context,
                          removeLeft: true,
                          child: Column(
                            children: [
                              offline,
                              Expanded(child: content),
                            ],
                          ),
                        ),
                      ),
                    ],
                  ),
                );
              }
              return Scaffold(
                body: content,
                bottomNavigationBar: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    offline,
                    AppBottomNavBar(
                      currentIndex: widget.navigationShell.currentIndex,
                      onTap: _onTap,
                    ),
                  ],
                ),
              );
            },
          );
        },
      ),
    );
  }
}
