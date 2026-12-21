<?php

use App\Models\Device;
use Illuminate\Support\Facades\Broadcast;

/*
| Each device listens on its own private channel for connection requests and session
| signaling. Only the device that owns the ID may subscribe.
*/
Broadcast::channel('device.{deviceId}', function (Device $device, string $deviceId): bool {
    return hash_equals($device->device_id, $deviceId);
}, ['guards' => ['device']]);
