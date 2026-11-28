import 'package:flutter/material.dart';
import 'package:gatuno/l10n/app_localizations.dart';
import 'package:provider/provider.dart';

import '../../../../../core/layout/window_size_class.dart';
import '../../../../../shared/components/molecules/app_pane_top_bar.dart';
import '../../../../../shared/components/organisms/app_top_bar.dart';
import '../../../../../core/di/injection.dart';
import '../../../../authentication/domain/use_cases/auth_service.dart';
import '../../../../downloads/domain/repositories/download_service.dart';
import '../../../../reading/domain/use_cases/reader_preferences_service.dart';
import '../../../../users/domain/use_cases/user_service.dart';
import '../../../domain/entities/settings_destination.dart';
import '../../../domain/use_cases/settings_service.dart';
import '../../view_models/settings_view_model.dart';
import '../../views/settings_screen.dart';

/// What every route of the merged profile and settings screen builds: the
/// screen itself (`settings`) or one of its sub-pages.
///
/// Below expanded it is the phone layout: the list on `settings`, and a
/// sub-page full screen above it. On expanded it is list-detail: the list on
/// the left and the sub-page on the right, one bar above both. The routes do
/// not change with the width, so a rotation across 840 dp keeps the location
/// and only the layout swaps.
///
/// The detail is the same widget under a [GlobalKey] in both layouts, so the
/// sub-page keeps its state (form input) when the layout swaps.
class SettingsRouteFrame extends StatefulWidget {
  /// The sub-page this route is, or null on `settings` itself.
  final SettingsDestination? destination;

  /// On `settings` itself, whether it is the top page: when a sub-page sits
  /// above it the pane stays empty, so the pages under it do not build the
  /// detail twice.
  final bool isTop;

  /// What the detail pane shows on `settings` itself.
  final SettingsDestination initialDestination;

  /// A sub-page with its own providers.
  final Widget Function(SettingsDestination destination) detailBuilder;

  const SettingsRouteFrame({
    super.key,
    required this.destination,
    required this.initialDestination,
    required this.detailBuilder,
    this.isTop = true,
  });

  @override
  State<SettingsRouteFrame> createState() => _SettingsRouteFrameState();
}

class _SettingsRouteFrameState extends State<SettingsRouteFrame> {
  static const double _listWidth = 400;
  static const double _detailMaxWidth = 720;

  final _detailKey = GlobalKey();

  // Each pane scrolls on its own: two primary scroll views cannot share the
  // route's controller.
  final _listScroll = ScrollController();
  final _detailScroll = ScrollController();

  @override
  void dispose() {
    _listScroll.dispose();
    _detailScroll.dispose();
    super.dispose();
  }

  Widget _list(SettingsDestination? selected, {required bool embedded}) {
    return MultiProvider(
      providers: [
        Provider<SettingsViewModel>(
          create: (_) => SettingsViewModel(
            settingsService: sl<SettingsService>(),
            authService: sl<AuthService>(),
            userService: sl<UserService>(),
            downloadService: sl<DownloadService>(),
          ),
          dispose: (_, viewModel) => viewModel.dispose(),
        ),
        // Shared singleton owned by DI: provided, never disposed here.
        Provider<ReaderPreferencesService>.value(
          value: sl<ReaderPreferencesService>(),
        ),
      ],
      child: SettingsPage(embedded: embedded, selected: selected),
    );
  }

  @override
  Widget build(BuildContext context) {
    final destination = widget.destination;

    if (context.windowSizeClass != WindowSizeClass.expanded) {
      if (destination == null) return _list(null, embedded: false);
      return KeyedSubtree(
        key: _detailKey,
        child: widget.detailBuilder(destination),
      );
    }

    if (destination == null && !widget.isTop) return const SizedBox.shrink();
    final active = destination ?? widget.initialDestination;

    return Scaffold(
      body: SafeArea(
        bottom: false,
        child: Column(
          children: [
            SizedBox(
              height: AppTopBar.rowHeight,
              child: CustomScrollView(
                physics: const NeverScrollableScrollPhysics(),
                slivers: [
                  AppTopBar(
                    title: AppLocalizations.of(context)!.settingsTitle,
                    showBack: true,
                    pinned: true,
                  ),
                ],
              ),
            ),
            Expanded(
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: 24),
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    SizedBox(
                      width: _listWidth,
                      child: PrimaryScrollController(
                        controller: _listScroll,
                        child: _list(active, embedded: true),
                      ),
                    ),
                    const SizedBox(width: 24),
                    Expanded(
                      child: PrimaryScrollController(
                        controller: _detailScroll,
                        child: AppPaneScope(
                          child: Align(
                            alignment: Alignment.topLeft,
                            child: ConstrainedBox(
                              constraints: const BoxConstraints(
                                maxWidth: _detailMaxWidth,
                              ),
                              child: KeyedSubtree(
                                key: _detailKey,
                                child: widget.detailBuilder(active),
                              ),
                            ),
                          ),
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
