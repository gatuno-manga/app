import 'package:flutter/material.dart';

import '../../../../../shared/components/organisms/app_top_bar.dart';
import '../../../../../shared/components/templates/app_top_bar_scaffold.dart';

class SettingsTemplate extends StatelessWidget {
  final String title;
  final Widget profileCard;

  /// The 'Solicitar livro' row; null for guests.
  final Widget? bookRequestsTile;
  final Widget generalSectionHeader;
  final Widget themePicker;
  final Widget sensitiveContentToggle;
  final Widget appLockTile;
  final Widget readingSectionHeader;
  final Widget readingControls;
  final Widget downloadsSectionHeader;
  final Widget downloadNetworkTile;
  final Widget apiSectionHeader;
  final Widget apiForm;
  final Widget? securityTile;
  final Widget certificatesSectionHeader;
  final Widget certificatesTile;
  final Widget diagnosticsSectionHeader;
  final Widget exportLogsTile;
  final Widget openLogsTile;

  /// The list of a list-detail layout: no bar and no side padding, since the
  /// layout draws both.
  final bool embedded;

  const SettingsTemplate({
    super.key,
    required this.title,
    required this.profileCard,
    this.bookRequestsTile,
    required this.generalSectionHeader,
    required this.themePicker,
    required this.sensitiveContentToggle,
    required this.appLockTile,
    required this.readingSectionHeader,
    required this.readingControls,
    required this.downloadsSectionHeader,
    required this.downloadNetworkTile,
    required this.apiSectionHeader,
    required this.apiForm,
    this.securityTile,
    required this.certificatesSectionHeader,
    required this.certificatesTile,
    required this.diagnosticsSectionHeader,
    required this.exportLogsTile,
    required this.openLogsTile,
    this.embedded = false,
  });

  @override
  Widget build(BuildContext context) {
    final padding = embedded
        ? const EdgeInsets.fromLTRB(0, 8, 0, 16)
        : const EdgeInsets.all(16);
    final list = SliverPadding(
      padding: padding,
      sliver: SliverList(
        delegate: SliverChildListDelegate([
          profileCard,
          ?bookRequestsTile,
          const SizedBox(height: 24),
          generalSectionHeader,
          themePicker,
          const SizedBox(height: 16),
          sensitiveContentToggle,
          appLockTile,
          ?securityTile,
          const SizedBox(height: 24),
          readingSectionHeader,
          readingControls,
          const SizedBox(height: 24),
          downloadsSectionHeader,
          const SizedBox(height: 8),
          downloadNetworkTile,
          const SizedBox(height: 24),
          apiSectionHeader,
          const SizedBox(height: 8),
          apiForm,
          const SizedBox(height: 24),
          certificatesSectionHeader,
          const SizedBox(height: 8),
          certificatesTile,
          const SizedBox(height: 24),
          diagnosticsSectionHeader,
          const SizedBox(height: 8),
          exportLogsTile,
          openLogsTile,
        ]),
      ),
    );
    if (embedded) return CustomScrollView(slivers: [list]);
    return AppTopBarScaffold(
      topBar: AppTopBar(title: title, showBack: true),
      slivers: [list],
    );
  }
}
