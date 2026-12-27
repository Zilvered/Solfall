CREATE TABLE reports (
  id TEXT PRIMARY KEY,
  received INTEGER NOT NULL DEFAULT (unixepoch()),
  body TEXT NOT NULL
);
--> statement-breakpoint
CREATE INDEX reports_time ON reports(received);
