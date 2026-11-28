import 'package:flutter/material.dart';

/// An on/off switch. Wraps Material's [Switch] so screens and molecules do
/// not build it directly.
///
/// Inside a row that already announces the switch (see `AppSwitchRow`) leave
/// [semanticLabel] null; alone, set it so a screen reader hears what it
/// controls.
class AppSwitch extends StatelessWidget {
  final bool value;

  /// Null disables the switch.
  final ValueChanged<bool>? onChanged;
  final String? semanticLabel;

  const AppSwitch({
    super.key,
    required this.value,
    required this.onChanged,
    this.semanticLabel,
  });

  @override
  Widget build(BuildContext context) {
    final label = semanticLabel;
    final control = Switch(value: value, onChanged: onChanged);
    if (label == null) return control;
    return Semantics(label: label, child: control);
  }
}
