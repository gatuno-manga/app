import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mocktail/mocktail.dart';
import 'package:provider/provider.dart';
import 'package:gatuno/features/welcome/presentation/views/welcome_screen.dart';
import 'package:gatuno/features/welcome/presentation/view_models/welcome_view_model.dart';
import '../../../../helpers/pump_app.dart';
import '../../../../helpers/test_injection.dart';

void main() {
  late MockSettingsService mockSettingsService;
  late WelcomeViewModel viewModel;

  setUp(() async {
    mockSettingsService = MockSettingsService();
    viewModel = WelcomeViewModel(mockSettingsService);

    await initTestDI(settingsService: mockSettingsService);
  });

  testWidgets('WelcomePage renders correctly', (tester) async {
    await tester.pumpApp(
      Provider<WelcomeViewModel>.value(
        value: viewModel,
        child: const WelcomePage(),
      ),
    );

    expect(find.text('Welcome to Gatuno'), findsOneWidget);
    expect(
      find.text('Please enter your server API URL to continue.'),
      findsOneWidget,
    );
    expect(find.byType(TextField), findsOneWidget);
    expect(find.text('Connect'), findsOneWidget);
  });

  testWidgets('WelcomePage calls validateAndSaveUrl when Connect is pressed', (
    tester,
  ) async {
    when(
      () => mockSettingsService.validateApiUrl(any()),
    ).thenAnswer((_) async => true);
    when(() => mockSettingsService.setApiUrl(any())).thenAnswer((_) async {});

    await tester.pumpApp(
      Provider<WelcomeViewModel>.value(
        value: viewModel,
        child: const WelcomePage(),
      ),
    );

    await tester.enterText(find.byType(TextField), 'http://test.com');
    await tester.tap(find.text('Connect'));
    await tester.pump();

    verify(
      () => mockSettingsService.validateApiUrl('http://test.com'),
    ).called(1);
  });

  for (final c in const [
    (Size(390, 844), 326.0),
    (Size(834, 1194), 416.0),
    (Size(1194, 834), 416.0),
  ]) {
    testWidgets('WelcomePage field is ${c.$2} dp wide at ${c.$1.width}', (
      tester,
    ) async {
      tester.view.physicalSize = c.$1;
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      await tester.pumpApp(
        Provider<WelcomeViewModel>.value(
          value: viewModel,
          child: const WelcomePage(),
        ),
      );
      final rect = tester.getRect(find.byType(TextField));
      expect(rect.width, c.$2);
      expect(rect.center.dx, c.$1.width / 2);
    });
  }

  testWidgets('WelcomePage keeps the typed URL across rotation', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(834, 1194);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpApp(
      Provider<WelcomeViewModel>.value(
        value: viewModel,
        child: const WelcomePage(),
      ),
    );
    await tester.enterText(find.byType(TextField), 'http://test.com');
    tester.view.physicalSize = const Size(1194, 834);
    await tester.pump();
    expect(find.text('http://test.com'), findsOneWidget);
  });
}
