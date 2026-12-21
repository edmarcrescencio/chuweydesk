<?php

namespace Database\Factories;

use App\Enums\Platform;
use App\Models\Device;
use Illuminate\Database\Eloquent\Factories\Factory;
use Illuminate\Support\Str;

/**
 * @extends Factory<Device>
 */
class DeviceFactory extends Factory
{
    /**
     * @return array<string, mixed>
     */
    public function definition(): array
    {
        return [
            'device_uuid' => (string) Str::uuid(),
            'device_id' => (string) fake()->unique()->numberBetween(100_000_000, 999_999_999),
            'device_name' => fake()->bothify('DESKTOP-??##??'),
            'platform' => Platform::Windows,
            'platform_version' => '10.0.26100',
            'application_version' => '0.1.0',
            'last_seen_at' => now(),
        ];
    }
}
