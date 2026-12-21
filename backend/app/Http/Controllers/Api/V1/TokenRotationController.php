<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\Device;
use App\Models\DeviceToken;
use App\Services\AuditLogger;
use App\Services\DeviceTokenService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class TokenRotationController extends Controller
{
    /**
     * POST /api/v1/devices/me/token/rotate — returns a new token and revokes the one
     * used for this request. The client must store the new token before discarding the
     * old one.
     */
    public function __invoke(Request $request, DeviceTokenService $tokens, AuditLogger $audit): JsonResponse
    {
        /** @var Device $device */
        $device = $request->user('device');
        /** @var DeviceToken $current */
        $current = $request->attributes->get('device_token');

        $issued = $tokens->rotate($current);
        $audit->record('device.token_rotated', $device);

        return response()->json(['token' => [
            'value' => $issued['token'],
            'expires_at' => $issued['model']->expires_at->toIso8601String(),
        ]]);
    }
}
