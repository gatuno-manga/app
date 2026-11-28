import 'package:go_router/go_router.dart';
import 'package:provider/provider.dart';

import 'presentation/views/settings_screen.dart';
import 'presentation/view_models/settings_view_model.dart';
import 'presentation/view_models/download_settings_view_model.dart';
import 'presentation/views/download_settings_screen.dart';
import '../authentication/domain/use_cases/auth_service.dart';
import '../settings/domain/use_cases/settings_service.dart';
import '../reading/domain/use_cases/reader_preferences_service.dart';
import '../users/domain/use_cases/user_service.dart';
import '../users/presentation/views/me_screen.dart';
import '../users/presentation/view_models/me_view_model.dart';
import '../certificates/certificates_router.dart';
import 'presentation/views/mfa_settings_screen.dart';
import '../app_lock/presentation/views/app_lock_settings_screen.dart';
import '../../../core/di/injection.dart';
import '../downloads/domain/repositories/download_service.dart';

/// The merged profile and settings screen, pushed from any tab root. Relative
/// to the tab root (see `shellPushedRoutes`); `/settings` redirects to the
/// Home copy. Until the merged content lands (#251) it renders [SettingsPage].
List<RouteBase> settingsRoutes() => [
  GoRoute(
    path: 'settings',
    builder: (context, state) => MultiProvider(
      providers: [
        Provider<SettingsViewModel>(
          create: (_) => SettingsViewModel(
            settingsService: sl<SettingsService>(),
            authService: sl<AuthService>(),
            userService: sl<UserService>(),
            downloadService: sl<DownloadService>(),
          ),
        ),
        // Shared singleton owned by DI: provided, never disposed here.
        Provider<ReaderPreferencesService>.value(
          value: sl<ReaderPreferencesService>(),
        ),
      ],
      child: const SettingsPage(),
    ),
    routes: [
      ...certificatesRoutes(),
      GoRoute(
        // No guard: downloads outlive a sign-out, so their rules must stay
        // reachable for guests too.
        path: 'download',
        builder: (context, state) => Provider<DownloadSettingsViewModel>(
          create: (_) => sl<DownloadSettingsViewModel>(),
          dispose: (_, viewModel) => viewModel.dispose(),
          child: const DownloadSettingsPage(),
        ),
      ),
      GoRoute(
        path: 'app-lock',
        builder: (context, state) => const AppLockSettingsPage(),
      ),
      GoRoute(
        path: 'mfa',
        redirect: (context, state) =>
            sl<AuthService>().authenticated ? null : '/auth/signin',
        builder: (context, state) => const MfaSettingsPage(),
      ),
      GoRoute(
        // Edits the signed-in user's own profile. `/users/me` is the API endpoint,
        // not an app route; `/users/*` is reserved for the public profile.
        path: 'profile',
        redirect: (context, state) {
          final authService = sl<AuthService>();
          if (!authService.authenticated) {
            return '/auth/signin';
          }
          return null;
        },
        builder: (context, state) => Provider<MeViewModel>(
          create: (_) => sl<MeViewModel>(),
          child: const MePage(),
        ),
      ),
    ],
  ),
];
