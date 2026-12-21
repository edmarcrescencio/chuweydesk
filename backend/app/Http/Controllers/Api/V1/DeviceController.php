<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Http\Requests\Api\V1\UpdateDeviceRequest;
use App\Http\Resources\DeviceResource;
use App\Models\Device;
use App\Services\AuditLogger;
use App\Services\DeviceTokenService;
use App\Services\PresenceService;
use Illuminate\Http\Request;
use Illuminate\Http\Response;
use Illuminate\Support\Facades\DB;

/**
 * The authenticated device's own record (`/devices/me`). Every action is scoped to the
 * token's device, so there is no way to address another device here.
 */
class DeviceController extends Controller
{
    public function show(Request $request): DeviceResource
    {
        return DeviceResource::make($this->device($request));
    }

    public function update(UpdateDeviceRequest $request, AuditLogger $audit): DeviceResource
    {
        $device = $this->device($request);
        $device->update($request->validated());

        if ($device->wasChanged()) {
            $audit->record('device.updated', $device, details: ['fields' => array_keys($device->getChanges())]);
        }

        return DeviceResource::make($device);
    }

    public function destroy(Request $request, DeviceTokenService $tokens, PresenceService $presence, AuditLogger $audit): Response
    {
        $device = $this->device($request);

        DB::transaction(function () use ($device, $tokens, $presence, $audit): void {
            $tokens->revokeAll($device);
            $presence->markOffline($device);
            // device_id on the log row is nulled by the foreign key; keep the public ID in the details.
            $audit->record('device.deleted', $device, details: ['device_id' => $device->device_id]);
            $device->delete();
        });

        return response()->noContent();
    }

    private function device(Request $request): Device
    {
        /** @var Device */
        return $request->user('device');
    }
}
