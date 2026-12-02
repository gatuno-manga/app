import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import 'package:go_router/go_router.dart';
import 'package:gatuno/l10n/app_localizations.dart';
import 'package:gatuno/shared/components/atoms/app_max_width.dart';
import '../view_models/welcome_view_model.dart';

class WelcomePage extends StatefulWidget {
  const WelcomePage({super.key});

  @override
  State<WelcomePage> createState() => _WelcomePageState();
}

class _WelcomePageState extends State<WelcomePage> {
  final TextEditingController _urlController = TextEditingController(
    text: 'http://localhost:3000/api',
  );

  @override
  void dispose() {
    _urlController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context)!;
    final viewModel = context.read<WelcomeViewModel>();

    return Scaffold(
      // Edge to edge: keep the column between the system bars.
      body: SafeArea(
        child: Center(
          child: SingleChildScrollView(
            child: StreamBuilder<WelcomeState>(
              stream: viewModel.stateStream,
              initialData: viewModel.state,
              builder: (context, snapshot) {
                final state = snapshot.data!;
                return AppMaxWidth(
                  child: Padding(
                    padding: const EdgeInsets.all(32),
                    child: Column(
                      mainAxisAlignment: MainAxisAlignment.center,
                      children: [
                        Icon(
                          Icons.pets,
                          size: 80,
                          color: Theme.of(context).colorScheme.primary,
                        ),
                        const SizedBox(height: 24),
                        Text(
                          l10n.welcomeTitle,
                          style: Theme.of(context).textTheme.headlineMedium
                              ?.copyWith(fontWeight: FontWeight.bold),
                        ),
                        const SizedBox(height: 8),
                        Text(
                          l10n.welcomeInstructions,
                          textAlign: TextAlign.center,
                        ),
                        const SizedBox(height: 32),
                        TextField(
                          controller: _urlController,
                          decoration: InputDecoration(
                            labelText: l10n.settingsApiUrlLabel,
                            border: const OutlineInputBorder(),
                            errorText: state.error,
                            hintText: l10n.settingsApiUrlHint,
                          ),
                          keyboardType: TextInputType.url,
                          enabled: !state.isLoading,
                        ),
                        const SizedBox(height: 24),
                        SizedBox(
                          width: double.infinity,
                          child: ElevatedButton(
                            onPressed: state.isLoading
                                ? null
                                : () async {
                                    final success = await viewModel
                                        .validateAndSaveUrl(
                                          _urlController.text,
                                        );
                                    if (success && context.mounted) {
                                      context.go('/home');
                                    }
                                  },
                            style: ElevatedButton.styleFrom(
                              padding: const EdgeInsets.symmetric(vertical: 16),
                            ),
                            child: state.isLoading
                                ? const CircularProgressIndicator()
                                : Text(l10n.welcomeConnect),
                          ),
                        ),
                      ],
                    ),
                  ),
                );
              },
            ),
          ),
        ),
      ),
    );
  }
}
