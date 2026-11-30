import 'package:flutter/material.dart';
import 'package:gatuno/features/books/domain/value_objects/book_id.dart';
import 'package:gatuno/features/books/domain/value_objects/book_title.dart';
import 'package:gatuno/features/books/domain/value_objects/book_description.dart';
import 'package:gatuno/features/books/domain/value_objects/book_cover.dart';

import 'package:flutter_test/flutter_test.dart';
import 'package:gatuno/features/books/domain/entities/book.dart';
import 'package:gatuno/features/books/domain/entities/book_type.dart';
import 'package:gatuno/features/books/presentation/components/molecules/book_list_item.dart';
import 'package:gatuno/features/books/presentation/components/organisms/book_list.dart';
import 'package:gatuno/core/di/injection.dart';
import 'package:gatuno/core/image/dio_image_loading_strategy.dart';
import 'package:gatuno/core/image/image_loading_strategy.dart';
import 'package:gatuno/core/network/dio_client.dart';
import 'package:mocktail/mocktail.dart';
import '../../../../../helpers/pump_app.dart';
import '../../../../../helpers/window_size.dart';

class MockDioClient extends Mock implements DioClient {}

void main() {
  late MockDioClient mockDioClient;

  setUpAll(() {
    registerFallbackValue(BookId('dummy'));
  });

  setUp(() {
    mockDioClient = MockDioClient();
    if (sl.isRegistered<DioClient>()) {
      sl.unregister<DioClient>();
    }
    if (sl.isRegistered<ImageLoadingStrategy>()) {
      sl.unregister<ImageLoadingStrategy>();
    }
    sl.registerSingleton<DioClient>(mockDioClient);
    sl.registerSingleton<ImageLoadingStrategy>(
      DioImageLoadingStrategy(mockDioClient),
    );
  });

  tearDown(() {
    if (sl.isRegistered<DioClient>()) {
      sl.unregister<DioClient>();
    }
    if (sl.isRegistered<ImageLoadingStrategy>()) {
      sl.unregister<ImageLoadingStrategy>();
    }
  });

  final testBooks = List.generate(
    5,
    (i) => Book(
      id: BookId('$i'),
      title: BookTitle('Book $i'),
      description: BookDescription('Description $i'),
      cover: BookCover('cover_$i.jpg'),
      type: TypeBook.manga,
      createdAt: DateTime.now(),
      updatedAt: DateTime.now(),
    ),
  );

  testWidgets('BookListView renders all items with fixed extent', (
    tester,
  ) async {
    await tester.pumpApp(
      Scaffold(
        body: CustomScrollView(slivers: [BookListView(books: testBooks)]),
      ),
    );

    // Verify all books are present
    for (int i = 0; i < testBooks.length; i++) {
      expect(find.text('Book $i'), findsOneWidget);
    }
  });

  testWidgets('BookListView renders the footer after the items', (
    tester,
  ) async {
    await tester.pumpApp(
      Scaffold(
        body: CustomScrollView(
          slivers: [
            BookListView(
              books: testBooks.take(2).toList(),
              footer: const Text('footer'),
            ),
          ],
        ),
      ),
    );

    expect(find.text('footer'), findsOneWidget);
    expect(
      tester.getRect(find.text('footer')).top,
      greaterThan(tester.getRect(find.text('Book 1')).bottom),
    );
  });

  testWidgets('the grid puts 16 dp between columns and 24 dp at the sides', (
    tester,
  ) async {
    setWindowSize(tester, const Size(tabletPortraitWidth, 1194));
    await tester.pumpApp(
      Scaffold(
        body: CustomScrollView(
          slivers: [BookListView(books: testBooks, minRowWidth: 320)],
        ),
      ),
    );

    final first = tester.getRect(find.byType(BookListItem).at(0));
    final second = tester.getRect(find.byType(BookListItem).at(1));
    expect(first.left, 24);
    expect(second.left - first.right, 16);
    expect(second.right, 834 - 24);
  });
}
