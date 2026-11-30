import 'package:equatable/equatable.dart';

enum BooksLayoutMode { grid, list, cover }

/// How the book list is displayed; persisted per device. The list always
/// loads by infinite scroll, so there is no navigation choice.
class BooksViewPreferences extends Equatable {
  static const int minColumns = 1;
  static const int maxColumns = 4;

  final BooksLayoutMode layout;
  final int columns;

  const BooksViewPreferences({
    this.layout = BooksLayoutMode.grid,
    this.columns = 2,
  });

  BooksViewPreferences copyWith({BooksLayoutMode? layout, int? columns}) {
    return BooksViewPreferences(
      layout: layout ?? this.layout,
      columns: columns ?? this.columns,
    );
  }

  @override
  List<Object?> get props => [layout, columns];
}
