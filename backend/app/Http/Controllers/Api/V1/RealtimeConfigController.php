<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use Illuminate\Http\JsonResponse;

class RealtimeConfigController extends Controller
{
    /**
     * GET /api/v1/realtime — where to open the Reverb WebSocket. The app key is public
     * by design in the Pusher protocol; the secret never leaves the server.
     */
    public function __invoke(): JsonResponse
    {
        $app = config('reverb.apps.apps.0');

        return response()->json(['data' => [
            'key' => $app['key'],
            'host' => $app['options']['host'],
            'port' => (int) $app['options']['port'],
            'scheme' => $app['options']['scheme'] === 'https' ? 'wss' : 'ws',
            'channel' => 'private-device.'.request()->user('device')->device_id,
        ]]);
    }
}
