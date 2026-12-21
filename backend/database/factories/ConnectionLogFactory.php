<?php

namespace Database\Factories;

use App\Models\ConnectionLog;
use App\Models\Device;
use Illuminate\Database\Eloquent\Factories\Factory;

/**
 * @extends Factory<ConnectionLog>
 */
class ConnectionLogFactory extends Factory
{
    /**
     * @return array<string, mixed>
     */
    public function definition(): array
    {
        return [
            'device_id' => Device::factory(),
            'event_type' => 'device.registered',
            'event_details' => null,
            'ip_address' => fake()->ipv4(),
        ];
    }
}
