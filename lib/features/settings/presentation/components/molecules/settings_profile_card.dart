import 'package:flutter/material.dart';
import 'package:gatuno/core/theme/semantic_colors.dart';
import 'package:gatuno/core/di/injection.dart';
import 'package:gatuno/core/image/image_loading_strategy.dart';
import 'package:gatuno/shared/components/atoms/app_avatar.dart';

class SettingsProfileCard extends StatelessWidget {
  final String name;
  final String? email;

  /// Profile picture; null shows the user icon.
  final String? imageUrl;
  final VoidCallback onTap;

  /// Its page is open beside the list (list-detail layouts).
  final bool selected;

  const SettingsProfileCard({
    super.key,
    required this.name,
    this.email,
    required this.imageUrl,
    required this.onTap,
    this.selected = false,
  });

  @override
  Widget build(BuildContext context) {
    return ListTile(
      contentPadding: const EdgeInsets.symmetric(vertical: 8),
      leading: AppAvatar(
        guest: email == null,
        imageUrl: imageUrl,
        strategy: sl<ImageLoadingStrategy>(),
        radius: 28,
      ),
      title: Text(
        name,
        style: Theme.of(
          context,
        ).textTheme.titleLarge?.copyWith(fontWeight: FontWeight.bold),
      ),
      subtitle: email != null
          ? Text(
              email!,
              style: Theme.of(context).textTheme.bodySmall?.copyWith(
                color: Theme.of(context).colorScheme.onSurfaceVariant,
              ),
            )
          : null,
      trailing: const Icon(Icons.chevron_right),
      selected: selected,
      selectedTileColor: Theme.of(context).selectedSubtleColor,
      onTap: onTap,
    );
  }
}
