import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/core/di/injection.dart';
import 'package:gatuno/core/theme/app_theme_choice.dart';
import 'package:gatuno/core/theme/theme.dart';
import 'package:gatuno/features/app_lock/domain/use_cases/app_lock_service.dart';
import 'package:gatuno/features/downloads/domain/entities/download_totals.dart';
import 'package:gatuno/features/downloads/domain/repositories/download_service.dart';
import 'package:gatuno/features/settings/domain/entities/settings_destination.dart';
import 'package:gatuno/features/settings/settings_router.dart';
import 'package:gatuno/features/users/data/models/user_model.dart';
import 'package:gatuno/features/users/domain/use_cases/user_service.dart';
import 'package:gatuno/l10n/app_localizations.dart';
import 'package:go_router/go_router.dart';
import 'package:mocktail/mocktail.dart';
import 'package:shared_preferences/shared_preferences.dart';

import '../../helpers/test_injection.dart';
import '../app_lock/helpers/app_lock_mocks.dart';

class _MockUserService extends Mock implements UserService {}

class _MockDownloadService extends Mock implements DownloadService {}

/// A sub-page stand-in with a field, to see its state survive a layout swap.
class _Detail extends StatelessWidget {
  final SettingsDestination destination;

  const _Detail(this.destination);

  @override
  Widget build(BuildContext context) => Scaffold(
    body: Column(
      children: [
        Text('detail:${destination.segment}'),
        const TextField(key: Key('field')),
      ],
    ),
  );
}

void main() {
  late MockAuthService auth;
  late GoRouter router;

  // The tab root stands in for Início: the screen is pushed under it.
  Future<void> pump(WidgetTester tester, String location, Size size) async {
    tester.view.physicalSize = size;
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    router = GoRouter(
      initialLocation: '/home',
      routes: [
        GoRoute(
          path: '/home',
          builder: (context, state) => const Scaffold(body: Text('Home')),
          routes: settingsRoutes(detailBuilder: _Detail.new),
        ),
        GoRoute(
          path: '/auth/signin',
          builder: (context, state) => const Text('Signin'),
        ),
      ],
    );
    await tester.pumpWidget(
      MaterialApp.router(
        routerConfig: router,
        theme: AppTheme.lightTheme,
        localizationsDelegates: const [
          AppLocalizations.delegate,
          GlobalMaterialLocalizations.delegate,
          GlobalWidgetsLocalizations.delegate,
          GlobalCupertinoLocalizations.delegate,
        ],
        supportedLocales: AppLocalizations.supportedLocales,
      ),
    );
    await tester.pumpAndSettle();
    // Pushed, as the avatar action does, so back returns to the tab.
    unawaited(router.push(location));
    await tester.pumpAndSettle();
  }

  setUp(() async {
    SharedPreferences.setMockInitialValues({});
    final settings = MockSettingsService();
    auth = MockAuthService();
    final users = _MockUserService();
    final downloads = _MockDownloadService();
    when(
      () => downloads.totals(),
    ).thenAnswer((_) async => DownloadTotals.empty);
    when(() => settings.settingsStream).thenAnswer((_) => const Stream.empty());
    when(() => auth.authStateStream).thenAnswer((_) => const Stream.empty());
    when(() => settings.apiUrl).thenReturn('http://test.com');
    when(() => settings.sensitiveContentEnabled).thenReturn(false);
    when(() => settings.themeChoice).thenReturn(AppThemeChoice.system);
    when(() => auth.authenticated).thenReturn(false);
    when(
      () => users.profileStream,
    ).thenAnswer((_) => Stream.value(UserModel.guest));

    await initTestDI(settingsService: settings, authService: auth);
    sl.registerLazySingleton<UserService>(() => users);
    sl.registerLazySingleton<DownloadService>(() => downloads);
    final appLock = FakeAppLockService(
      const AppLockState(isSupported: true, isInitialized: true),
    );
    addTearDown(appLock.close);
    sl.registerLazySingleton<AppLockService>(() => appLock.mock);
  });

  const phone = Size(390, 844);
  const medium = Size(834, 1194);
  const expanded = Size(1194, 834);

  String location() => router.state.uri.path;
  Finder list() => find.text('App lock');
  Finder detail(String segment) => find.text('detail:$segment');

  group('one pane below expanded', () {
    for (final size in [phone, medium]) {
      testWidgets('${size.width.toInt()} dp: the list alone', (tester) async {
        await pump(tester, '/home/settings', size);

        expect(list(), findsOneWidget);
        expect(find.textContaining('detail:'), findsNothing);
      });

      testWidgets('${size.width.toInt()} dp: a sub-page replaces it', (
        tester,
      ) async {
        when(() => auth.authenticated).thenReturn(true);
        await pump(tester, '/home/settings/mfa', size);

        expect(detail('mfa'), findsOneWidget);
        expect(list(), findsNothing);
      });
    }

    testWidgets('a row pushes its sub-page and back returns to the list', (
      tester,
    ) async {
      await pump(tester, '/home/settings', phone);

      await tester.tap(list());
      await tester.pumpAndSettle();
      expect(location(), '/home/settings/app-lock');
      expect(detail('app-lock'), findsOneWidget);

      router.pop();
      await tester.pumpAndSettle();
      expect(location(), '/home/settings');
      expect(list(), findsOneWidget);
    });
  });

  group('two panes on expanded', () {
    testWidgets('guests open on Downloads in the detail pane', (tester) async {
      await pump(tester, '/home/settings', expanded);

      expect(list(), findsOneWidget);
      expect(detail('download'), findsOneWidget);
      expect(location(), '/home/settings');
    });

    testWidgets('signed-in users open on the profile', (tester) async {
      when(() => auth.authenticated).thenReturn(true);
      await pump(tester, '/home/settings', expanded);

      expect(detail('profile'), findsOneWidget);
    });

    testWidgets('a deep link to /settings/mfa shows both panes', (
      tester,
    ) async {
      when(() => auth.authenticated).thenReturn(true);
      await pump(tester, '/home/settings/mfa', expanded);

      expect(list(), findsOneWidget);
      expect(detail('mfa'), findsOneWidget);
      // The screen under the sub-page keeps its pane empty.
      expect(find.textContaining('detail:'), findsOneWidget);
    });

    testWidgets('a signed-out deep link to /settings/mfa goes to sign in', (
      tester,
    ) async {
      await pump(tester, '/home/settings/mfa', expanded);

      expect(find.text('Signin'), findsOneWidget);
    });

    testWidgets('a row swaps the pane and back still leaves for the tab', (
      tester,
    ) async {
      await pump(tester, '/home/settings', expanded);

      await tester.tap(list());
      await tester.pumpAndSettle();
      expect(location(), '/home/settings/app-lock');
      expect(detail('app-lock'), findsOneWidget);

      router.pop();
      await tester.pumpAndSettle();
      expect(location(), '/home');
      expect(find.text('Home'), findsOneWidget);
    });

    testWidgets('swapping panes from a deep link keeps the tab below', (
      tester,
    ) async {
      when(() => auth.authenticated).thenReturn(true);
      await pump(tester, '/home/settings/mfa', expanded);

      await tester.tap(list());
      await tester.pumpAndSettle();
      expect(location(), '/home/settings/app-lock');

      var pops = 0;
      while (location() != '/home' && pops < 4) {
        router.pop();
        await tester.pumpAndSettle();
        pops++;
      }
      expect(location(), '/home');
      // replace swaps the page under the pane for the new one, so one back
      // reaches the tab; a push would need more.
      expect(pops, 1);
    });
  });

  group('crossing 840 dp', () {
    testWidgets('the width boundary is 840', (tester) async {
      await pump(tester, '/home/settings', const Size(839, 800));
      expect(find.textContaining('detail:'), findsNothing);

      tester.view.physicalSize = const Size(840, 800);
      await tester.pumpAndSettle();
      expect(detail('download'), findsOneWidget);
      expect(list(), findsOneWidget);
    });

    testWidgets('a sub-page pushed on the phone builds the detail once', (
      tester,
    ) async {
      await pump(tester, '/home/settings', phone);
      await tester.tap(list());
      await tester.pumpAndSettle();
      expect(location(), '/home/settings/app-lock');

      tester.view.physicalSize = expanded;
      await tester.pumpAndSettle();

      expect(location(), '/home/settings/app-lock');
      expect(find.byKey(const Key('field')), findsOneWidget);
      expect(find.textContaining('detail:'), findsOneWidget);
      expect(detail('app-lock'), findsOneWidget);
      expect(list(), findsOneWidget);
    });

    testWidgets('keeps the route and the sub-page state', (tester) async {
      when(() => auth.authenticated).thenReturn(true);
      await pump(tester, '/home/settings/mfa', expanded);
      await tester.enterText(find.byKey(const Key('field')), 'typed');

      tester.view.physicalSize = phone;
      await tester.pumpAndSettle();
      expect(location(), '/home/settings/mfa');
      expect(list(), findsNothing);
      expect(find.text('typed'), findsOneWidget);

      tester.view.physicalSize = expanded;
      await tester.pumpAndSettle();
      expect(location(), '/home/settings/mfa');
      expect(list(), findsOneWidget);
      expect(find.text('typed'), findsOneWidget);
    });

    testWidgets('from the screen itself: no redirect, no loop', (tester) async {
      await pump(tester, '/home/settings', phone);

      tester.view.physicalSize = expanded;
      await tester.pumpAndSettle();
      expect(location(), '/home/settings');
      expect(detail('download'), findsOneWidget);

      tester.view.physicalSize = phone;
      await tester.pumpAndSettle();
      expect(location(), '/home/settings');
      expect(find.textContaining('detail:'), findsNothing);

      router.pop();
      await tester.pumpAndSettle();
      expect(location(), '/home');
    });
  });
}
