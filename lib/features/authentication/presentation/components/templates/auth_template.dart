import 'package:flutter/material.dart';
import 'package:gatuno/shared/components/atoms/app_max_width.dart';

class AuthTemplate extends StatelessWidget {
  final Widget logo;
  final Widget title;
  final Widget form;
  final VoidCallback? onBack;

  const AuthTemplate({
    super.key,
    required this.logo,
    required this.title,
    required this.form,
    this.onBack,
  });

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: onBack != null
          ? AppBar(
              leading: BackButton(onPressed: onBack),
              backgroundColor: Colors.transparent,
              elevation: 0,
            )
          : null,
      extendBodyBehindAppBar: true,
      // Edge to edge: keep the form between the system bars.
      body: SafeArea(
        child: Center(
          child: SingleChildScrollView(
            child: Center(
              // The cap includes the 24 dp side padding, as in the Figma frames.
              child: AppMaxWidth(
                child: Padding(
                  padding: const EdgeInsets.all(24.0),
                  child: Column(
                    mainAxisAlignment: MainAxisAlignment.center,
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      logo,
                      const SizedBox(height: 32),
                      title,
                      const SizedBox(height: 40),
                      form,
                    ],
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
