import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import 'package:go_router/go_router.dart';
import 'package:share_plus/share_plus.dart';
import 'package:open_filex/open_filex.dart';
import 'package:gatuno/l10n/app_localizations.dart';
import 'package:gatuno/core/logging/logger.dart';

import '../../domain/entities/settings_destination.dart';
import '../view_models/settings_view_model.dart';
import '../../../reading/domain/use_cases/reader_preferences_service.dart';
import '../../../reading/presentation/components/organisms/reader_preferences_controls.dart';
import '../../../reading/presentation/components/organisms/text_reader_settings_section.dart';
import '../../../../shared/components/molecules/app_list_item.dart';
import '../../../../shared/components/molecules/app_switch_row.dart';
import '../../../../shared/components/organisms/app_confirm_dialog.dart';
import '../../../../shared/utils/format_bytes.dart';
import '../../../app_lock/presentation/components/molecules/app_lock_settings_tile.dart';
import '../components/molecules/settings_caption.dart';
import '../components/molecules/settings_profile_card.dart';
import '../components/molecules/settings_section_header.dart';
import '../components/organisms/settings_api_form.dart';
import '../components/organisms/theme_swatch_grid.dart';
import '../components/templates/settings_template.dart';
import '../../../../core/router/shell_navigation.dart';

class SettingsPage extends StatelessWidget {
  /// The list of a list-detail layout (expanded width): rows that open a
  /// sub-page replace the page in the detail pane instead of pushing it.
  final bool embedded;

  /// The sub-page open in the detail pane, marked in the list.
  final SettingsDestination? selected;

  const SettingsPage({super.key, this.embedded = false, this.selected});

  /// Opens a sub-page: pushed on a phone, swapped into the detail pane when
  /// [embedded] (replacing, so back still leaves for the tab it was opened
  /// from).
  void _open(BuildContext context, SettingsDestination destination) {
    final path = '/settings/${destination.segment}';
    if (embedded) {
      context.replace(context.inTab(path));
    } else {
      context.pushInTab(path);
    }
  }

  Future<void> _handleApiSave(
    BuildContext context,
    SettingsViewModel viewModel,
    String url,
  ) async {
    final l10n = AppLocalizations.of(context)!;
    final result = await viewModel.updateApiUrl(
      url,
      // The page may have left while the URL was checked.
      confirmServerChange: (totals) async =>
          context.mounted &&
          await AppConfirmDialog.show(
            context,
            title: l10n.settingsServerChangeTitle,
            body: totals == null
                ? l10n.settingsServerChangeBodyUnknown
                : l10n.settingsServerChangeBody(
                    totals.chapters,
                    formatBytes(totals.bytes, l10n.localeName),
                  ),
            confirmLabel: l10n.settingsServerChangeConfirm,
            destructive: true,
          ),
    );

    if (!context.mounted || result == ApiUrlUpdateResult.cancelled) return;

    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(
        content: Text(
          result == ApiUrlUpdateResult.saved
              ? l10n.settingsApiUrlSuccess
              : l10n.settingsApiUrlError,
        ),
      ),
    );
  }

  Future<void> _handleExportLogs(BuildContext context) async {
    final path = await AppLogger.getLogFilePath();
    await SharePlus.instance.share(ShareParams(files: [XFile(path)]));
  }

  Future<void> _handleOpenLogs(BuildContext context) async {
    final path = await AppLogger.getLogFilePath();
    await OpenFilex.open(path);
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context)!;
    final viewModel = context.read<SettingsViewModel>();

    return StreamBuilder<SettingsState>(
      stream: viewModel.stateStream,
      initialData: viewModel.state,
      builder: (context, snapshot) {
        final state = snapshot.data!;
        // Guest until the profile stream delivers the signed-in user, so the
        // card never shows the raw guest model.
        final user = state.user.isGuest ? null : state.user;

        return SettingsTemplate(
          title: l10n.settingsTitle,
          embedded: embedded,
          profileCard: SettingsProfileCard(
            name: user?.displayName ?? l10n.commonGuest,
            email: user?.email.value,
            imageUrl: user?.profilePictureUrl,
            selected: selected == SettingsDestination.profile,
            onTap: () {
              if (state.isAuthenticated) {
                _open(context, SettingsDestination.profile);
              } else {
                context.push('/auth/signin');
              }
            },
          ),
          bookRequestsTile: state.isAuthenticated
              ? AppListItem(
                  title: l10n.settingsBookRequests,
                  subtitle: l10n.settingsBookRequestsDesc,
                  icon: Icons.library_add_outlined,
                  onTap: () => context.pushInTab('/requests'),
                )
              : null,
          generalSectionHeader: SettingsSectionHeader(
            title: l10n.settingsGeneralSection,
          ),
          themePicker: ThemeSwatchGrid(
            selected: state.themeChoice,
            onSelected: viewModel.setThemeChoice,
          ),
          sensitiveContentToggle: AppSwitchRow(
            title: l10n.userMeSensitiveContent,
            subtitle: l10n.userMeSensitiveContentDesc,
            value: state.sensitiveContentEnabled,
            onChanged: (value) => viewModel.setSensitiveContentEnabled(value),
          ),
          appLockTile: AppLockSettingsTile(
            selected: selected == SettingsDestination.appLock,
            onTap: () => _open(context, SettingsDestination.appLock),
          ),
          securityTile: state.isAuthenticated
              ? AppListItem(
                  title: l10n.mfaTitle,
                  subtitle: l10n.settingsMfaDesc,
                  icon: Icons.shield_outlined,
                  selected: selected == SettingsDestination.mfa,
                  onTap: () => _open(context, SettingsDestination.mfa),
                )
              : null,
          readingSectionHeader: SettingsSectionHeader(
            title: l10n.settingsReadingSection,
          ),
          readingControls: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              SettingsCaption(text: l10n.readingThemeTitle),
              ReaderPreferencesControls(
                sections: TextReaderSettingsSection.sectionsFor(
                  context.read<ReaderPreferencesService>(),
                ),
              ),
            ],
          ),
          downloadsSectionHeader: SettingsSectionHeader(
            title: l10n.settingsDownloadsSection,
          ),
          downloadNetworkTile: AppListItem(
            title: l10n.settingsDownloadNetwork,
            subtitle: l10n.settingsDownloadNetworkDesc,
            icon: Icons.download_outlined,
            selected: selected == SettingsDestination.download,
            onTap: () => _open(context, SettingsDestination.download),
          ),
          apiSectionHeader: SettingsSectionHeader(
            title: l10n.settingsApiSection,
          ),
          apiForm: SettingsApiForm(
            initialUrl: state.apiUrl ?? '',
            isLoading: state.isLoading,
            onSave: (url) => _handleApiSave(context, viewModel, url),
          ),
          certificatesSectionHeader: SettingsSectionHeader(
            title: l10n.settingsCertificatesSection,
          ),
          certificatesTile: AppListItem(
            title: l10n.settingsCertificatesSection,
            subtitle: l10n.settingsCertificatesDesc,
            selected: selected == SettingsDestination.certificates,
            onTap: () => _open(context, SettingsDestination.certificates),
          ),
          diagnosticsSectionHeader: SettingsSectionHeader(
            title: l10n.settingsDiagnosticsSection,
          ),
          exportLogsTile: AppListItem(
            title: l10n.settingsExportLogs,
            subtitle: l10n.settingsExportLogsDesc,
            icon: Icons.share,
            onTap: () => _handleExportLogs(context),
            showChevron: false,
          ),
          openLogsTile: AppListItem(
            title: l10n.settingsOpenLogs,
            subtitle: l10n.settingsOpenLogsDesc,
            icon: Icons.file_open,
            onTap: () => _handleOpenLogs(context),
            showChevron: false,
          ),
        );
      },
    );
  }
}
