<?php

namespace Database\Factories;

use App\Models\ConnectionPermission;
use App\Models\ConnectionSession;
use Illuminate\Database\Eloquent\Factories\Factory;

/**
 * @extends Factory<ConnectionPermission>
 */
class ConnectionPermissionFactory extends Factory
{
    /**
     * @return array<string, mixed>
     */
    public function definition(): array
    {
        return [
            'session_id' => ConnectionSession::factory(),
            'allow_view_screen' => true,
            'allow_mouse_control' => false,
            'allow_keyboard_control' => false,
        ];
    }
}
