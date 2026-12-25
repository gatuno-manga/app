package com.gatuno.features.authentication;

import androidx.compose.ui.autofill.AutofillManager;
import java.util.ArrayList;
import java.util.List;

/** Notes what a screen asks of the autofill session. In Java, because Kotlin sees the constructor as internal. */
final class RecordingAutofill extends AutofillManager {
    final List<String> asked = new ArrayList<>();

    @Override
    public void commit() {
        asked.add("commit");
    }

    @Override
    public void cancel() {
        asked.add("cancel");
    }
}
