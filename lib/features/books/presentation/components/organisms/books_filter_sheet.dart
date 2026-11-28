import 'package:flutter/material.dart';
import 'package:optional/optional.dart';
import 'package:gatuno/shared/domain/value_objects/positive_int.dart';
import 'package:gatuno/l10n/app_localizations.dart';
import '../../../../../shared/components/atoms/app_button.dart';
import '../../../domain/entities/book_page_options.dart';
import '../../../domain/entities/book_type.dart';
import '../../models/filter_option.dart';
import '../molecules/books_filter_content.dart';
import '../molecules/books_filter_header.dart';
import '../molecules/books_offline_notice.dart';

/// The advanced filters, as the body of the bottom sheet and of the side
/// sheet.
///
/// The selections are owned by the caller ([options] and [onChanged]), so the
/// same draft carries over when the window changes size class and the sheet
/// is rebuilt in the other form.
class BooksFilterSheet extends StatefulWidget {
  final BookPageOptions options;
  final ValueChanged<BookPageOptions> onChanged;
  final VoidCallback onApply;
  final VoidCallback onClear;
  final Future<List<FilterOption>> Function() loadTags;
  final Future<List<FilterOption>> Function() loadAuthors;

  /// Offline, filters run against the saved books; the sheet says so.
  final bool isOffline;

  /// In the side sheet the content fills the height and the apply button
  /// sits at the bottom; in the bottom sheet it wraps its content, at most
  /// 70% of the window tall.
  final bool fillHeight;

  const BooksFilterSheet({
    super.key,
    required this.options,
    required this.onChanged,
    required this.onApply,
    required this.onClear,
    required this.loadTags,
    required this.loadAuthors,
    this.isOffline = false,
    this.fillHeight = false,
  });

  @override
  State<BooksFilterSheet> createState() => _BooksFilterSheetState();
}

class _BooksFilterSheetState extends State<BooksFilterSheet> {
  final TextEditingController _yearController = TextEditingController();

  @override
  void initState() {
    super.initState();
    final publication = widget.options.publication;
    if (publication != null) {
      _yearController.text = publication.value.toString();
    }
  }

  @override
  void dispose() {
    _yearController.dispose();
    super.dispose();
  }

  BookPageOptions get _currentOptions => widget.options;

  void _onOperatorChanged(String? value) {
    widget.onChanged(
      _currentOptions.copyWith(publicationOperator: Optional.ofNullable(value)),
    );
  }

  void _onYearChanged(String value) {
    final parsed = int.tryParse(value);
    widget.onChanged(
      _currentOptions.copyWith(
        publication: Optional.ofNullable(
          parsed != null ? PositiveInt(parsed) : null,
        ),
      ),
    );
  }

  void _onTypeSelected(TypeBook type, bool selected) {
    final types = List<TypeBook>.from(_currentOptions.type ?? []);
    if (selected) {
      types.add(type);
    } else {
      types.remove(type);
    }
    widget.onChanged(
      _currentOptions.copyWith(type: Optional.ofNullable(types)),
    );
  }

  void _onSensitiveContentSelected(String tag, bool selected) {
    final tags = List<String>.from(_currentOptions.sensitiveContent ?? []);
    if (selected) {
      tags.add(tag);
    } else {
      tags.remove(tag);
    }
    widget.onChanged(
      _currentOptions.copyWith(sensitiveContent: Optional.ofNullable(tags)),
    );
  }

  void _onUpdate(BookPageOptions Function(BookPageOptions) change) {
    widget.onChanged(change(_currentOptions));
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context)!;

    final column = Column(
      mainAxisSize: widget.fillHeight ? MainAxisSize.max : MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        BooksFilterHeader(onClear: widget.onClear),
        const Divider(),
        if (widget.isOffline) ...[
          const BooksOfflineNotice(),
          const SizedBox(height: 8),
        ],
        Flexible(
          fit: widget.fillHeight ? FlexFit.tight : FlexFit.loose,
          child: BooksFilterContent(
            options: _currentOptions,
            yearController: _yearController,
            onOperatorChanged: _onOperatorChanged,
            onYearChanged: _onYearChanged,
            onTypeSelected: _onTypeSelected,
            onSensitiveContentSelected: _onSensitiveContentSelected,
            loadTags: widget.loadTags,
            loadAuthors: widget.loadAuthors,
            onUpdate: _onUpdate,
          ),
        ),
        const SizedBox(height: 16),
        AppButton(text: l10n.booksApplyFilters, onPressed: widget.onApply),
      ],
    );
    return ConstrainedBox(
      constraints: BoxConstraints(
        maxHeight: widget.fillHeight
            ? double.infinity
            : MediaQuery.of(context).size.height * 0.7,
      ),
      child: Container(
        padding: EdgeInsets.only(
          left: 16,
          right: 16,
          top: 16,
          bottom: MediaQuery.of(context).viewInsets.bottom + 16,
        ),
        child: column,
      ),
    );
  }
}
