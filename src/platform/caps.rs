//! Hard caps. Every list a page, an API or a job reads has a bound (CLAUDE.md, Architecture laws).
//! A list page reads one page at a time and pages through the rest. A capped list (monitors,
//! keys) is capped at insert, and its read uses the same number as its LIMIT, so a page never
//! hides a row. Spec 08 section 8.2 lists them.

/// Projects per page of the project list. The number of projects has no cap.
pub const PROJECTS_PAGE: i64 = 20;
/// Projects per page of the compact Projects view (v1.2 Q53): an icon each, so more fit.
pub const PROJECTS_GRID_PAGE: i64 = 100;
/// Accounts in one instance, super admins and TLs.
pub const USERS: i64 = 500;
pub const MONITORS_PER_PROJECT: i64 = 100;
pub const HEARTBEATS_PER_PROJECT: i64 = 100;
pub const MONITORS_FULL: &str =
    "This project has 100 monitors, which is the limit, so delete one first.";
pub const HEARTBEATS_FULL: &str =
    "This project has 100 heartbeats, which is the limit, so delete one first.";
/// Monitors and heartbeats together: what an incident can name.
pub const SOURCES_PER_PROJECT: i64 = MONITORS_PER_PROJECT + HEARTBEATS_PER_PROJECT;
/// Live API keys per project. Settings also shows the newest revoked ones, up to this many.
/// Other machines that run checks for this Monita (technical-specs 14).
pub const LOCATIONS: i64 = 10;
/// Monitors named in a location's list on the Locations page; the count covers the rest.
pub const LOCATION_MONITORS_SHOWN: i64 = 50;
/// Jobs in one work answer, and results in one post, of a probe.
pub const PROBE_BATCH: i64 = 50;
/// The longest a probe's long poll for work is held, in seconds; under the probe's 30 s timeout
/// and every common proxy's read timeout.
pub const PROBE_WAIT_S: u64 = 25;
/// Pinned projects per user; pinned monitors, and pinned heartbeats, per project per user (Q48).
pub const PINS: i64 = 6;
pub const KEYS_PER_PROJECT: i64 = 20;
/// Sealed secrets in one project, and the longest value.
pub const SECRETS_PER_PROJECT: i64 = 20;
pub const SECRET_VALUE_MAX: usize = 4096;
/// Addresses in one email alert card.
pub const EMAILS_PER_CARD: usize = 20;
/// A project's own alert cards, besides the owner's two (v1.1 Q34).
pub const ALERT_CARDS: i64 = 10;
/// Status updates posted on one incident.
pub const UPDATES_PER_INCIDENT: i64 = 50;
/// Manual incidents open at once in one project.
pub const OPEN_MANUAL_PER_PROJECT: i64 = 20;
/// Rows of open incident items in one project: one automatic incident per source, plus the
/// open manual ones naming every source.
pub const OPEN_ITEMS: i64 = SOURCES_PER_PROJECT * (1 + OPEN_MANUAL_PER_PROJECT);
/// Tickets a kanban or public board column shows, newest first; the column header counts all.
pub const TICKETS_PER_COLUMN: i64 = 25;
/// Images one ticket takes, and the most bytes of each and of all of them as they are sent (Q65).
/// Together they fit in a request of 16 MB, the limit of the sample nginx config.
pub const IMAGES_PER_TICKET: usize = 4;
pub const IMAGE_BYTES: usize = 10 * 1024 * 1024;
pub const TICKET_IMAGE_BYTES: usize = 15 * 1024 * 1024;
/// Tickets one digest email lists; it says how many more wait in Triage.
pub const DIGEST_LINES: i64 = 50;
/// Status updates per incident on the public page, newest first.
pub const PUBLIC_UPDATES: i64 = 10;
/// Incidents in the status JSON's window, newest first.
pub const PUBLIC_INCIDENTS: i64 = 200;
/// Incidents open at once in one project: one automatic per source, plus the open manual ones.
pub const OPEN_INCIDENTS: i64 = SOURCES_PER_PROJECT + OPEN_MANUAL_PER_PROJECT;
/// Resolved incidents of the last 7 days on the status page; older ones are on its history page.
pub const PUBLIC_RECENT: i64 = 10;
/// Incidents per page of the public incident history.
pub const PUBLIC_HISTORY_PAGE: i64 = 25;
/// Releases per page of a changelog, on the team's list and the public index.
pub const CHANGELOG_PAGE: i64 = 25;
/// Rows per page of the cross-project Incidents and Tickets lists.
pub const ACROSS_PAGE: i64 = 25;
/// Incidents in a project's list, newest first.
pub const PROJECT_INCIDENTS: i64 = 200;
/// Incidents a summary report lists, longest first (v1.2 Q60).
pub const REPORT_INCIDENTS: i64 = 50;
/// Automatic-incident spans read for one project's window. A source that flaps faster than this
/// has its oldest spans left out of the uptime figure.
pub const SPANS: i64 = 10_000;
/// Rows one background job reads or deletes per transaction; it loops until a batch is short.
pub const JOB_BATCH: i64 = 500;
/// Missed heartbeats handled per write: each runs the incident engine and queues alerts.
pub const MISSED_BATCH: i64 = 50;
/// Pings per page on the heartbeat page.
pub const PINGS_PAGE: i64 = 25;
/// Maintenance windows scheduled or active at once in one project.
pub const OPEN_WINDOWS_PER_PROJECT: i64 = 20;
/// Maintenance windows per page of a project's list.
pub const WINDOWS_PAGE: i64 = 20;

#[cfg(test)]
mod tests {
    #[test]
    fn each_full_message_names_its_cap() {
        assert!(super::MONITORS_FULL.contains(&super::MONITORS_PER_PROJECT.to_string()));
        assert!(super::HEARTBEATS_FULL.contains(&super::HEARTBEATS_PER_PROJECT.to_string()));
    }
}
