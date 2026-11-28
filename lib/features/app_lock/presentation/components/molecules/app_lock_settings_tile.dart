import 'package:flutter/material.dart';
import 'package:gatuno/l10n/app_localizations.dart';

import '../../../../../core/di/injection.dart';
import '../../../../../shared/components/molecules/app_list_item.dart';
import '../../../../../shared/icons/icons.dart';
import '../../../domain/use_cases/app_lock_service.dart';

/// Settings entry for the app lock. Renders nothing on devices without a
/// screen lock, unless the lock is still on (the screen lock was removed
/// while it was enabled) so the page stays reachable to turn it off.
class AppLockSettingsTile extends StatefulWidget {
  final VoidCallback onTap;

  /// Its page is open beside the list (list-detail layouts).
  final bool selected;

  const AppLockSettingsTile({
    super.key,
    required this.onTap,
    this.selected = false,
  });

  @override
  State<AppLockSettingsTile> createState() => _AppLockSettingsTileState();
}

class _AppLockSettingsTileState extends State<AppLockSettingsTile> {
  late final AppLockService _service;
  late final Stream<bool> _manageable;

  @override
  void initState() {
    super.initState();
    _service = sl<AppLockService>();
    _manageable = _service.stateStream.map((s) => s.isManageable).distinct();
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context)!;
    return StreamBuilder<bool>(
      stream: _manageable,
      initialData: _service.state.isManageable,
      builder: (context, snapshot) {
        if (snapshot.data != true) return const SizedBox.shrink();
        return AppListItem(
          title: l10n.appLockTitle,
          subtitle: l10n.settingsAppLockDesc,
          icon: AppIcons.lock,
          onTap: widget.onTap,
          selected: widget.selected,
        );
      },
    );
  }
}
