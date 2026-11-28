/// A sub-page of the merged profile and settings screen. [segment] is its
/// route path under `settings`.
enum SettingsDestination {
  profile('profile'),
  download('download'),
  appLock('app-lock'),
  mfa('mfa'),
  certificates('certificates');

  final String segment;

  const SettingsDestination(this.segment);

  /// The sub-page the detail pane shows on open: the profile for signed-in
  /// users, Downloads for guests (the profile route is signed-in only).
  static SettingsDestination initial({required bool authenticated}) =>
      authenticated ? profile : download;
}
