import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/features/authentication/presentation/view_models/mfa_challenge_view_model.dart';
import 'package:gatuno/features/authentication/presentation/views/mfa_challenge_screen.dart';
import 'package:gatuno/shared/components/atoms/app_max_width.dart';

import '../../../../helpers/pump_app.dart';
import '../../../../helpers/test_injection.dart';

void main() {
  Future<void> pump(WidgetTester tester, Size size) async {
    tester.view.physicalSize = size;
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpApp(
      MfaChallengePage(
        mfaToken: 'chal',
        viewModel: MfaChallengeViewModel(MockAuthService(), 'chal'),
      ),
    );
  }

  for (final c in const [
    (Size(390, 844), 342.0),
    (Size(834, 1194), AppMaxWidth.form),
    (Size(1194, 834), AppMaxWidth.form),
  ]) {
    testWidgets('code field is ${c.$2} dp wide and centered at ${c.$1.width}', (
      tester,
    ) async {
      await pump(tester, c.$1);
      final rect = tester.getRect(find.byType(TextField));
      expect(rect.width, c.$2);
      expect(rect.center.dx, c.$1.width / 2);
    });
  }

  testWidgets('keeps the typed code across rotation', (tester) async {
    await pump(tester, const Size(834, 1194));
    await tester.enterText(find.byType(TextField), '123456');
    tester.view.physicalSize = const Size(1194, 834);
    await tester.pump();
    expect(find.text('123456'), findsOneWidget);
  });
}
