import 'package:go_router/go_router.dart';
import 'package:flutter/widgets.dart';
import 'package:provider/provider.dart';

import 'domain/entities/settings_destination.dart';
import 'presentation/components/organisms/settings_route_frame.dart';
import 'presentation/view_models/download_settings_view_model.dart';
import 'presentation/views/download_settings_screen.dart';
import '../authentication/domain/use_cases/auth_service.dart';
import '../users/presentation/views/me_screen.dart';
import '../users/presentation/view_models/me_view_model.dart';
import '../certificates/presentation/view_models/certificates_view_model.dart';
import '../certificates/presentation/views/certificates_screen.dart';
import '../certificates/domain/use_cases/certificates_service.dart';
import 'presentation/views/mfa_settings_screen.dart';
import '../app_lock/presentation/views/app_lock_settings_screen.dart';
import '../../../core/di/injection.dart';

/// A sub-page with its providers, as the detail pane or a full screen shows it.
Widget _subPage(SettingsDestination destination) => switch (destination) {
  SettingsDestination.profile => Provider<MeViewModel>(
    create: (_) => sl<MeViewModel>(),
    child: const MePage(),
  ),
  SettingsDestination.download => Provider<DownloadSettingsViewModel>(
    create: (_) => sl<DownloadSettingsViewModel>(),
    dispose: (_, viewModel) => viewModel.dispose(),
    child: const DownloadSettingsPage(),
  ),
  SettingsDestination.appLock => const AppLockSettingsPage(),
  SettingsDestination.mfa => const MfaSettingsPage(),
  SettingsDestination.certificates => Provider<CertificatesViewModel>(
    create: (_) => CertificatesViewModel(sl<CertificatesService>()),
    child: const CertificatesPage(),
  ),
};

Widget _frame(
  SettingsDestination? destination,
  GoRouterState state,
  Widget Function(SettingsDestination) detailBuilder,
) {
  final path = state.uri.path;
  return SettingsRouteFrame(
    destination: destination,
    // A sub-page above `settings` leaves it without a detail pane.
    isTop: path.replaceFirst(RegExp(r'/+$'), '') == state.matchedLocation,
    initialDestination: SettingsDestination.initial(
      authenticated: sl<AuthService>().authenticated,
    ),
    detailBuilder: detailBuilder,
  );
}

/// The merged profile and settings screen, pushed from any tab root. Relative
/// to the tab root (see `shellPushedRoutes`); `/settings` redirects to the
/// Home copy.
///
/// Every route builds a [SettingsRouteFrame]: below expanded width it is the
/// list and, above it, a sub-page; on expanded both sit side by side. The
/// routes themselves do not depend on the width.
///
/// [detailBuilder] builds a sub-page; tests replace it to avoid the feature
/// services.
List<RouteBase> settingsRoutes({
  Widget Function(SettingsDestination destination) detailBuilder = _subPage,
}) => [
  GoRoute(
    path: 'settings',
    builder: (context, state) => _frame(null, state, detailBuilder),
    routes: [
      GoRoute(
        // No guard: downloads outlive a sign-out, so their rules must stay
        // reachable for guests too.
        path: SettingsDestination.download.segment,
        builder: (context, state) =>
            _frame(SettingsDestination.download, state, detailBuilder),
      ),
      GoRoute(
        path: SettingsDestination.appLock.segment,
        builder: (context, state) =>
            _frame(SettingsDestination.appLock, state, detailBuilder),
      ),
      GoRoute(
        path: SettingsDestination.mfa.segment,
        redirect: (context, state) =>
            sl<AuthService>().authenticated ? null : '/auth/signin',
        builder: (context, state) =>
            _frame(SettingsDestination.mfa, state, detailBuilder),
      ),
      GoRoute(
        // Edits the signed-in user's own profile. `/users/me` is the API endpoint,
        // not an app route; `/users/*` is reserved for the public profile.
        path: SettingsDestination.profile.segment,
        redirect: (context, state) =>
            sl<AuthService>().authenticated ? null : '/auth/signin',
        builder: (context, state) =>
            _frame(SettingsDestination.profile, state, detailBuilder),
      ),
      GoRoute(
        path: SettingsDestination.certificates.segment,
        builder: (context, state) =>
            _frame(SettingsDestination.certificates, state, detailBuilder),
      ),
    ],
  ),
];
