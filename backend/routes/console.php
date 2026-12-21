<?php

use Illuminate\Support\Facades\Schedule;

Schedule::command('presence:sweep')->everyMinute()->withoutOverlapping();

// Unanswered connection requests expire after CHUWEYDESK_REQUEST_TTL seconds (default 60).
// Requests are also expired on access, so this only bounds how late the notification is.
Schedule::command('connections:expire')->everyFiveSeconds()->withoutOverlapping();

// Ends approved/connected sessions that never connected, lost a participant, or ran too long.
Schedule::command('connections:sweep')->everyMinute()->withoutOverlapping();

// Deletes expired/revoked device tokens and audit logs past their retention period
// (see the prunable() methods on DeviceToken and ConnectionLog).
Schedule::command('model:prune')->daily()->withoutOverlapping();
