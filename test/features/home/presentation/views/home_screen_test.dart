import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mocktail/mocktail.dart';
import 'package:gatuno/features/home/presentation/components/organisms/featured_carousel.dart';
import 'package:gatuno/shared/components/molecules/app_profile_action.dart';
import 'package:gatuno/shared/components/organisms/tab_root_profile_action.dart';
import 'package:gatuno/features/home/presentation/view_models/home_view_model.dart';
import 'package:gatuno/features/home/presentation/views/home_screen.dart';
import 'package:gatuno/features/books/domain/entities/book.dart';
import 'package:gatuno/features/books/domain/value_objects/book_id.dart';
import 'package:gatuno/features/books/domain/value_objects/book_title.dart';
import 'package:gatuno/shared/components/atoms/app_button.dart';
import 'package:gatuno/shared/components/molecules/app_cta_card.dart';
import 'package:gatuno/shared/presentation/view_models/navigation_view_model.dart';
import 'package:gatuno/shared/components/molecules/app_offline_empty_view.dart';

import '../../../../helpers/pump_app.dart';
import '../../../../helpers/test_injection.dart';

void main() {
  late MockHomeViewModel viewModel;
  late MockNavigationViewModel navigation;

  Future<void> pumpHome(WidgetTester tester, HomeState state) async {
    when(() => viewModel.stateStream).thenAnswer((_) => const Stream.empty());
    when(() => viewModel.state).thenReturn(state);
    // The profile action reads the shell's user.
    when(() => navigation.stateStream).thenAnswer((_) => const Stream.empty());
    when(() => navigation.state).thenReturn(NavigationState.initial());
    await tester.pumpApp(const HomePage());
  }

  setUp(() async {
    viewModel = MockHomeViewModel();
    navigation = MockNavigationViewModel();
    await initTestDI(homeViewModel: viewModel, navigationViewModel: navigation);
  });

  testWidgets('the top bar has the shared profile action, opening settings', (
    tester,
  ) async {
    await pumpHome(tester, HomeState.initial());

    expect(find.byType(TabRootProfileAction), findsOneWidget);
    await tester.tap(find.byType(AppProfileAction));
    await tester.pumpAndSettle();

    expect(find.text('Settings Page'), findsOneWidget);
  });

  group('links to Books', () {
    final withBooks = HomeState.initial().copyWith(
      latestUpdated: HomeBookSection(
        books: [Book(id: const BookId('a'), title: BookTitle('A'))],
      ),
    );

    testWidgets('View all on Latest Updates opens Books sorted', (
      tester,
    ) async {
      await pumpHome(tester, withBooks);
      await tester.tap(find.text('View all').first);
      await tester.pumpAndSettle();

      final text = tester.widget<Text>(find.textContaining('Books Page'));
      final query = Uri.splitQueryString(text.data!.substring(11));
      expect(query['orderBy'], 'updatedAt');
      expect(query['order'], 'desc');
      expect(int.tryParse(query['n'] ?? ''), isNotNull);
    });

    testWidgets('View all on Recently Added opens Books sorted by creation', (
      tester,
    ) async {
      await pumpHome(
        tester,
        withBooks.copyWith(
          recentlyAdded: HomeBookSection(
            books: [Book(id: const BookId('b'), title: BookTitle('B'))],
          ),
        ),
      );
      await tester.drag(find.byType(CustomScrollView), const Offset(0, -300));
      await tester.pumpAndSettle();
      await tester.tap(find.text('View all').last);
      await tester.pumpAndSettle();

      final text = tester.widget<Text>(find.textContaining('Books Page'));
      final query = Uri.splitQueryString(text.data!.substring(11));
      expect(query['orderBy'], 'createdAt');
      expect(query['order'], 'desc');
    });
  });

  group('offline', () {
    final nothingSaved = HomeState.initial().copyWith(
      isOffline: true,
      latestUpdated: const HomeBookSection(unavailableOffline: true),
      recentlyAdded: const HomeBookSection(unavailableOffline: true),
    );

    testWidgets('shows the offline empty view when nothing is saved', (
      tester,
    ) async {
      when(() => viewModel.retry()).thenAnswer((_) async {});
      await pumpHome(tester, nothingSaved);

      expect(find.byType(AppOfflineEmptyView), findsOneWidget);
      expect(find.byType(AppCtaCard), findsNothing);
      expect(find.byType(AppProfileAction), findsOneWidget);

      await tester.tap(find.byType(AppButton));
      verify(() => viewModel.retry()).called(1);
    });

    testWidgets('shows retry progress', (tester) async {
      await pumpHome(tester, nothingSaved.copyWith(isRetrying: true));

      expect(
        tester
            .widget<AppOfflineEmptyView>(find.byType(AppOfflineEmptyView))
            .isRetrying,
        isTrue,
      );
    });

    testWidgets('leaves out the header of a list with nothing saved', (
      tester,
    ) async {
      await pumpHome(
        tester,
        nothingSaved.copyWith(
          latestUpdated: HomeBookSection(
            books: [Book(id: const BookId('a'), title: BookTitle('A'))],
          ),
        ),
      );

      expect(find.byType(AppOfflineEmptyView), findsNothing);
      expect(find.text('Latest Updates'), findsOneWidget);
      expect(find.text('New on Gatuno'), findsNothing);
    });

    testWidgets('mounts the carousel only once it has books', (tester) async {
      await pumpHome(tester, HomeState.initial());
      expect(find.byType(FeaturedCarousel), findsNothing);
    });

    testWidgets('shows the carousel with the latest books', (tester) async {
      await pumpHome(
        tester,
        HomeState.initial().copyWith(
          latestUpdated: HomeBookSection(
            books: [Book(id: const BookId('a'), title: BookTitle('A'))],
          ),
        ),
      );
      expect(find.byType(FeaturedCarousel), findsOneWidget);
    });

    testWidgets('disables the call to action with a note', (tester) async {
      await pumpHome(tester, HomeState.initial().copyWith(isOffline: true));
      await tester.scrollUntilVisible(
        find.byType(AppCtaCard),
        200,
        scrollable: find.byType(Scrollable).first,
      );

      final cta = tester.widget<AppCtaCard>(find.byType(AppCtaCard));
      expect(cta.onPressed, isNull);
      expect(find.text("Available when you're back online."), findsOneWidget);
      expect(find.byType(AppOfflineEmptyView), findsNothing);
    });

    testWidgets('enables the call to action online', (tester) async {
      await pumpHome(tester, HomeState.initial());

      final cta = tester.widget<AppCtaCard>(find.byType(AppCtaCard));
      expect(cta.onPressed, isNotNull);
      expect(cta.note, isNull);
    });
  });
}
