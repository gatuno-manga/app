import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:intl/intl.dart' as intl;

import 'app_localizations_en.dart';
import 'app_localizations_pt.dart';

// ignore_for_file: type=lint

/// Callers can lookup localized strings with an instance of AppLocalizations
/// returned by `AppLocalizations.of(context)`.
///
/// Applications need to include `AppLocalizations.delegate()` in their app's
/// `localizationDelegates` list, and the locales they support in the app's
/// `supportedLocales` list. For example:
///
/// ```dart
/// import 'l10n/app_localizations.dart';
///
/// return MaterialApp(
///   localizationsDelegates: AppLocalizations.localizationsDelegates,
///   supportedLocales: AppLocalizations.supportedLocales,
///   home: MyApplicationHome(),
/// );
/// ```
///
/// ## Update pubspec.yaml
///
/// Please make sure to update your pubspec.yaml to include the following
/// packages:
///
/// ```yaml
/// dependencies:
///   # Internationalization support.
///   flutter_localizations:
///     sdk: flutter
///   intl: any # Use the pinned version from flutter_localizations
///
///   # Rest of dependencies
/// ```
///
/// ## iOS Applications
///
/// iOS applications define key application metadata, including supported
/// locales, in an Info.plist file that is built into the application bundle.
/// To configure the locales supported by your app, you’ll need to edit this
/// file.
///
/// First, open your project’s ios/Runner.xcworkspace Xcode workspace file.
/// Then, in the Project Navigator, open the Info.plist file under the Runner
/// project’s Runner folder.
///
/// Next, select the Information Property List item, select Add Item from the
/// Editor menu, then select Localizations from the pop-up menu.
///
/// Select and expand the newly-created Localizations item then, for each
/// locale your application supports, add a new item and select the locale
/// you wish to add from the pop-up menu in the Value field. This list should
/// be consistent with the languages listed in the AppLocalizations.supportedLocales
/// property.
abstract class AppLocalizations {
  AppLocalizations(String locale)
    : localeName = intl.Intl.canonicalizedLocale(locale.toString());

  final String localeName;

  static AppLocalizations? of(BuildContext context) {
    return Localizations.of<AppLocalizations>(context, AppLocalizations);
  }

  static const LocalizationsDelegate<AppLocalizations> delegate =
      _AppLocalizationsDelegate();

  /// A list of this localizations delegate along with the default localizations
  /// delegates.
  ///
  /// Returns a list of localizations delegates containing this delegate along with
  /// GlobalMaterialLocalizations.delegate, GlobalCupertinoLocalizations.delegate,
  /// and GlobalWidgetsLocalizations.delegate.
  ///
  /// Additional delegates can be added by appending to this list in
  /// MaterialApp. This list does not have to be used at all if a custom list
  /// of delegates is preferred or required.
  static const List<LocalizationsDelegate<dynamic>> localizationsDelegates =
      <LocalizationsDelegate<dynamic>>[
        delegate,
        GlobalMaterialLocalizations.delegate,
        GlobalCupertinoLocalizations.delegate,
        GlobalWidgetsLocalizations.delegate,
      ];

  /// A list of this localizations delegate's supported locales.
  static const List<Locale> supportedLocales = <Locale>[
    Locale('en'),
    Locale('pt'),
  ];

  /// No description provided for @authSignInTitle.
  ///
  /// In en, this message translates to:
  /// **'Gatuno'**
  String get authSignInTitle;

  /// No description provided for @authSignInSubtitle.
  ///
  /// In en, this message translates to:
  /// **'Gatuno is a system developed to organize and share a personal collection of e-books on a local network.'**
  String get authSignInSubtitle;

  /// No description provided for @authSignUpTitle.
  ///
  /// In en, this message translates to:
  /// **'Join Gatuno'**
  String get authSignUpTitle;

  /// No description provided for @authEmailLabel.
  ///
  /// In en, this message translates to:
  /// **'Email'**
  String get authEmailLabel;

  /// No description provided for @authEmailError.
  ///
  /// In en, this message translates to:
  /// **'Please enter your email'**
  String get authEmailError;

  /// No description provided for @authEmailInvalid.
  ///
  /// In en, this message translates to:
  /// **'Please enter a valid email'**
  String get authEmailInvalid;

  /// No description provided for @authPasswordLabel.
  ///
  /// In en, this message translates to:
  /// **'Password'**
  String get authPasswordLabel;

  /// No description provided for @authPasswordError.
  ///
  /// In en, this message translates to:
  /// **'Please enter your password'**
  String get authPasswordError;

  /// No description provided for @authPasswordTooShort.
  ///
  /// In en, this message translates to:
  /// **'Password must be at least 8 characters long'**
  String get authPasswordTooShort;

  /// No description provided for @authPasswordNoUppercase.
  ///
  /// In en, this message translates to:
  /// **'Password must contain at least one uppercase letter'**
  String get authPasswordNoUppercase;

  /// No description provided for @authPasswordNoNumber.
  ///
  /// In en, this message translates to:
  /// **'Password must contain at least one number'**
  String get authPasswordNoNumber;

  /// No description provided for @authPasswordNoSymbol.
  ///
  /// In en, this message translates to:
  /// **'Password must contain at least one symbol'**
  String get authPasswordNoSymbol;

  /// No description provided for @authConfirmPasswordLabel.
  ///
  /// In en, this message translates to:
  /// **'Confirm Password'**
  String get authConfirmPasswordLabel;

  /// No description provided for @authConfirmPasswordError.
  ///
  /// In en, this message translates to:
  /// **'Please confirm your password'**
  String get authConfirmPasswordError;

  /// No description provided for @authPasswordsDoNotMatch.
  ///
  /// In en, this message translates to:
  /// **'Passwords do not match'**
  String get authPasswordsDoNotMatch;

  /// No description provided for @authSignInButton.
  ///
  /// In en, this message translates to:
  /// **'SIGN IN'**
  String get authSignInButton;

  /// No description provided for @authSignUpButton.
  ///
  /// In en, this message translates to:
  /// **'SIGN UP'**
  String get authSignUpButton;

  /// No description provided for @authCreateAccountButton.
  ///
  /// In en, this message translates to:
  /// **'CREATE ACCOUNT'**
  String get authCreateAccountButton;

  /// No description provided for @authDoNotHaveAccount.
  ///
  /// In en, this message translates to:
  /// **'Don\'t have an account? Sign Up'**
  String get authDoNotHaveAccount;

  /// No description provided for @authAlreadyHaveAccount.
  ///
  /// In en, this message translates to:
  /// **'Already have an account? Sign In'**
  String get authAlreadyHaveAccount;

  /// No description provided for @homeTitle.
  ///
  /// In en, this message translates to:
  /// **'Home'**
  String get homeTitle;

  /// No description provided for @homeFeaturedReadNow.
  ///
  /// In en, this message translates to:
  /// **'Read now'**
  String get homeFeaturedReadNow;

  /// No description provided for @homeContinueReadingTitle.
  ///
  /// In en, this message translates to:
  /// **'Continue reading'**
  String get homeContinueReadingTitle;

  /// No description provided for @homeLatestUpdatesTitle.
  ///
  /// In en, this message translates to:
  /// **'Latest Updates'**
  String get homeLatestUpdatesTitle;

  /// No description provided for @homeRecentlyAddedTitle.
  ///
  /// In en, this message translates to:
  /// **'New on Gatuno'**
  String get homeRecentlyAddedTitle;

  /// No description provided for @homeViewAll.
  ///
  /// In en, this message translates to:
  /// **'View all'**
  String get homeViewAll;

  /// No description provided for @booksTitle.
  ///
  /// In en, this message translates to:
  /// **'Books'**
  String get booksTitle;

  /// No description provided for @booksSearchHint.
  ///
  /// In en, this message translates to:
  /// **'Search books...'**
  String get booksSearchHint;

  /// No description provided for @booksSearchClear.
  ///
  /// In en, this message translates to:
  /// **'Clear search'**
  String get booksSearchClear;

  /// No description provided for @booksFilterTitle.
  ///
  /// In en, this message translates to:
  /// **'Filters'**
  String get booksFilterTitle;

  /// No description provided for @booksApplyFilters.
  ///
  /// In en, this message translates to:
  /// **'Apply'**
  String get booksApplyFilters;

  /// No description provided for @booksClearFilters.
  ///
  /// In en, this message translates to:
  /// **'Clear'**
  String get booksClearFilters;

  /// No description provided for @booksPublicationYear.
  ///
  /// In en, this message translates to:
  /// **'Publication Year'**
  String get booksPublicationYear;

  /// No description provided for @booksTypes.
  ///
  /// In en, this message translates to:
  /// **'Types'**
  String get booksTypes;

  /// No description provided for @booksSensitiveContent.
  ///
  /// In en, this message translates to:
  /// **'Sensitive Content'**
  String get booksSensitiveContent;

  /// No description provided for @booksTags.
  ///
  /// In en, this message translates to:
  /// **'Tags'**
  String get booksTags;

  /// No description provided for @booksIncludedTags.
  ///
  /// In en, this message translates to:
  /// **'Included Tags'**
  String get booksIncludedTags;

  /// No description provided for @booksExcludedTags.
  ///
  /// In en, this message translates to:
  /// **'Excluded Tags'**
  String get booksExcludedTags;

  /// No description provided for @booksAuthors.
  ///
  /// In en, this message translates to:
  /// **'Authors'**
  String get booksAuthors;

  /// No description provided for @booksFilterAdd.
  ///
  /// In en, this message translates to:
  /// **'Add'**
  String get booksFilterAdd;

  /// No description provided for @booksFilterSearchHint.
  ///
  /// In en, this message translates to:
  /// **'Search...'**
  String get booksFilterSearchHint;

  /// No description provided for @booksFilterNoOptions.
  ///
  /// In en, this message translates to:
  /// **'No options found'**
  String get booksFilterNoOptions;

  /// No description provided for @booksFilterLoadError.
  ///
  /// In en, this message translates to:
  /// **'Could not load options'**
  String get booksFilterLoadError;

  /// No description provided for @booksFilterRetry.
  ///
  /// In en, this message translates to:
  /// **'Try again'**
  String get booksFilterRetry;

  /// No description provided for @booksFilterDone.
  ///
  /// In en, this message translates to:
  /// **'Done'**
  String get booksFilterDone;

  /// No description provided for @booksFilterLogicAll.
  ///
  /// In en, this message translates to:
  /// **'All'**
  String get booksFilterLogicAll;

  /// No description provided for @booksFilterLogicAny.
  ///
  /// In en, this message translates to:
  /// **'Any'**
  String get booksFilterLogicAny;

  /// No description provided for @booksOperatorBefore.
  ///
  /// In en, this message translates to:
  /// **'Before'**
  String get booksOperatorBefore;

  /// No description provided for @booksOperatorBeforeEqual.
  ///
  /// In en, this message translates to:
  /// **'Before or Equal to'**
  String get booksOperatorBeforeEqual;

  /// No description provided for @booksOperatorAfter.
  ///
  /// In en, this message translates to:
  /// **'After'**
  String get booksOperatorAfter;

  /// No description provided for @booksOperatorAfterEqual.
  ///
  /// In en, this message translates to:
  /// **'After or Equal to'**
  String get booksOperatorAfterEqual;

  /// No description provided for @booksOperatorEqual.
  ///
  /// In en, this message translates to:
  /// **'Equal'**
  String get booksOperatorEqual;

  /// No description provided for @bookTypeManga.
  ///
  /// In en, this message translates to:
  /// **'Manga'**
  String get bookTypeManga;

  /// No description provided for @bookTypeManhwa.
  ///
  /// In en, this message translates to:
  /// **'Manhwa'**
  String get bookTypeManhwa;

  /// No description provided for @bookTypeManhua.
  ///
  /// In en, this message translates to:
  /// **'Manhua'**
  String get bookTypeManhua;

  /// No description provided for @bookTypeBook.
  ///
  /// In en, this message translates to:
  /// **'Book'**
  String get bookTypeBook;

  /// No description provided for @bookTypeOther.
  ///
  /// In en, this message translates to:
  /// **'Other'**
  String get bookTypeOther;

  /// No description provided for @bookTypeUnknown.
  ///
  /// In en, this message translates to:
  /// **'Unknown'**
  String get bookTypeUnknown;

  /// No description provided for @booksUnknownAuthor.
  ///
  /// In en, this message translates to:
  /// **'Unknown Author'**
  String get booksUnknownAuthor;

  /// No description provided for @booksNoBooksFound.
  ///
  /// In en, this message translates to:
  /// **'No books found'**
  String get booksNoBooksFound;

  /// No description provided for @booksOfflineNotice.
  ///
  /// In en, this message translates to:
  /// **'Showing books saved on this device.'**
  String get booksOfflineNotice;

  /// No description provided for @booksOfflineFiltersNotice.
  ///
  /// In en, this message translates to:
  /// **'Some filters may hide books that haven\'t been opened yet.'**
  String get booksOfflineFiltersNotice;

  /// No description provided for @booksOfflinePagingPaused.
  ///
  /// In en, this message translates to:
  /// **'Pull to refresh to see the books saved on this device.'**
  String get booksOfflinePagingPaused;

  /// No description provided for @booksOfflineRefreshAction.
  ///
  /// In en, this message translates to:
  /// **'show the books saved on this device'**
  String get booksOfflineRefreshAction;

  /// No description provided for @booksOfflineNoMatch.
  ///
  /// In en, this message translates to:
  /// **'No saved books match. Try clearing filters or reconnecting.'**
  String get booksOfflineNoMatch;

  /// No description provided for @booksOfflineEndOfList.
  ///
  /// In en, this message translates to:
  /// **'End of the books saved on this device'**
  String get booksOfflineEndOfList;

  /// No description provided for @booksFilterOfflineNotSaved.
  ///
  /// In en, this message translates to:
  /// **'These options aren\'t saved on this device yet. They load once the server is reachable again.'**
  String get booksFilterOfflineNotSaved;

  /// No description provided for @booksNoChaptersFound.
  ///
  /// In en, this message translates to:
  /// **'No chapters found'**
  String get booksNoChaptersFound;

  /// No description provided for @booksChapterCount.
  ///
  /// In en, this message translates to:
  /// **'Chapters'**
  String get booksChapterCount;

  /// No description provided for @booksChapterLabel.
  ///
  /// In en, this message translates to:
  /// **'Chapter {index}'**
  String booksChapterLabel(String index);

  /// No description provided for @booksSortTitle.
  ///
  /// In en, this message translates to:
  /// **'Sort'**
  String get booksSortTitle;

  /// No description provided for @booksSortMostRecentAdded.
  ///
  /// In en, this message translates to:
  /// **'Most Recent Added'**
  String get booksSortMostRecentAdded;

  /// No description provided for @booksSortOldestAdded.
  ///
  /// In en, this message translates to:
  /// **'Oldest Added'**
  String get booksSortOldestAdded;

  /// No description provided for @booksSortAlphabeticalAZ.
  ///
  /// In en, this message translates to:
  /// **'Alphabetical A-Z'**
  String get booksSortAlphabeticalAZ;

  /// No description provided for @booksSortAlphabeticalZA.
  ///
  /// In en, this message translates to:
  /// **'Alphabetical Z-A'**
  String get booksSortAlphabeticalZA;

  /// No description provided for @booksSortMostRecentUpdate.
  ///
  /// In en, this message translates to:
  /// **'Most Recent Update'**
  String get booksSortMostRecentUpdate;

  /// No description provided for @booksSortOldestUpdate.
  ///
  /// In en, this message translates to:
  /// **'Oldest Update'**
  String get booksSortOldestUpdate;

  /// No description provided for @booksSortMostRecentPublished.
  ///
  /// In en, this message translates to:
  /// **'Most Recent Published'**
  String get booksSortMostRecentPublished;

  /// No description provided for @booksSortOldestPublished.
  ///
  /// In en, this message translates to:
  /// **'Oldest Published'**
  String get booksSortOldestPublished;

  /// No description provided for @booksViewOptions.
  ///
  /// In en, this message translates to:
  /// **'View options'**
  String get booksViewOptions;

  /// No description provided for @booksViewGrid.
  ///
  /// In en, this message translates to:
  /// **'Grid'**
  String get booksViewGrid;

  /// No description provided for @booksViewList.
  ///
  /// In en, this message translates to:
  /// **'List'**
  String get booksViewList;

  /// No description provided for @booksViewCover.
  ///
  /// In en, this message translates to:
  /// **'Covers'**
  String get booksViewCover;

  /// No description provided for @booksLoadMoreError.
  ///
  /// In en, this message translates to:
  /// **'Could not load more books'**
  String get booksLoadMoreError;

  /// No description provided for @booksFilterRemove.
  ///
  /// In en, this message translates to:
  /// **'Remove filter {name}'**
  String booksFilterRemove(String name);

  /// No description provided for @booksFilterExcluded.
  ///
  /// In en, this message translates to:
  /// **'Not {name}'**
  String booksFilterExcluded(String name);

  /// No description provided for @booksViewColumns.
  ///
  /// In en, this message translates to:
  /// **'Columns'**
  String get booksViewColumns;

  /// No description provided for @scrapingStatusReady.
  ///
  /// In en, this message translates to:
  /// **'Ready'**
  String get scrapingStatusReady;

  /// No description provided for @scrapingStatusProcess.
  ///
  /// In en, this message translates to:
  /// **'Processing'**
  String get scrapingStatusProcess;

  /// No description provided for @scrapingStatusError.
  ///
  /// In en, this message translates to:
  /// **'Error'**
  String get scrapingStatusError;

  /// No description provided for @scrapingStatusProcessWarning.
  ///
  /// In en, this message translates to:
  /// **'This chapter is still being processed and is not yet available for reading.'**
  String get scrapingStatusProcessWarning;

  /// No description provided for @scrapingStatusErrorWarning.
  ///
  /// In en, this message translates to:
  /// **'This chapter encountered an error during processing and cannot be read.'**
  String get scrapingStatusErrorWarning;

  /// No description provided for @booksStartReading.
  ///
  /// In en, this message translates to:
  /// **'Start Reading'**
  String get booksStartReading;

  /// No description provided for @booksContinueReading.
  ///
  /// In en, this message translates to:
  /// **'Continue Reading'**
  String get booksContinueReading;

  /// No description provided for @homeWelcome.
  ///
  /// In en, this message translates to:
  /// **'Welcome to Gatuno!'**
  String get homeWelcome;

  /// No description provided for @homeProfile.
  ///
  /// In en, this message translates to:
  /// **'Profile'**
  String get homeProfile;

  /// No description provided for @homeSignIn.
  ///
  /// In en, this message translates to:
  /// **'Sign in'**
  String get homeSignIn;

  /// No description provided for @userMeTitle.
  ///
  /// In en, this message translates to:
  /// **'My Profile'**
  String get userMeTitle;

  /// No description provided for @userMeSensitiveContent.
  ///
  /// In en, this message translates to:
  /// **'Sensitive Content'**
  String get userMeSensitiveContent;

  /// No description provided for @userMeSensitiveContentDesc.
  ///
  /// In en, this message translates to:
  /// **'Show books with sensitive content'**
  String get userMeSensitiveContentDesc;

  /// No description provided for @settingsTitle.
  ///
  /// In en, this message translates to:
  /// **'Settings'**
  String get settingsTitle;

  /// No description provided for @settingsThemeTitle.
  ///
  /// In en, this message translates to:
  /// **'Theme'**
  String get settingsThemeTitle;

  /// No description provided for @settingsThemeSystem.
  ///
  /// In en, this message translates to:
  /// **'System'**
  String get settingsThemeSystem;

  /// No description provided for @settingsThemeLight.
  ///
  /// In en, this message translates to:
  /// **'Light'**
  String get settingsThemeLight;

  /// No description provided for @settingsThemeDark.
  ///
  /// In en, this message translates to:
  /// **'Dark'**
  String get settingsThemeDark;

  /// No description provided for @settingsThemeTrueDark.
  ///
  /// In en, this message translates to:
  /// **'True dark'**
  String get settingsThemeTrueDark;

  /// No description provided for @settingsThemeDracula.
  ///
  /// In en, this message translates to:
  /// **'Dracula'**
  String get settingsThemeDracula;

  /// No description provided for @settingsThemeSlate.
  ///
  /// In en, this message translates to:
  /// **'Slate'**
  String get settingsThemeSlate;

  /// No description provided for @settingsGeneralSection.
  ///
  /// In en, this message translates to:
  /// **'General'**
  String get settingsGeneralSection;

  /// No description provided for @settingsReadingSection.
  ///
  /// In en, this message translates to:
  /// **'Reading'**
  String get settingsReadingSection;

  /// No description provided for @settingsApiSection.
  ///
  /// In en, this message translates to:
  /// **'API Configuration'**
  String get settingsApiSection;

  /// No description provided for @settingsApiUrlLabel.
  ///
  /// In en, this message translates to:
  /// **'API Base URL'**
  String get settingsApiUrlLabel;

  /// No description provided for @settingsApiUrlHint.
  ///
  /// In en, this message translates to:
  /// **'http://your-api.com/api'**
  String get settingsApiUrlHint;

  /// No description provided for @settingsApiUrlSuccess.
  ///
  /// In en, this message translates to:
  /// **'API URL updated successfully'**
  String get settingsApiUrlSuccess;

  /// No description provided for @settingsApiUrlError.
  ///
  /// In en, this message translates to:
  /// **'Error updating API URL'**
  String get settingsApiUrlError;

  /// No description provided for @settingsServerChangeTitle.
  ///
  /// In en, this message translates to:
  /// **'Change server?'**
  String get settingsServerChangeTitle;

  /// No description provided for @settingsServerChangeBody.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{The 1 chapter in your downloads ({size}) will be deleted, and the offline library saved on this device will be cleared.} other{The {count} chapters in your downloads ({size}) will be deleted, and the offline library saved on this device will be cleared.}}'**
  String settingsServerChangeBody(int count, String size);

  /// No description provided for @settingsServerChangeBodyUnknown.
  ///
  /// In en, this message translates to:
  /// **'The downloads and the offline library saved on this device will be deleted.'**
  String get settingsServerChangeBodyUnknown;

  /// No description provided for @settingsServerChangeConfirm.
  ///
  /// In en, this message translates to:
  /// **'Switch and delete'**
  String get settingsServerChangeConfirm;

  /// No description provided for @settingsAllowedUrlsSection.
  ///
  /// In en, this message translates to:
  /// **'Allowed Bad Certificates'**
  String get settingsAllowedUrlsSection;

  /// No description provided for @settingsAddUrlLabel.
  ///
  /// In en, this message translates to:
  /// **'Add URL'**
  String get settingsAddUrlLabel;

  /// No description provided for @settingsAddUrlHint.
  ///
  /// In en, this message translates to:
  /// **'https://example.com'**
  String get settingsAddUrlHint;

  /// No description provided for @settingsRemoveUrl.
  ///
  /// In en, this message translates to:
  /// **'Remove'**
  String get settingsRemoveUrl;

  /// No description provided for @settingsCertificatesSection.
  ///
  /// In en, this message translates to:
  /// **'Certificates'**
  String get settingsCertificatesSection;

  /// No description provided for @settingsCertificatesDesc.
  ///
  /// In en, this message translates to:
  /// **'Manage trusted and ignored certificates'**
  String get settingsCertificatesDesc;

  /// No description provided for @settingsDownloadsSection.
  ///
  /// In en, this message translates to:
  /// **'Downloads'**
  String get settingsDownloadsSection;

  /// No description provided for @settingsDownloadNetwork.
  ///
  /// In en, this message translates to:
  /// **'Download network'**
  String get settingsDownloadNetwork;

  /// No description provided for @settingsDownloadNetworkDesc.
  ///
  /// In en, this message translates to:
  /// **'Choose when to download each book type'**
  String get settingsDownloadNetworkDesc;

  /// No description provided for @settingsDownloadTitle.
  ///
  /// In en, this message translates to:
  /// **'Downloads'**
  String get settingsDownloadTitle;

  /// No description provided for @settingsDownloadWifiOnly.
  ///
  /// In en, this message translates to:
  /// **'Wi-Fi only'**
  String get settingsDownloadWifiOnly;

  /// No description provided for @settingsDownloadWifiAndMobile.
  ///
  /// In en, this message translates to:
  /// **'Wi-Fi and data'**
  String get settingsDownloadWifiAndMobile;

  /// No description provided for @settingsDownloadOtherHint.
  ///
  /// In en, this message translates to:
  /// **'Includes books with no type'**
  String get settingsDownloadOtherHint;

  /// No description provided for @settingsDownloadNetworkNotice.
  ///
  /// In en, this message translates to:
  /// **'When you switch to Wi-Fi only, downloads in progress on mobile data pause until there is Wi-Fi, and files that were halfway start over. Changes apply right away.'**
  String get settingsDownloadNetworkNotice;

  /// No description provided for @settingsDownloadSaveError.
  ///
  /// In en, this message translates to:
  /// **'Could not save. The previous rule was kept.'**
  String get settingsDownloadSaveError;

  /// No description provided for @settingsDiagnosticsSection.
  ///
  /// In en, this message translates to:
  /// **'Diagnostics'**
  String get settingsDiagnosticsSection;

  /// No description provided for @settingsExportLogs.
  ///
  /// In en, this message translates to:
  /// **'Export Logs'**
  String get settingsExportLogs;

  /// No description provided for @settingsExportLogsDesc.
  ///
  /// In en, this message translates to:
  /// **'Share the app log file'**
  String get settingsExportLogsDesc;

  /// No description provided for @settingsOpenLogs.
  ///
  /// In en, this message translates to:
  /// **'Open Logs'**
  String get settingsOpenLogs;

  /// No description provided for @settingsOpenLogsDesc.
  ///
  /// In en, this message translates to:
  /// **'View logs on this device'**
  String get settingsOpenLogsDesc;

  /// No description provided for @certTrustDialogTitle.
  ///
  /// In en, this message translates to:
  /// **'Untrusted Certificate'**
  String get certTrustDialogTitle;

  /// No description provided for @certTrustDialogMessage.
  ///
  /// In en, this message translates to:
  /// **'The server at {name} is using an untrusted certificate. Do you want to trust it and continue?'**
  String certTrustDialogMessage(String name);

  /// No description provided for @certTrustDialogTrust.
  ///
  /// In en, this message translates to:
  /// **'Trust'**
  String get certTrustDialogTrust;

  /// No description provided for @certTrustDialogIgnore.
  ///
  /// In en, this message translates to:
  /// **'Ignore'**
  String get certTrustDialogIgnore;

  /// No description provided for @certTrustedTab.
  ///
  /// In en, this message translates to:
  /// **'Trusted'**
  String get certTrustedTab;

  /// No description provided for @certIgnoredTab.
  ///
  /// In en, this message translates to:
  /// **'Ignored'**
  String get certIgnoredTab;

  /// No description provided for @certAddTitle.
  ///
  /// In en, this message translates to:
  /// **'Add Certificate'**
  String get certAddTitle;

  /// No description provided for @certAddLabel.
  ///
  /// In en, this message translates to:
  /// **'Name'**
  String get certAddLabel;

  /// No description provided for @certAddHint.
  ///
  /// In en, this message translates to:
  /// **'api.example.com'**
  String get certAddHint;

  /// No description provided for @certAddPemLabel.
  ///
  /// In en, this message translates to:
  /// **'Certificate (PEM)'**
  String get certAddPemLabel;

  /// No description provided for @certAddFileButton.
  ///
  /// In en, this message translates to:
  /// **'Select PEM File'**
  String get certAddFileButton;

  /// No description provided for @certEmptyTrusted.
  ///
  /// In en, this message translates to:
  /// **'No trusted certificates yet.'**
  String get certEmptyTrusted;

  /// No description provided for @certEmptyIgnored.
  ///
  /// In en, this message translates to:
  /// **'No ignored certificates yet.'**
  String get certEmptyIgnored;

  /// No description provided for @certFingerprintLabel.
  ///
  /// In en, this message translates to:
  /// **'Fingerprint: {fingerprint}'**
  String certFingerprintLabel(String fingerprint);

  /// No description provided for @certDeleteConfirm.
  ///
  /// In en, this message translates to:
  /// **'Are you sure you want to remove this certificate?'**
  String get certDeleteConfirm;

  /// No description provided for @certErrorInvalidFormat.
  ///
  /// In en, this message translates to:
  /// **'Invalid certificate format.'**
  String get certErrorInvalidFormat;

  /// No description provided for @certErrorFileMissing.
  ///
  /// In en, this message translates to:
  /// **'Certificate file is missing or unreadable.'**
  String get certErrorFileMissing;

  /// No description provided for @certErrorDecoding.
  ///
  /// In en, this message translates to:
  /// **'Failed to decode certificate file.'**
  String get certErrorDecoding;

  /// No description provided for @certErrorEmptyFingerprint.
  ///
  /// In en, this message translates to:
  /// **'Failed to calculate certificate fingerprint.'**
  String get certErrorEmptyFingerprint;

  /// No description provided for @certErrorUnknown.
  ///
  /// In en, this message translates to:
  /// **'An unexpected error occurred while adding the certificate.'**
  String get certErrorUnknown;

  /// No description provided for @welcomeTitle.
  ///
  /// In en, this message translates to:
  /// **'Welcome to Gatuno'**
  String get welcomeTitle;

  /// No description provided for @welcomeInstructions.
  ///
  /// In en, this message translates to:
  /// **'Please enter your server API URL to continue.'**
  String get welcomeInstructions;

  /// No description provided for @welcomeConnect.
  ///
  /// In en, this message translates to:
  /// **'Connect'**
  String get welcomeConnect;

  /// No description provided for @commonLogout.
  ///
  /// In en, this message translates to:
  /// **'Sign Out'**
  String get commonLogout;

  /// No description provided for @commonLogoLabel.
  ///
  /// In en, this message translates to:
  /// **'Gatuno'**
  String get commonLogoLabel;

  /// No description provided for @commonLoading.
  ///
  /// In en, this message translates to:
  /// **'Loading...'**
  String get commonLoading;

  /// No description provided for @commonGuest.
  ///
  /// In en, this message translates to:
  /// **'Guest'**
  String get commonGuest;

  /// No description provided for @commonDelete.
  ///
  /// In en, this message translates to:
  /// **'Delete'**
  String get commonDelete;

  /// No description provided for @commonCancel.
  ///
  /// In en, this message translates to:
  /// **'Cancel'**
  String get commonCancel;

  /// No description provided for @errorTitle.
  ///
  /// In en, this message translates to:
  /// **'Something went wrong'**
  String get errorTitle;

  /// No description provided for @errorMessage.
  ///
  /// In en, this message translates to:
  /// **'An unexpected error occurred.'**
  String get errorMessage;

  /// No description provided for @errorRetry.
  ///
  /// In en, this message translates to:
  /// **'Retry'**
  String get errorRetry;

  /// No description provided for @errorBack.
  ///
  /// In en, this message translates to:
  /// **'Go Back'**
  String get errorBack;

  /// No description provided for @commonPrevious.
  ///
  /// In en, this message translates to:
  /// **'Previous'**
  String get commonPrevious;

  /// No description provided for @commonNext.
  ///
  /// In en, this message translates to:
  /// **'Next'**
  String get commonNext;

  /// No description provided for @commonPage.
  ///
  /// In en, this message translates to:
  /// **'Page {page}'**
  String commonPage(int page);

  /// No description provided for @commonPageOf.
  ///
  /// In en, this message translates to:
  /// **'Page {current} of {total}'**
  String commonPageOf(int current, int total);

  /// No description provided for @readingDeferredDocumentMessage.
  ///
  /// In en, this message translates to:
  /// **'PDF and EPUB support is coming soon.'**
  String get readingDeferredDocumentMessage;

  /// No description provided for @readingPageProgress.
  ///
  /// In en, this message translates to:
  /// **'Page {current} of {total} · {percent}%'**
  String readingPageProgress(int current, int total, int percent);

  /// No description provided for @readingBarPrevious.
  ///
  /// In en, this message translates to:
  /// **'Previous'**
  String get readingBarPrevious;

  /// No description provided for @readingBarNext.
  ///
  /// In en, this message translates to:
  /// **'Next'**
  String get readingBarNext;

  /// No description provided for @readingNextChapter.
  ///
  /// In en, this message translates to:
  /// **'Next Chapter'**
  String get readingNextChapter;

  /// No description provided for @readingPreviousChapter.
  ///
  /// In en, this message translates to:
  /// **'Previous Chapter'**
  String get readingPreviousChapter;

  /// No description provided for @readingPreviousChapterNotDownloaded.
  ///
  /// In en, this message translates to:
  /// **'Previous Chapter (not downloaded)'**
  String get readingPreviousChapterNotDownloaded;

  /// No description provided for @readingNextChapterNotDownloaded.
  ///
  /// In en, this message translates to:
  /// **'Next Chapter (not downloaded)'**
  String get readingNextChapterNotDownloaded;

  /// No description provided for @readingStillOffline.
  ///
  /// In en, this message translates to:
  /// **'Still offline.'**
  String get readingStillOffline;

  /// No description provided for @readingFinished.
  ///
  /// In en, this message translates to:
  /// **'You\'ve reached the end of this chapter.'**
  String get readingFinished;

  /// No description provided for @readingSettingsTitle.
  ///
  /// In en, this message translates to:
  /// **'Reading settings'**
  String get readingSettingsTitle;

  /// No description provided for @readingSettingsAction.
  ///
  /// In en, this message translates to:
  /// **'Settings'**
  String get readingSettingsAction;

  /// No description provided for @readingThemeTitle.
  ///
  /// In en, this message translates to:
  /// **'Reading theme'**
  String get readingThemeTitle;

  /// No description provided for @readingThemeStandard.
  ///
  /// In en, this message translates to:
  /// **'Default'**
  String get readingThemeStandard;

  /// No description provided for @readingThemeSepia.
  ///
  /// In en, this message translates to:
  /// **'Sepia'**
  String get readingThemeSepia;

  /// No description provided for @readingThemeCream.
  ///
  /// In en, this message translates to:
  /// **'Cream'**
  String get readingThemeCream;

  /// No description provided for @readingThemeHighContrast.
  ///
  /// In en, this message translates to:
  /// **'High contrast'**
  String get readingThemeHighContrast;

  /// No description provided for @readingFontFamily.
  ///
  /// In en, this message translates to:
  /// **'Font'**
  String get readingFontFamily;

  /// No description provided for @readingFontFamilyDesc.
  ///
  /// In en, this message translates to:
  /// **'Text family'**
  String get readingFontFamilyDesc;

  /// No description provided for @readingFontSerif.
  ///
  /// In en, this message translates to:
  /// **'Serif'**
  String get readingFontSerif;

  /// No description provided for @readingFontSans.
  ///
  /// In en, this message translates to:
  /// **'Sans-serif'**
  String get readingFontSans;

  /// No description provided for @readingFontLexend.
  ///
  /// In en, this message translates to:
  /// **'Lexend'**
  String get readingFontLexend;

  /// No description provided for @readingFontAtkinson.
  ///
  /// In en, this message translates to:
  /// **'Atkinson Hyperlegible'**
  String get readingFontAtkinson;

  /// No description provided for @readingFontOpenDyslexic.
  ///
  /// In en, this message translates to:
  /// **'OpenDyslexic'**
  String get readingFontOpenDyslexic;

  /// No description provided for @readingFontSize.
  ///
  /// In en, this message translates to:
  /// **'Font size ({size}px)'**
  String readingFontSize(int size);

  /// No description provided for @readingFontSizeDesc.
  ///
  /// In en, this message translates to:
  /// **'A- / A+'**
  String get readingFontSizeDesc;

  /// No description provided for @readingDecreaseFontSize.
  ///
  /// In en, this message translates to:
  /// **'Decrease font size'**
  String get readingDecreaseFontSize;

  /// No description provided for @readingIncreaseFontSize.
  ///
  /// In en, this message translates to:
  /// **'Increase font size'**
  String get readingIncreaseFontSize;

  /// No description provided for @readingLineHeight.
  ///
  /// In en, this message translates to:
  /// **'Line spacing ({value})'**
  String readingLineHeight(double value);

  /// No description provided for @readingLineHeightDesc.
  ///
  /// In en, this message translates to:
  /// **'Distance between lines'**
  String get readingLineHeightDesc;

  /// No description provided for @readingDecreaseLineHeight.
  ///
  /// In en, this message translates to:
  /// **'Decrease line spacing'**
  String get readingDecreaseLineHeight;

  /// No description provided for @readingIncreaseLineHeight.
  ///
  /// In en, this message translates to:
  /// **'Increase line spacing'**
  String get readingIncreaseLineHeight;

  /// No description provided for @readingAlignment.
  ///
  /// In en, this message translates to:
  /// **'Alignment'**
  String get readingAlignment;

  /// No description provided for @readingAlignmentDesc.
  ///
  /// In en, this message translates to:
  /// **'Left, center or justified'**
  String get readingAlignmentDesc;

  /// No description provided for @readingAlignLeft.
  ///
  /// In en, this message translates to:
  /// **'Left'**
  String get readingAlignLeft;

  /// No description provided for @readingAlignCenter.
  ///
  /// In en, this message translates to:
  /// **'Center'**
  String get readingAlignCenter;

  /// No description provided for @readingAlignJustify.
  ///
  /// In en, this message translates to:
  /// **'Justified'**
  String get readingAlignJustify;

  /// No description provided for @booksDocumentFormat.
  ///
  /// In en, this message translates to:
  /// **'Format: {format}'**
  String booksDocumentFormat(String format);

  /// No description provided for @booksUnknownFormat.
  ///
  /// In en, this message translates to:
  /// **'Unknown'**
  String get booksUnknownFormat;

  /// No description provided for @bookRequestsTitle.
  ///
  /// In en, this message translates to:
  /// **'Book Requests'**
  String get bookRequestsTitle;

  /// No description provided for @bookRequestsEmpty.
  ///
  /// In en, this message translates to:
  /// **'No requests found.'**
  String get bookRequestsEmpty;

  /// No description provided for @bookRequestsCreateTitle.
  ///
  /// In en, this message translates to:
  /// **'New Request'**
  String get bookRequestsCreateTitle;

  /// No description provided for @bookRequestsFormTitle.
  ///
  /// In en, this message translates to:
  /// **'Book Title'**
  String get bookRequestsFormTitle;

  /// No description provided for @bookRequestsFormAuthor.
  ///
  /// In en, this message translates to:
  /// **'Author'**
  String get bookRequestsFormAuthor;

  /// No description provided for @bookRequestsFormSubmit.
  ///
  /// In en, this message translates to:
  /// **'Submit Request'**
  String get bookRequestsFormSubmit;

  /// No description provided for @bookRequestsSuccess.
  ///
  /// In en, this message translates to:
  /// **'Request created successfully!'**
  String get bookRequestsSuccess;

  /// No description provided for @homeCtaTitle.
  ///
  /// In en, this message translates to:
  /// **'Can\'t find what you\'re looking for?'**
  String get homeCtaTitle;

  /// No description provided for @homeCtaDescription.
  ///
  /// In en, this message translates to:
  /// **'Request a new book to be added to our collection. We\'ll review it as soon as possible.'**
  String get homeCtaDescription;

  /// No description provided for @bookRequestsFormUrl.
  ///
  /// In en, this message translates to:
  /// **'URL'**
  String get bookRequestsFormUrl;

  /// No description provided for @bookRequestsFormReason.
  ///
  /// In en, this message translates to:
  /// **'Reason (optional)'**
  String get bookRequestsFormReason;

  /// No description provided for @homeCtaSignInButton.
  ///
  /// In en, this message translates to:
  /// **'Sign In to Request'**
  String get homeCtaSignInButton;

  /// Under the home call-to-action card while offline, explaining why its button is disabled.
  ///
  /// In en, this message translates to:
  /// **'Available when you\'re back online.'**
  String get homeCtaOfflineNote;

  /// No description provided for @bookRequestsFormTitleRequired.
  ///
  /// In en, this message translates to:
  /// **'Please enter a title'**
  String get bookRequestsFormTitleRequired;

  /// No description provided for @bookRequestsFormUrlRequired.
  ///
  /// In en, this message translates to:
  /// **'Please enter a URL'**
  String get bookRequestsFormUrlRequired;

  /// No description provided for @bookRequestsFormUrlInvalid.
  ///
  /// In en, this message translates to:
  /// **'Please enter a valid URL'**
  String get bookRequestsFormUrlInvalid;

  /// No description provided for @bookRequestsCardUrl.
  ///
  /// In en, this message translates to:
  /// **'URL'**
  String get bookRequestsCardUrl;

  /// No description provided for @bookRequestsCardReason.
  ///
  /// In en, this message translates to:
  /// **'Reason'**
  String get bookRequestsCardReason;

  /// No description provided for @bookRequestsCardRejection.
  ///
  /// In en, this message translates to:
  /// **'Rejection Message'**
  String get bookRequestsCardRejection;

  /// No description provided for @bookRequestsCardDate.
  ///
  /// In en, this message translates to:
  /// **'Requested on {date}'**
  String bookRequestsCardDate(String date);

  /// No description provided for @bookRequestStatusPending.
  ///
  /// In en, this message translates to:
  /// **'PENDING'**
  String get bookRequestStatusPending;

  /// No description provided for @bookRequestStatusApproved.
  ///
  /// In en, this message translates to:
  /// **'APPROVED'**
  String get bookRequestStatusApproved;

  /// No description provided for @bookRequestStatusRejected.
  ///
  /// In en, this message translates to:
  /// **'REJECTED'**
  String get bookRequestStatusRejected;

  /// No description provided for @userImageEditAvatar.
  ///
  /// In en, this message translates to:
  /// **'Change profile photo'**
  String get userImageEditAvatar;

  /// No description provided for @userImageEditBanner.
  ///
  /// In en, this message translates to:
  /// **'Change banner image'**
  String get userImageEditBanner;

  /// No description provided for @userImageSourceGallery.
  ///
  /// In en, this message translates to:
  /// **'Choose from gallery'**
  String get userImageSourceGallery;

  /// No description provided for @userImageSourceCamera.
  ///
  /// In en, this message translates to:
  /// **'Take a photo'**
  String get userImageSourceCamera;

  /// No description provided for @userImageErrorType.
  ///
  /// In en, this message translates to:
  /// **'Use a PNG, JPEG or WebP image.'**
  String get userImageErrorType;

  /// No description provided for @userImageErrorTooLarge.
  ///
  /// In en, this message translates to:
  /// **'This image is too large. The limit is {maxMb} MB.'**
  String userImageErrorTooLarge(int maxMb);

  /// No description provided for @userImageErrorForbidden.
  ///
  /// In en, this message translates to:
  /// **'You don\'t have permission to change this image.'**
  String get userImageErrorForbidden;

  /// No description provided for @userImageErrorNetwork.
  ///
  /// In en, this message translates to:
  /// **'Could not upload the image. Check your connection and try again.'**
  String get userImageErrorNetwork;

  /// No description provided for @userImageErrorUnknown.
  ///
  /// In en, this message translates to:
  /// **'Something went wrong with this image. Please try again.'**
  String get userImageErrorUnknown;

  /// No description provided for @mfaTitle.
  ///
  /// In en, this message translates to:
  /// **'Two-factor authentication'**
  String get mfaTitle;

  /// No description provided for @mfaStatusEnabled.
  ///
  /// In en, this message translates to:
  /// **'Two-factor authentication is on'**
  String get mfaStatusEnabled;

  /// No description provided for @mfaStatusDisabled.
  ///
  /// In en, this message translates to:
  /// **'Two-factor authentication is off'**
  String get mfaStatusDisabled;

  /// No description provided for @mfaBackupCodesRemaining.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =0{No backup codes left} =1{1 backup code left} other{{count} backup codes left}}'**
  String mfaBackupCodesRemaining(int count);

  /// No description provided for @mfaEnableButton.
  ///
  /// In en, this message translates to:
  /// **'Enable'**
  String get mfaEnableButton;

  /// No description provided for @mfaDisableButton.
  ///
  /// In en, this message translates to:
  /// **'Disable'**
  String get mfaDisableButton;

  /// No description provided for @mfaReconfigureButton.
  ///
  /// In en, this message translates to:
  /// **'Reconfigure'**
  String get mfaReconfigureButton;

  /// No description provided for @mfaReconfigureTitle.
  ///
  /// In en, this message translates to:
  /// **'Reconfigure two-factor authentication?'**
  String get mfaReconfigureTitle;

  /// No description provided for @mfaReconfigureWarning.
  ///
  /// In en, this message translates to:
  /// **'Your current authenticator and all backup codes will stop working immediately.'**
  String get mfaReconfigureWarning;

  /// No description provided for @mfaReconfigureConfirm.
  ///
  /// In en, this message translates to:
  /// **'Reconfigure'**
  String get mfaReconfigureConfirm;

  /// No description provided for @mfaDisableTitle.
  ///
  /// In en, this message translates to:
  /// **'Disable two-factor authentication'**
  String get mfaDisableTitle;

  /// No description provided for @mfaDisableDescription.
  ///
  /// In en, this message translates to:
  /// **'Enter a code from your authenticator app or a backup code.'**
  String get mfaDisableDescription;

  /// No description provided for @mfaDisableConfirm.
  ///
  /// In en, this message translates to:
  /// **'Disable'**
  String get mfaDisableConfirm;

  /// No description provided for @mfaSetupInstructions.
  ///
  /// In en, this message translates to:
  /// **'Add this secret to your authenticator app (or password manager), then enter the 6-digit code it shows.'**
  String get mfaSetupInstructions;

  /// No description provided for @mfaCopySecret.
  ///
  /// In en, this message translates to:
  /// **'Copy secret'**
  String get mfaCopySecret;

  /// No description provided for @mfaOpenAuthenticator.
  ///
  /// In en, this message translates to:
  /// **'Open in authenticator app'**
  String get mfaOpenAuthenticator;

  /// No description provided for @mfaCopied.
  ///
  /// In en, this message translates to:
  /// **'Copied'**
  String get mfaCopied;

  /// No description provided for @mfaConfirmButton.
  ///
  /// In en, this message translates to:
  /// **'Confirm'**
  String get mfaConfirmButton;

  /// No description provided for @mfaBackupCodesTitle.
  ///
  /// In en, this message translates to:
  /// **'Save your backup codes'**
  String get mfaBackupCodesTitle;

  /// No description provided for @mfaBackupCodesWarning.
  ///
  /// In en, this message translates to:
  /// **'Each code works once if you lose access to your authenticator. They will not be shown again.'**
  String get mfaBackupCodesWarning;

  /// No description provided for @mfaShareCodes.
  ///
  /// In en, this message translates to:
  /// **'Save or share'**
  String get mfaShareCodes;

  /// No description provided for @mfaCopyCodes.
  ///
  /// In en, this message translates to:
  /// **'Copy all'**
  String get mfaCopyCodes;

  /// No description provided for @mfaSavedConfirm.
  ///
  /// In en, this message translates to:
  /// **'I saved these codes'**
  String get mfaSavedConfirm;

  /// No description provided for @mfaDoneButton.
  ///
  /// In en, this message translates to:
  /// **'Done'**
  String get mfaDoneButton;

  /// No description provided for @mfaRetryButton.
  ///
  /// In en, this message translates to:
  /// **'Try again'**
  String get mfaRetryButton;

  /// No description provided for @mfaCodeLabel.
  ///
  /// In en, this message translates to:
  /// **'Authentication code'**
  String get mfaCodeLabel;

  /// No description provided for @mfaCodeRequired.
  ///
  /// In en, this message translates to:
  /// **'Enter your authentication code'**
  String get mfaCodeRequired;

  /// No description provided for @mfaChallengeTitle.
  ///
  /// In en, this message translates to:
  /// **'Verify it\'s you'**
  String get mfaChallengeTitle;

  /// No description provided for @mfaChallengeDescription.
  ///
  /// In en, this message translates to:
  /// **'Enter the 6-digit code from your authenticator app, or a backup code.'**
  String get mfaChallengeDescription;

  /// No description provided for @mfaVerifyButton.
  ///
  /// In en, this message translates to:
  /// **'Verify'**
  String get mfaVerifyButton;

  /// No description provided for @mfaErrorInvalidCode.
  ///
  /// In en, this message translates to:
  /// **'That code is not valid. Try again.'**
  String get mfaErrorInvalidCode;

  /// No description provided for @mfaErrorTooManyAttempts.
  ///
  /// In en, this message translates to:
  /// **'Too many attempts. Wait a minute and try again.'**
  String get mfaErrorTooManyAttempts;

  /// No description provided for @mfaErrorChallengeExpired.
  ///
  /// In en, this message translates to:
  /// **'Verification expired. Please sign in again.'**
  String get mfaErrorChallengeExpired;

  /// No description provided for @mfaErrorNetwork.
  ///
  /// In en, this message translates to:
  /// **'Could not reach the server. Check your connection.'**
  String get mfaErrorNetwork;

  /// No description provided for @mfaErrorUnknown.
  ///
  /// In en, this message translates to:
  /// **'Something went wrong. Please try again.'**
  String get mfaErrorUnknown;

  /// No description provided for @settingsBookRequests.
  ///
  /// In en, this message translates to:
  /// **'Request a book'**
  String get settingsBookRequests;

  /// No description provided for @settingsBookRequestsDesc.
  ///
  /// In en, this message translates to:
  /// **'Ask for a book that is not in the library'**
  String get settingsBookRequestsDesc;

  /// No description provided for @settingsMfaDesc.
  ///
  /// In en, this message translates to:
  /// **'Protect your account with an authenticator app'**
  String get settingsMfaDesc;

  /// No description provided for @mfaNoAuthenticatorApp.
  ///
  /// In en, this message translates to:
  /// **'Could not open an authenticator app. Copy the secret and add it manually.'**
  String get mfaNoAuthenticatorApp;

  /// No description provided for @mfaSaveCodesFirst.
  ///
  /// In en, this message translates to:
  /// **'Save your backup codes before leaving this screen.'**
  String get mfaSaveCodesFirst;

  /// No description provided for @appLockTitle.
  ///
  /// In en, this message translates to:
  /// **'App lock'**
  String get appLockTitle;

  /// No description provided for @settingsAppLockDesc.
  ///
  /// In en, this message translates to:
  /// **'Require your fingerprint, face or device PIN to open Gatuno'**
  String get settingsAppLockDesc;

  /// No description provided for @appLockSwitchTitle.
  ///
  /// In en, this message translates to:
  /// **'Lock Gatuno'**
  String get appLockSwitchTitle;

  /// No description provided for @appLockSwitchDesc.
  ///
  /// In en, this message translates to:
  /// **'Ask for your fingerprint, face or device PIN when you open the app'**
  String get appLockSwitchDesc;

  /// No description provided for @appLockSwitchDescBiometricOnly.
  ///
  /// In en, this message translates to:
  /// **'Ask for your fingerprint or face when you open the app'**
  String get appLockSwitchDescBiometricOnly;

  /// No description provided for @appLockUnsupportedDesc.
  ///
  /// In en, this message translates to:
  /// **'This device has no screen lock, so Gatuno cannot be locked.'**
  String get appLockUnsupportedDesc;

  /// No description provided for @appLockUnsupportedEnabledDesc.
  ///
  /// In en, this message translates to:
  /// **'This device has no screen lock. Set one in the system settings to unlock Gatuno or turn the lock off.'**
  String get appLockUnsupportedEnabledDesc;

  /// No description provided for @appLockGraceTitle.
  ///
  /// In en, this message translates to:
  /// **'Lock after leaving the app'**
  String get appLockGraceTitle;

  /// No description provided for @appLockGraceImmediately.
  ///
  /// In en, this message translates to:
  /// **'Immediately'**
  String get appLockGraceImmediately;

  /// No description provided for @appLockGraceThirtySeconds.
  ///
  /// In en, this message translates to:
  /// **'After 30 seconds'**
  String get appLockGraceThirtySeconds;

  /// No description provided for @appLockGraceOneMinute.
  ///
  /// In en, this message translates to:
  /// **'After 1 minute'**
  String get appLockGraceOneMinute;

  /// No description provided for @appLockGraceFiveMinutes.
  ///
  /// In en, this message translates to:
  /// **'After 5 minutes'**
  String get appLockGraceFiveMinutes;

  /// No description provided for @appLockGraceFifteenMinutes.
  ///
  /// In en, this message translates to:
  /// **'After 15 minutes'**
  String get appLockGraceFifteenMinutes;

  /// No description provided for @appLockFallbackTitle.
  ///
  /// In en, this message translates to:
  /// **'Allow device PIN, pattern or passcode'**
  String get appLockFallbackTitle;

  /// No description provided for @appLockFallbackOnDesc.
  ///
  /// In en, this message translates to:
  /// **'Used when your fingerprint or face is unavailable. Turning this off can lock you out of Gatuno after a biometric lockout.'**
  String get appLockFallbackOnDesc;

  /// No description provided for @appLockFallbackOffDesc.
  ///
  /// In en, this message translates to:
  /// **'If biometrics get locked out, Gatuno stays locked until the device allows them again.'**
  String get appLockFallbackOffDesc;

  /// No description provided for @appLockConfirmReason.
  ///
  /// In en, this message translates to:
  /// **'Confirm it\'s you to change the app lock'**
  String get appLockConfirmReason;

  /// No description provided for @appLockFallbackNeedsBiometric.
  ///
  /// In en, this message translates to:
  /// **'Enroll a fingerprint or face in the system settings before turning off the device PIN.'**
  String get appLockFallbackNeedsBiometric;

  /// No description provided for @appLockFallbackNoSensor.
  ///
  /// In en, this message translates to:
  /// **'This device has no fingerprint or face sensor, so the device PIN must stay allowed.'**
  String get appLockFallbackNoSensor;

  /// No description provided for @appLockEnableNeedsBiometric.
  ///
  /// In en, this message translates to:
  /// **'Allow the device PIN below, or enroll a fingerprint or face in the system settings.'**
  String get appLockEnableNeedsBiometric;

  /// No description provided for @appLockPromptHint.
  ///
  /// In en, this message translates to:
  /// **'Use your fingerprint or face'**
  String get appLockPromptHint;

  /// No description provided for @appLockPromptHintWithCredential.
  ///
  /// In en, this message translates to:
  /// **'Use your fingerprint, face or device PIN'**
  String get appLockPromptHintWithCredential;

  /// No description provided for @appLockPromptReason.
  ///
  /// In en, this message translates to:
  /// **'Unlock Gatuno'**
  String get appLockPromptReason;

  /// No description provided for @appLockLockedTitle.
  ///
  /// In en, this message translates to:
  /// **'Gatuno is locked'**
  String get appLockLockedTitle;

  /// No description provided for @appLockLockedDesc.
  ///
  /// In en, this message translates to:
  /// **'Use your fingerprint, face or device PIN to continue'**
  String get appLockLockedDesc;

  /// No description provided for @appLockLockedDescBiometricOnly.
  ///
  /// In en, this message translates to:
  /// **'Use your fingerprint or face to continue'**
  String get appLockLockedDescBiometricOnly;

  /// No description provided for @appLockUnlockButton.
  ///
  /// In en, this message translates to:
  /// **'Unlock'**
  String get appLockUnlockButton;

  /// No description provided for @appLockRetryButton.
  ///
  /// In en, this message translates to:
  /// **'Try again'**
  String get appLockRetryButton;

  /// No description provided for @appLockErrorCancelled.
  ///
  /// In en, this message translates to:
  /// **'Unlock cancelled'**
  String get appLockErrorCancelled;

  /// No description provided for @appLockErrorLockedOut.
  ///
  /// In en, this message translates to:
  /// **'Too many attempts. Biometrics are locked for now.'**
  String get appLockErrorLockedOut;

  /// No description provided for @appLockErrorNoCredentials.
  ///
  /// In en, this message translates to:
  /// **'No screen lock is set on this device. Set one in the system settings.'**
  String get appLockErrorNoCredentials;

  /// No description provided for @appLockErrorNoBiometrics.
  ///
  /// In en, this message translates to:
  /// **'No fingerprint or face is enrolled on this device. Enroll one in the system settings to unlock Gatuno.'**
  String get appLockErrorNoBiometrics;

  /// No description provided for @appLockErrorNoBiometricHardware.
  ///
  /// In en, this message translates to:
  /// **'No fingerprint or face sensor is available on this device.'**
  String get appLockErrorNoBiometricHardware;

  /// No description provided for @appLockErrorSave.
  ///
  /// In en, this message translates to:
  /// **'Could not save the setting. Try again.'**
  String get appLockErrorSave;

  /// No description provided for @appLockErrorUnavailable.
  ///
  /// In en, this message translates to:
  /// **'Device authentication is not available right now. Try again in a moment.'**
  String get appLockErrorUnavailable;

  /// No description provided for @appLockErrorFailed.
  ///
  /// In en, this message translates to:
  /// **'Could not verify it\'s you. Try again.'**
  String get appLockErrorFailed;

  /// No description provided for @readingAccessibilityTitle.
  ///
  /// In en, this message translates to:
  /// **'Accessibility'**
  String get readingAccessibilityTitle;

  /// No description provided for @readingAccessibilityDesc.
  ///
  /// In en, this message translates to:
  /// **'Dyslexia mode, spacing, line width, ruler'**
  String get readingAccessibilityDesc;

  /// No description provided for @readingDyslexiaTitle.
  ///
  /// In en, this message translates to:
  /// **'Dyslexia mode'**
  String get readingDyslexiaTitle;

  /// No description provided for @readingDyslexiaDesc.
  ///
  /// In en, this message translates to:
  /// **'Applies the legibility recommendations at once. You can still adjust each item below.'**
  String get readingDyslexiaDesc;

  /// No description provided for @readingChipFont.
  ///
  /// In en, this message translates to:
  /// **'Font {name}'**
  String readingChipFont(String name);

  /// No description provided for @readingChipAlignment.
  ///
  /// In en, this message translates to:
  /// **'Alignment: {name}'**
  String readingChipAlignment(String name);

  /// No description provided for @readingChipLetters.
  ///
  /// In en, this message translates to:
  /// **'Letters +{percent}%'**
  String readingChipLetters(String percent);

  /// No description provided for @readingChipWords.
  ///
  /// In en, this message translates to:
  /// **'Words +{percent}%'**
  String readingChipWords(String percent);

  /// No description provided for @readingChipLine.
  ///
  /// In en, this message translates to:
  /// **'Line {value}'**
  String readingChipLine(double value);

  /// No description provided for @readingChipWidth.
  ///
  /// In en, this message translates to:
  /// **'~{chars} characters'**
  String readingChipWidth(int chars);

  /// No description provided for @readingChipBackground.
  ///
  /// In en, this message translates to:
  /// **'{name} background'**
  String readingChipBackground(String name);

  /// No description provided for @readingChipNoItalics.
  ///
  /// In en, this message translates to:
  /// **'No italics'**
  String get readingChipNoItalics;

  /// No description provided for @readingChipRuler.
  ///
  /// In en, this message translates to:
  /// **'Reading ruler'**
  String get readingChipRuler;

  /// No description provided for @readingLetterSpacing.
  ///
  /// In en, this message translates to:
  /// **'Letter spacing (+{percent}%)'**
  String readingLetterSpacing(int percent);

  /// No description provided for @readingLetterSpacingDesc.
  ///
  /// In en, this message translates to:
  /// **'Separates the letters'**
  String get readingLetterSpacingDesc;

  /// No description provided for @readingDecreaseLetterSpacing.
  ///
  /// In en, this message translates to:
  /// **'Decrease letter spacing'**
  String get readingDecreaseLetterSpacing;

  /// No description provided for @readingIncreaseLetterSpacing.
  ///
  /// In en, this message translates to:
  /// **'Increase letter spacing'**
  String get readingIncreaseLetterSpacing;

  /// No description provided for @readingWordSpacing.
  ///
  /// In en, this message translates to:
  /// **'Word spacing (+{percent}%)'**
  String readingWordSpacing(int percent);

  /// No description provided for @readingWordSpacingDesc.
  ///
  /// In en, this message translates to:
  /// **'Separates the words'**
  String get readingWordSpacingDesc;

  /// No description provided for @readingDecreaseWordSpacing.
  ///
  /// In en, this message translates to:
  /// **'Decrease word spacing'**
  String get readingDecreaseWordSpacing;

  /// No description provided for @readingIncreaseWordSpacing.
  ///
  /// In en, this message translates to:
  /// **'Increase word spacing'**
  String get readingIncreaseWordSpacing;

  /// No description provided for @readingLineWidth.
  ///
  /// In en, this message translates to:
  /// **'Line width ({chars} characters)'**
  String readingLineWidth(int chars);

  /// No description provided for @readingLineWidthOff.
  ///
  /// In en, this message translates to:
  /// **'Line width (no limit)'**
  String get readingLineWidthOff;

  /// No description provided for @readingLineWidthDesc.
  ///
  /// In en, this message translates to:
  /// **'Keeps lines short'**
  String get readingLineWidthDesc;

  /// No description provided for @readingDecreaseLineWidth.
  ///
  /// In en, this message translates to:
  /// **'Decrease line width'**
  String get readingDecreaseLineWidth;

  /// No description provided for @readingIncreaseLineWidth.
  ///
  /// In en, this message translates to:
  /// **'Increase line width'**
  String get readingIncreaseLineWidth;

  /// No description provided for @readingSuppressItalics.
  ///
  /// In en, this message translates to:
  /// **'No italics'**
  String get readingSuppressItalics;

  /// No description provided for @readingSuppressItalicsDesc.
  ///
  /// In en, this message translates to:
  /// **'Shows emphasised text as regular'**
  String get readingSuppressItalicsDesc;

  /// No description provided for @readingRulerTitle.
  ///
  /// In en, this message translates to:
  /// **'Reading ruler'**
  String get readingRulerTitle;

  /// No description provided for @readingRulerDesc.
  ///
  /// In en, this message translates to:
  /// **'Highlights the current line'**
  String get readingRulerDesc;

  /// No description provided for @readingRulerSemantics.
  ///
  /// In en, this message translates to:
  /// **'Reading ruler. Swipe up or down to move it.'**
  String get readingRulerSemantics;

  /// No description provided for @offlineBannerMessage.
  ///
  /// In en, this message translates to:
  /// **'Offline: showing saved data'**
  String get offlineBannerMessage;

  /// No description provided for @offlineEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'You\'re offline'**
  String get offlineEmptyTitle;

  /// No description provided for @offlineEmptyMessage.
  ///
  /// In en, this message translates to:
  /// **'This isn\'t saved on this device yet. It loads once the server is reachable again.'**
  String get offlineEmptyMessage;

  /// No description provided for @downloadsNotificationRunningTitle.
  ///
  /// In en, this message translates to:
  /// **'Downloading chapters'**
  String get downloadsNotificationRunningTitle;

  /// Progress of the download notification; the arguments are filled in by the system.
  ///
  /// In en, this message translates to:
  /// **'{finished} of {total} files'**
  String downloadsNotificationRunningBody(String finished, String total);

  /// No description provided for @downloadsNotificationCompleteTitle.
  ///
  /// In en, this message translates to:
  /// **'Downloads finished'**
  String get downloadsNotificationCompleteTitle;

  /// No description provided for @downloadsNotificationCompleteBody.
  ///
  /// In en, this message translates to:
  /// **'{total} files downloaded'**
  String downloadsNotificationCompleteBody(String total);

  /// No description provided for @downloadsNotificationErrorTitle.
  ///
  /// In en, this message translates to:
  /// **'Some downloads failed'**
  String get downloadsNotificationErrorTitle;

  /// No description provided for @downloadsNotificationErrorBody.
  ///
  /// In en, this message translates to:
  /// **'{failed} of {total} files failed'**
  String downloadsNotificationErrorBody(String failed, String total);

  /// No description provided for @booksSelect.
  ///
  /// In en, this message translates to:
  /// **'Select'**
  String get booksSelect;

  /// No description provided for @booksMoreOptions.
  ///
  /// In en, this message translates to:
  /// **'More options'**
  String get booksMoreOptions;

  /// No description provided for @booksDownloadsSummaryOfTotal.
  ///
  /// In en, this message translates to:
  /// **'{total, plural, =1{{done} of 1 chapter downloaded · {size}} other{{done} of {total} chapters downloaded · {size}}}'**
  String booksDownloadsSummaryOfTotal(int done, int total, String size);

  /// No description provided for @booksDownloadsSummary.
  ///
  /// In en, this message translates to:
  /// **'{done, plural, =1{1 chapter downloaded · {size}} other{{done} chapters downloaded · {size}}}'**
  String booksDownloadsSummary(int done, String size);

  /// No description provided for @booksDownloadsPhaseActive.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{Downloading 1 chapter} other{Downloading {count} chapters}}'**
  String booksDownloadsPhaseActive(int count);

  /// No description provided for @booksDownloadsPhaseWaitingWifi.
  ///
  /// In en, this message translates to:
  /// **'Waiting for Wi-Fi'**
  String get booksDownloadsPhaseWaitingWifi;

  /// No description provided for @booksDownloadsPhaseWaitingConnection.
  ///
  /// In en, this message translates to:
  /// **'Waiting for connection'**
  String get booksDownloadsPhaseWaitingConnection;

  /// No description provided for @booksDownloadsPhasePaused.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 chapter paused} other{{count} chapters paused}}'**
  String booksDownloadsPhasePaused(int count);

  /// No description provided for @booksDownloadsPhaseFailed.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 chapter failed} other{{count} chapters failed}}'**
  String booksDownloadsPhaseFailed(int count);

  /// No description provided for @booksDownloadsPauseAll.
  ///
  /// In en, this message translates to:
  /// **'Pause all'**
  String get booksDownloadsPauseAll;

  /// No description provided for @booksDownloadsResumeAll.
  ///
  /// In en, this message translates to:
  /// **'Resume'**
  String get booksDownloadsResumeAll;

  /// No description provided for @booksDownloadsRetryFailed.
  ///
  /// In en, this message translates to:
  /// **'Try again ({count})'**
  String booksDownloadsRetryFailed(int count);

  /// No description provided for @booksSelectionCount.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =0{None selected} =1{1 selected} other{{count} selected}}'**
  String booksSelectionCount(int count);

  /// No description provided for @booksSelectionClose.
  ///
  /// In en, this message translates to:
  /// **'Leave selection'**
  String get booksSelectionClose;

  /// No description provided for @booksSelectionSelectLoaded.
  ///
  /// In en, this message translates to:
  /// **'Select loaded chapters'**
  String get booksSelectionSelectLoaded;

  /// No description provided for @booksSelectionDownload.
  ///
  /// In en, this message translates to:
  /// **'Download'**
  String get booksSelectionDownload;

  /// No description provided for @booksSelectionDelete.
  ///
  /// In en, this message translates to:
  /// **'Delete'**
  String get booksSelectionDelete;

  /// No description provided for @booksSelectionPause.
  ///
  /// In en, this message translates to:
  /// **'Pause'**
  String get booksSelectionPause;

  /// No description provided for @booksSelectionResume.
  ///
  /// In en, this message translates to:
  /// **'Resume'**
  String get booksSelectionResume;

  /// No description provided for @booksSelectionRetry.
  ///
  /// In en, this message translates to:
  /// **'Retry'**
  String get booksSelectionRetry;

  /// No description provided for @booksOptionsTitle.
  ///
  /// In en, this message translates to:
  /// **'Book options'**
  String get booksOptionsTitle;

  /// No description provided for @booksOptionsDownloads.
  ///
  /// In en, this message translates to:
  /// **'Downloads'**
  String get booksOptionsDownloads;

  /// No description provided for @booksDownloadAll.
  ///
  /// In en, this message translates to:
  /// **'Download all'**
  String get booksDownloadAll;

  /// No description provided for @booksDownloadAllSubtitle.
  ///
  /// In en, this message translates to:
  /// **'Includes chapters not loaded yet'**
  String get booksDownloadAllSubtitle;

  /// No description provided for @booksDownloadAllOffline.
  ///
  /// In en, this message translates to:
  /// **'Needs a connection to the server'**
  String get booksDownloadAllOffline;

  /// No description provided for @booksDeleteAllDownloads.
  ///
  /// In en, this message translates to:
  /// **'Delete all downloads'**
  String get booksDeleteAllDownloads;

  /// No description provided for @booksDeleteAllDownloadsSubtitle.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{1 chapter · {size}} other{{count} chapters · {size}}}'**
  String booksDeleteAllDownloadsSubtitle(int count, String size);

  /// No description provided for @booksAutoDownload.
  ///
  /// In en, this message translates to:
  /// **'Download new chapters'**
  String get booksAutoDownload;

  /// No description provided for @booksAutoDownloadSubtitle.
  ///
  /// In en, this message translates to:
  /// **'Automatically downloads this book\'s new chapters'**
  String get booksAutoDownloadSubtitle;

  /// No description provided for @booksChapterDownloadFailed.
  ///
  /// In en, this message translates to:
  /// **'The download failed'**
  String get booksChapterDownloadFailed;

  /// No description provided for @booksChapterDownloaded.
  ///
  /// In en, this message translates to:
  /// **'Downloaded · {size}'**
  String booksChapterDownloaded(String size);

  /// No description provided for @booksChapterDownloadRetry.
  ///
  /// In en, this message translates to:
  /// **'Try again'**
  String get booksChapterDownloadRetry;

  /// No description provided for @booksChapterDownloadDelete.
  ///
  /// In en, this message translates to:
  /// **'Delete download'**
  String get booksChapterDownloadDelete;

  /// No description provided for @booksDownloadErrorSignIn.
  ///
  /// In en, this message translates to:
  /// **'Sign in again to download this chapter.'**
  String get booksDownloadErrorSignIn;

  /// No description provided for @booksDownloadErrorStorageFull.
  ///
  /// In en, this message translates to:
  /// **'There isn\'t enough free space on this device.'**
  String get booksDownloadErrorStorageFull;

  /// No description provided for @booksDownloadErrorNotFound.
  ///
  /// In en, this message translates to:
  /// **'The server no longer has this chapter.'**
  String get booksDownloadErrorNotFound;

  /// No description provided for @booksDownloadErrorTimedOut.
  ///
  /// In en, this message translates to:
  /// **'A file took too long to download.'**
  String get booksDownloadErrorTimedOut;

  /// No description provided for @booksDownloadErrorServer.
  ///
  /// In en, this message translates to:
  /// **'The server couldn\'t send this chapter.'**
  String get booksDownloadErrorServer;

  /// No description provided for @booksDownloadErrorUnknown.
  ///
  /// In en, this message translates to:
  /// **'Something went wrong while downloading.'**
  String get booksDownloadErrorUnknown;

  /// No description provided for @booksDeleteChaptersTitle.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{Delete 1 chapter?} other{Delete {count} chapters?}}'**
  String booksDeleteChaptersTitle(int count);

  /// No description provided for @booksDeleteChaptersBody.
  ///
  /// In en, this message translates to:
  /// **'{count, plural, =1{The chapter will be deleted from this device, freeing {size}. You can download it again later.} other{The {count} chapters will be deleted from this device, freeing {size}. You can download them again later.}}'**
  String booksDeleteChaptersBody(int count, String size);

  /// No description provided for @booksDeleteAllTitle.
  ///
  /// In en, this message translates to:
  /// **'Delete all downloads of this book?'**
  String get booksDeleteAllTitle;

  /// No description provided for @booksDeleteConfirm.
  ///
  /// In en, this message translates to:
  /// **'Delete'**
  String get booksDeleteConfirm;

  /// No description provided for @booksDownloadSignInRequired.
  ///
  /// In en, this message translates to:
  /// **'Sign in to download chapters.'**
  String get booksDownloadSignInRequired;

  /// No description provided for @booksDownloadSignIn.
  ///
  /// In en, this message translates to:
  /// **'Sign in'**
  String get booksDownloadSignIn;

  /// No description provided for @booksDownloadActionFailed.
  ///
  /// In en, this message translates to:
  /// **'Couldn\'t update the downloads. Try again.'**
  String get booksDownloadActionFailed;

  /// No description provided for @booksDownloadStatusNone.
  ///
  /// In en, this message translates to:
  /// **'Not downloaded'**
  String get booksDownloadStatusNone;

  /// No description provided for @booksDownloadStatusQueued.
  ///
  /// In en, this message translates to:
  /// **'Queued'**
  String get booksDownloadStatusQueued;

  /// No description provided for @booksDownloadStatusRunning.
  ///
  /// In en, this message translates to:
  /// **'Downloading, {percent}%'**
  String booksDownloadStatusRunning(int percent);

  /// No description provided for @booksDownloadStatusWaitingWifi.
  ///
  /// In en, this message translates to:
  /// **'Waiting for Wi-Fi'**
  String get booksDownloadStatusWaitingWifi;

  /// No description provided for @booksDownloadStatusWaitingConnection.
  ///
  /// In en, this message translates to:
  /// **'Waiting for connection'**
  String get booksDownloadStatusWaitingConnection;

  /// No description provided for @booksDownloadStatusPaused.
  ///
  /// In en, this message translates to:
  /// **'Paused'**
  String get booksDownloadStatusPaused;

  /// No description provided for @booksDownloadStatusFailed.
  ///
  /// In en, this message translates to:
  /// **'Download failed'**
  String get booksDownloadStatusFailed;

  /// No description provided for @booksDownloadStatusDone.
  ///
  /// In en, this message translates to:
  /// **'Downloaded'**
  String get booksDownloadStatusDone;

  /// No description provided for @booksDownloadHintDownload.
  ///
  /// In en, this message translates to:
  /// **'Tap to download'**
  String get booksDownloadHintDownload;

  /// No description provided for @booksDownloadHintPause.
  ///
  /// In en, this message translates to:
  /// **'Tap to pause'**
  String get booksDownloadHintPause;

  /// No description provided for @booksDownloadHintResume.
  ///
  /// In en, this message translates to:
  /// **'Tap to resume'**
  String get booksDownloadHintResume;

  /// No description provided for @booksDownloadHintOptions.
  ///
  /// In en, this message translates to:
  /// **'Tap for options'**
  String get booksDownloadHintOptions;

  /// No description provided for @libraryTitle.
  ///
  /// In en, this message translates to:
  /// **'Library'**
  String get libraryTitle;

  /// No description provided for @libraryComingSoonTitle.
  ///
  /// In en, this message translates to:
  /// **'Coming soon'**
  String get libraryComingSoonTitle;

  /// No description provided for @libraryComingSoonBody.
  ///
  /// In en, this message translates to:
  /// **'Your library is coming soon.'**
  String get libraryComingSoonBody;
}

class _AppLocalizationsDelegate
    extends LocalizationsDelegate<AppLocalizations> {
  const _AppLocalizationsDelegate();

  @override
  Future<AppLocalizations> load(Locale locale) {
    return SynchronousFuture<AppLocalizations>(lookupAppLocalizations(locale));
  }

  @override
  bool isSupported(Locale locale) =>
      <String>['en', 'pt'].contains(locale.languageCode);

  @override
  bool shouldReload(_AppLocalizationsDelegate old) => false;
}

AppLocalizations lookupAppLocalizations(Locale locale) {
  // Lookup logic when only language code is specified.
  switch (locale.languageCode) {
    case 'en':
      return AppLocalizationsEn();
    case 'pt':
      return AppLocalizationsPt();
  }

  throw FlutterError(
    'AppLocalizations.delegate failed to load unsupported locale "$locale". This is likely '
    'an issue with the localizations generation tool. Please file an issue '
    'on GitHub with a reproducible sample app and the gen-l10n configuration '
    'that was used.',
  );
}
