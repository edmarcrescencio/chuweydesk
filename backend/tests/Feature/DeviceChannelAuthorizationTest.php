<?php

namespace Tests\Feature;

use App\Models\Device;
use App\Services\DeviceTokenService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

/**
 * Private channel authorization for Reverb. Uses the real Pusher-protocol broadcaster
 * (with throwaway test credentials) because the null broadcaster authorizes anything.
 */
class DeviceChannelAuthorizationTest extends TestCase
{
    use RefreshDatabase;

    /**
     * Channels are registered on the broadcaster that is active when the application
     * boots, so the driver must be chosen before boot rather than with config().
     *
     * @var array<string, string>
     */
    private const ENV = [
        'BROADCAST_CONNECTION' => 'reverb',
        'REVERB_APP_KEY' => 'test-key',
        'REVERB_APP_SECRET' => 'test-secret',
        'REVERB_APP_ID' => 'test-app',
    ];

    /** @var array<string, string|false> */
    private array $previousEnv = [];

    protected function setUp(): void
    {
        foreach (self::ENV as $key => $value) {
            $this->previousEnv[$key] = getenv($key);
            putenv("{$key}={$value}");
            $_ENV[$key] = $_SERVER[$key] = $value;
        }

        parent::setUp();
    }

    protected function tearDown(): void
    {
        parent::tearDown();

        foreach ($this->previousEnv as $key => $value) {
            if ($value === false) {
                putenv($key);
                unset($_ENV[$key], $_SERVER[$key]);
            } else {
                putenv("{$key}={$value}");
                $_ENV[$key] = $_SERVER[$key] = $value;
            }
        }
    }

    private function token(Device $device): string
    {
        return app(DeviceTokenService::class)->issue($device)['token'];
    }

    public function test_device_can_subscribe_to_its_own_channel(): void
    {
        $device = Device::factory()->create();

        $this->withToken($this->token($device))
            ->postJson('/api/v1/broadcasting/auth', [
                'socket_id' => '1234.5678',
                'channel_name' => 'private-device.'.$device->device_id,
            ])
            ->assertOk()
            ->assertJsonStructure(['auth']);
    }

    public function test_device_cannot_subscribe_to_another_devices_channel(): void
    {
        $device = Device::factory()->create();
        $other = Device::factory()->create();

        $this->withToken($this->token($device))
            ->postJson('/api/v1/broadcasting/auth', [
                'socket_id' => '1234.5678',
                'channel_name' => 'private-device.'.$other->device_id,
            ])
            ->assertForbidden();
    }

    public function test_channel_auth_requires_a_device_token(): void
    {
        $device = Device::factory()->create();

        $this->postJson('/api/v1/broadcasting/auth', [
            'socket_id' => '1234.5678',
            'channel_name' => 'private-device.'.$device->device_id,
        ])->assertUnauthorized();
    }
}
