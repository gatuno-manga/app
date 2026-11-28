import 'package:flutter/material.dart';
import 'package:gatuno/l10n/app_localizations.dart';

import '../../../../../shared/components/atoms/app_button.dart';
import '../../../../../shared/components/atoms/app_text_field.dart';

class SettingsApiForm extends StatefulWidget {
  final String initialUrl;
  final bool isLoading;
  final Future<void> Function(String) onSave;

  const SettingsApiForm({
    super.key,
    required this.initialUrl,
    required this.isLoading,
    required this.onSave,
  });

  @override
  State<SettingsApiForm> createState() => _SettingsApiFormState();
}

class _SettingsApiFormState extends State<SettingsApiForm> {
  late final TextEditingController _urlController;

  @override
  void initState() {
    super.initState();
    _urlController = TextEditingController(text: widget.initialUrl);
  }

  @override
  void dispose() {
    _urlController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context)!;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        AppTextField(
          controller: _urlController,
          label: l10n.settingsApiUrlLabel,
          hint: l10n.settingsApiUrlHint,
          keyboardType: TextInputType.url,
          enabled: !widget.isLoading,
        ),
        const SizedBox(height: 8),
        AppButton(
          text: l10n.welcomeConnect,
          isLoading: widget.isLoading,
          onPressed: () => widget.onSave(_urlController.text),
        ),
      ],
    );
  }
}
