<?php

namespace App\Http\Resources;

use App\Models\Device;
use App\Services\PresenceService;
use Illuminate\Http\Request;
use Illuminate\Http\Resources\Json\JsonResource;
use Illuminate\Support\Facades\Cache;

/**
 * The authenticated device's own view of itself. The private device_uuid is never
 * included.
 *
 * @mixin Device
 */
class DeviceResource extends JsonResource
{
    /**
     * @return array<string, mixed>
     */
    public function toArray(Request $request): array
    {
        return [
            'device_id' => $this->device_id,
            'device_name' => $this->device_name,
            'platform' => $this->platform->value,
            'platform_version' => $this->platform_version,
            'application_version' => $this->application_version,
            'unattended_enabled' => (bool) $this->unattended_enabled,
            'online' => Cache::has(PresenceService::cacheKey($this->resource)),
            'last_seen_at' => $this->last_seen_at?->toIso8601String(),
            'created_at' => $this->created_at?->toIso8601String(),
        ];
    }
}
