-- set fixture-notes 1
-- set fixture-marks 1
CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT NOT NULL);
CREATE TABLE marks (id INTEGER PRIMARY KEY, note_id INTEGER NOT NULL);
