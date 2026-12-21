<?php

return [

    /*
    | Device tokens: lifetime in days. Clients rotate their token before it expires
    | (POST /api/v1/devices/me/token/rotate).
    */
    'token_ttl_days' => (int) env('CHUWEYDESK_TOKEN_TTL_DAYS', 180),

    /*
    | Presence: clients send a heartbeat every `heartbeat_interval` seconds. A device
    | whose last heartbeat is older than `presence_ttl` seconds is offline.
    */
    'heartbeat_interval' => (int) env('CHUWEYDESK_HEARTBEAT_INTERVAL', 30),
    'presence_ttl' => (int) env('CHUWEYDESK_PRESENCE_TTL', 90),

    /*
    | Connection requests that are not answered within this many seconds expire.
    */
    'request_ttl' => (int) env('CHUWEYDESK_REQUEST_TTL', 60),

    /*
    | Session hygiene (connections:sweep, every minute):
    | - an approved session whose media never connects is ended after `connect_timeout`;
    | - an active session whose other device is gone (offline past the presence TTL, or
    |   deleted) is ended;
    | - connected sessions end after `max_session_minutes` (0 = no limit).
    */
    'connect_timeout' => (int) env('CHUWEYDESK_CONNECT_TIMEOUT', 120),
    'max_session_minutes' => (int) env('CHUWEYDESK_MAX_SESSION_MINUTES', 720),

    /*
    | Rate limits, per minute.
    */
    'rate_limits' => [
        'register' => (int) env('CHUWEYDESK_RATE_REGISTER', 10),
        'register_daily' => (int) env('CHUWEYDESK_RATE_REGISTER_DAILY', 50),
        'device_api' => (int) env('CHUWEYDESK_RATE_DEVICE_API', 120),
        'lookup' => (int) env('CHUWEYDESK_RATE_LOOKUP', 30),
        'connection_request' => (int) env('CHUWEYDESK_RATE_CONNECTION_REQUEST', 10),
        'signaling' => (int) env('CHUWEYDESK_RATE_SIGNALING', 300),
    ],

    /*
    | Unattended access lockout. A failed attempt is an unattended session the host ended
    | with `auth_failed`. New unattended requests are refused (429 `unattended_locked`) while
    | any limit is reached within the last `window_minutes`: failures between the same two
    | devices, failures against one target from anyone, or failures by one requester
    | against any target. Attended requests are never affected.
    */
    'unattended' => [
        'window_minutes' => (int) env('CHUWEYDESK_UNATTENDED_WINDOW_MINUTES', 15),
        'max_failures_per_pair' => (int) env('CHUWEYDESK_UNATTENDED_MAX_FAILURES_PAIR', 3),
        'max_failures_per_target' => (int) env('CHUWEYDESK_UNATTENDED_MAX_FAILURES_TARGET', 10),
        'max_failures_per_requester' => (int) env('CHUWEYDESK_UNATTENDED_MAX_FAILURES_REQUESTER', 10),
    ],

    /*
    | STUN/TURN (coturn). URLs are comma-separated. TURN credentials are derived per
    | session from TURN_SECRET (coturn `static-auth-secret`) and expire after `ttl` seconds.
    */
    'turn' => [
        'stun_urls' => env('CHUWEYDESK_STUN_URLS', ''),
        'turn_urls' => env('CHUWEYDESK_TURN_URLS', ''),
        'secret' => env('CHUWEYDESK_TURN_SECRET'),
        'ttl' => (int) env('CHUWEYDESK_TURN_TTL', 3600),
    ],

    /*
    | Optional fallback directory of bundled release artifacts (manifest.json + installer)
    | shipped inside the backend image. Releases published via `php artisan releases:publish`
    | take precedence whenever their version is equal or newer.
    */
    'bundled_releases_path' => env('CHUWEYDESK_BUNDLED_RELEASES_PATH', base_path('releases')),

];
