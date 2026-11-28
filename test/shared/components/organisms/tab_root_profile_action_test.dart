import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/features/users/data/models/user_model.dart';
import 'package:gatuno/features/users/domain/value_objects/sensitive_content_weight.dart';
import 'package:gatuno/features/users/domain/value_objects/user_email.dart';
import 'package:gatuno/features/users/domain/value_objects/user_id.dart';
import 'package:gatuno/features/users/domain/value_objects/user_roles.dart';
import 'package:gatuno/shared/components/atoms/app_avatar.dart';
import 'package:gatuno/shared/components/molecules/app_profile_action.dart';
import 'package:gatuno/shared/components/organisms/tab_root_profile_action.dart';
import 'package:gatuno/shared/presentation/view_models/navigation_view_model.dart';
import 'package:mocktail/mocktail.dart';

import '../../../helpers/pump_app.dart';
import '../../../helpers/test_injection.dart';

void main() {
  late MockNavigationViewModel navigation;

  setUp(() {
    navigation = MockNavigationViewModel();
  });

  Future<void> pump(WidgetTester tester, NavigationState state) async {
    await initTestDI(navigationViewModel: navigation);
    when(() => navigation.stateStream).thenAnswer((_) => const Stream.empty());
    when(() => navigation.state).thenReturn(state);
    await tester.pumpApp(
      Scaffold(appBar: AppBar(actions: const [TabRootProfileAction()])),
    );
  }

  final maria = UserModel(
    id: const UserId('1'),
    email: const UserEmail('maria@example.com'),
    roles: const UserRoles(['user']),
    maxWeightSensitiveContent: const SensitiveContentWeight(0),
    profilePictureUrl: 'http://x/a.webp',
  );

  testWidgets('shows the signed-in photo and opens settings on tap', (
    tester,
  ) async {
    await pump(tester, NavigationState(user: maria, isAuthenticated: true));

    final avatar = tester.widget<AppAvatar>(find.byType(AppAvatar));
    expect(avatar.guest, isFalse);
    expect(avatar.imageUrl, 'http://x/a.webp');
    expect(
      tester.widget<AppProfileAction>(find.byType(AppProfileAction)).tooltip,
      'Profile',
    );

    await tester.tap(find.byType(AppProfileAction));
    await tester.pumpAndSettle();
    expect(find.text('Settings Page'), findsOneWidget);
  });

  testWidgets('shows the guest icon and a sign-in label for guests', (
    tester,
  ) async {
    await pump(tester, NavigationState.initial());

    expect(tester.widget<AppAvatar>(find.byType(AppAvatar)).guest, isTrue);
    expect(
      tester.widget<AppProfileAction>(find.byType(AppProfileAction)).tooltip,
      'Sign in',
    );

    await tester.tap(find.byType(AppProfileAction));
    await tester.pumpAndSettle();
    expect(find.text('Settings Page'), findsOneWidget);
  });

  testWidgets('keeps the neutral circle while auth starts', (tester) async {
    await pump(tester, NavigationState.initial().copyWith(isLoading: true));

    final avatar = tester.widget<AppAvatar>(find.byType(AppAvatar));
    expect(avatar.isLoading, isTrue);
    expect(avatar.guest, isFalse);
  });
}
