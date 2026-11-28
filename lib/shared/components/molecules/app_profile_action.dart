import 'package:flutter/material.dart';

import '../../../core/image/image_loading_strategy.dart';
import '../atoms/app_avatar.dart';
import '../atoms/app_clickable_action.dart';

/// The profile slot at the end of every tab-root top bar: the user's avatar
/// (a user icon when there is no photo), or the same icon for guests.
///
/// Takes plain data; the caller reads the user and the image strategy.
class AppProfileAction extends StatelessWidget {
  final bool isGuest;

  /// Keeps a neutral circle while the profile loads.
  final bool isLoading;
  final String? imageUrl;
  final String tooltip;

  /// Loads [imageUrl] through the app's image pipeline.
  final ImageLoadingStrategy strategy;
  final VoidCallback onPressed;

  const AppProfileAction({
    super.key,
    required this.isGuest,
    required this.tooltip,
    required this.strategy,
    required this.onPressed,
    this.isLoading = false,
    this.imageUrl,
  });

  @override
  Widget build(BuildContext context) {
    // Fixed: the action sits in an unbounded Row, where Center would expand.
    return SizedBox(
      width: 48,
      height: 48,
      child: AppClickableAction(
        tooltip: tooltip,
        onPressed: onPressed,
        child: AppAvatar(
          guest: isGuest && !isLoading,
          isLoading: isLoading,
          imageUrl: imageUrl,
          strategy: strategy,
          radius: 12,
        ),
      ),
    );
  }
}
