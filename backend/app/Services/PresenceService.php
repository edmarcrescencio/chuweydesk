<?php

namespace App\Services;

use App\Enums\PresenceStatus;
use App\Models\Device;
use App\Models\DevicePresence;
use Illuminate\Support\Facades\Cache;

/**
 * Online presence.
 *
 * Live state is a cache key per device (Redis in production) that expires
 * `presence_ttl` seconds after the last heartbeat, so a device that crashes or loses
 * its network goes offline on its own. The device_presence table keeps the last known
 * state for history and is reconciled by the `presence:sweep` scheduled command.
 */
class PresenceService
{
    public static function cacheKey(Device $device): string
    {
        return 'presence:device:'.$device->id;
    }

    /**
     * Records a heartbeat. Returns true when the device was offline before it.
     */
    public function heartbeat(Device $device): bool
    {
        $wasOnline = Cache::has(self::cacheKey($device));
        $now = now();

        Cache::put(self::cacheKey($device), $now->getTimestamp(), config('chuweydesk.presence_ttl'));

        DevicePresence::query()->updateOrCreate(
            ['device_id' => $device->id],
            ['connection_status' => PresenceStatus::Online, 'last_heartbeat_at' => $now],
        );
        $device->forceFill(['last_seen_at' => $now])->save();

        return ! $wasOnline;
    }

    public function isOnline(Device $device): bool
    {
        return Cache::has(self::cacheKey($device));
    }

    public function markOffline(Device $device): void
    {
        Cache::forget(self::cacheKey($device));

        DevicePresence::query()
            ->where('device_id', $device->id)
            ->update(['connection_status' => PresenceStatus::Offline]);
    }

    /**
     * Marks devices offline whose last heartbeat is older than the presence TTL.
     *
     * @return int Number of devices marked offline.
     */
    public function sweepStale(): int
    {
        return DevicePresence::query()
            ->where('connection_status', PresenceStatus::Online)
            ->where('last_heartbeat_at', '<', now()->subSeconds(config('chuweydesk.presence_ttl')))
            ->update(['connection_status' => PresenceStatus::Offline]);
    }
}
