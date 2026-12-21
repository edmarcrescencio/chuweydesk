<?php

namespace App\Services;

use App\Models\ConnectionLog;
use App\Models\ConnectionSession;
use App\Models\Device;
use Illuminate\Http\Request;

/**
 * Writes security and session events to connection_logs.
 *
 * Callers must never pass screen content, keystrokes, tokens or other secrets in
 * `$details`.
 */
class AuditLogger
{
    public function __construct(private Request $request) {}

    /**
     * @param  array<string, mixed>  $details
     */
    public function record(string $event, ?Device $device = null, ?ConnectionSession $session = null, array $details = []): ConnectionLog
    {
        return ConnectionLog::query()->create([
            'event_type' => $event,
            'device_id' => $device?->id,
            'session_id' => $session?->id,
            'event_details' => $details === [] ? null : $details,
            'ip_address' => $this->request->ip(),
        ]);
    }
}
