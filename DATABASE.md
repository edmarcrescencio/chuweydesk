# Database

MySQL 8.4 (utf8mb4) in production and development; the test suite runs on in-memory
SQLite. Migrations live in `backend/database/migrations`. Redis holds live presence,
cache, sessions and queues.

## Tables

### `devices`
| Column | Type | Notes |
|---|---|---|
| id | bigint PK | internal; never exposed |
| user_id | FK users, nullable | accounts arrive later; `nullOnDelete` |
| device_uuid | uuid, **unique** | random client-generated install ID; private, never returned |
| device_id | char(9), **unique** | public ChuweyDesk ID: random, 9 digits, no leading 0 |
| device_name | varchar(64) | printable characters only |
| platform | varchar(16) | `windows`, `macos`, `linux`, `android` |
| platform_version, application_version | varchar(32) | |
| unattended_enabled | boolean, default false | the device accepts unattended requests; the password itself is never stored on the server |
| last_seen_at | timestamp, indexed | last heartbeat |
| created_at, updated_at | timestamps | |

### `device_tokens`
| Column | Type | Notes |
|---|---|---|
| device_id | FK devices, cascade | |
| token_hash | char(64), **unique** | SHA-256 of the token; the token itself is never stored |
| token_name | varchar(64) | e.g. `desktop` |
| last_used_at | timestamp | refreshed at most every 5 minutes |
| expires_at | timestamp, indexed | default 180 days |
| revoked_at | timestamp, nullable | |

### `device_presence`
One row per device (`device_id` unique, cascade): `connection_status` (`online`/`offline`),
`last_heartbeat_at`; index on (`connection_status`, `last_heartbeat_at`) for the sweep.
Live presence is the Redis key `presence:device:{id}` with a 90 s TTL; this table is the
persistent record.

### `connection_sessions`
`session_uuid` (unique), `requester_device_id` / `target_device_id` (FK devices,
nullable, `nullOnDelete` so history survives device deletion), `status`, `access_mode`
(`attended` | `unattended`), `expires_at`, `approved_at`, `started_at`, `ended_at`,
`duration_seconds`, `disconnect_reason` (incl. `auth_failed` for a failed unattended
password check).
Indexes: (requester, status), (target, status), (status, expires_at), created_at, and two
for the unattended lockout: (target, access_mode, disconnect_reason, ended_at) and the
same with requester.
`status` values: see `App\Enums\SessionStatus`.

### `connection_permissions`
One row per session (`session_id` unique, cascade): `allow_view_screen` (default true),
`allow_mouse_control`, `allow_keyboard_control` (default false).

### `connection_logs` (audit)
`session_id` (nullable, cascade), `device_id` (nullable, `nullOnDelete`), `event_type`
(indexed), `event_details` (JSON), `ip_address`, `created_at` (indexed). Never contains
screen content, keystrokes or tokens.

Event types: `device.registered`, `device.reregistered`, `device.registration_conflict`,
`device.updated`, `device.deleted`, `device.token_rotated`, `connection.requested`
(details: target ID, requested permissions), `connection.accepted` (granted permissions),
`connection.rejected`, `connection.cancelled`, `connection.expired` (no actor),
`session.disconnected` (reason), `session.offer`/`session.answer`/`session.connected`, `session.ended_by_server` (reason).

## Cleanup policies (scheduler)

Run `php artisan schedule:work` (dev) or a cron entry for `schedule:run` (production).

| Job | Schedule | Effect |
|---|---|---|
| `connections:expire` | every 5 seconds | expires unanswered requests and notifies both devices |
| `connections:sweep` | every minute | ends approved sessions that never connected (120 s), active sessions with an offline/deleted participant, and sessions past the time limit |
| `presence:sweep` | every minute | marks devices offline whose last heartbeat is older than the presence TTL |
| `model:prune` | daily | deletes tokens expired/revoked > 30 days ago and audit logs older than 180 days |
