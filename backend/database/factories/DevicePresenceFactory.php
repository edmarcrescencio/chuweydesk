<?php

namespace Database\Factories;

use App\Enums\PresenceStatus;
use App\Models\Device;
use App\Models\DevicePresence;
use Illuminate\Database\Eloquent\Factories\Factory;

/**
 * @extends Factory<DevicePresence>
 */
class DevicePresenceFactory extends Factory
{
    /**
     * @return array<string, mixed>
     */
    public function definition(): array
    {
        return [
            'device_id' => Device::factory(),
            'connection_status' => PresenceStatus::Online,
            'last_heartbeat_at' => now(),
        ];
    }
}
