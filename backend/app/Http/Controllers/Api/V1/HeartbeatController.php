<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\Device;
use App\Services\PresenceService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class HeartbeatController extends Controller
{
    /**
     * POST /api/v1/devices/me/heartbeat — marks the device online until the presence TTL
     * passes without another heartbeat. Tells the client how often to call it.
     */
    public function __invoke(Request $request, PresenceService $presence): JsonResponse
    {
        /** @var Device $device */
        $device = $request->user('device');
        $presence->heartbeat($device);

        return response()->json([
            'online' => true,
            'next_heartbeat_in' => config('chuweydesk.heartbeat_interval'),
            'server_time' => now()->toIso8601String(),
        ]);
    }
}
