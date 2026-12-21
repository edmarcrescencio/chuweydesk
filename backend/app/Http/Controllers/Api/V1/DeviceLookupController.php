<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Http\Resources\PublicDeviceResource;
use App\Models\Device;
use App\Services\PresenceService;
use Illuminate\Http\JsonResponse;

class DeviceLookupController extends Controller
{
    /**
     * GET /api/v1/devices/{deviceId}
     */
    public function show(string $deviceId): PublicDeviceResource
    {
        return PublicDeviceResource::make($this->find($deviceId));
    }

    /**
     * GET /api/v1/devices/{deviceId}/status
     */
    public function status(string $deviceId, PresenceService $presence): JsonResponse
    {
        $device = $this->find($deviceId);

        return response()->json(['data' => ['device_id' => $device->device_id, 'online' => $presence->isOnline($device)]]);
    }

    private function find(string $deviceId): Device
    {
        return Device::query()->where('device_id', $deviceId)->firstOrFail();
    }
}
