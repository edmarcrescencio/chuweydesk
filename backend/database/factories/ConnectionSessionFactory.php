<?php

namespace Database\Factories;

use App\Enums\AccessMode;
use App\Enums\SessionStatus;
use App\Models\ConnectionSession;
use App\Models\Device;
use Illuminate\Database\Eloquent\Factories\Factory;
use Illuminate\Support\Str;

/**
 * @extends Factory<ConnectionSession>
 */
class ConnectionSessionFactory extends Factory
{
    /**
     * @return array<string, mixed>
     */
    public function definition(): array
    {
        return [
            'session_uuid' => (string) Str::uuid(),
            'requester_device_id' => Device::factory(),
            'target_device_id' => Device::factory(),
            'status' => SessionStatus::AwaitingApproval,
            'access_mode' => AccessMode::Attended,
            'expires_at' => now()->addSeconds(60),
        ];
    }
}
