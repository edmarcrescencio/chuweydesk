<?php

namespace App\Http\Resources;

use App\Models\Device;
use App\Services\PresenceService;
use Illuminate\Http\Request;
use Illuminate\Http\Resources\Json\JsonResource;
use Illuminate\Support\Facades\Cache;

/**
 * What any authenticated device may learn about another device from its ID: enough to
 * confirm who it is connecting to, nothing more.
 *
 * @mixin Device
 */
class PublicDeviceResource extends JsonResource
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
            'online' => Cache::has(PresenceService::cacheKey($this->resource)),
        ];
    }
}
