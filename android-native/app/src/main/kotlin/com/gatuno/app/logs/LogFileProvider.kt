package com.gatuno.app.logs

import androidx.core.content.FileProvider
import com.gatuno.app.R

/**
 * The one provider for log files (#564). Its own class, so its manifest entry and its paths do
 * not merge with the `FileProvider` of another module. It is not exported: another app reads a
 * log file only through a URI that an intent of `LogFileIntents` granted.
 */
class LogFileProvider : FileProvider(R.xml.log_file_paths)
