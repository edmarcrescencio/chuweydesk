<?php

namespace Tests\Feature;

use App\Models\Device;
use App\Models\DeviceToken;
use App\Services\DeviceTokenService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use PHPUnit\Framework\Attributes\DataProvider;
use Tests\TestCase;

class DeviceApiTest extends TestCase
{
    use RefreshDatabase;

    /**
     * @return array{Device, string}
     */
    private function deviceWithToken(): array
    {
        $device = Device::factory()->create();
        $token = app(DeviceTokenService::class)->issue($device)['token'];

        return [$device, $token];
    }

    /**
     * @return array<string, array{string, string}>
     */
    public static function protectedRoutes(): array
    {
        return [
            'show' => ['GET', '/api/v1/devices/me'],
            'update' => ['PATCH', '/api/v1/devices/me'],
            'delete' => ['DELETE', '/api/v1/devices/me'],
            'heartbeat' => ['POST', '/api/v1/devices/me/heartbeat'],
            'rotate' => ['POST', '/api/v1/devices/me/token/rotate'],
        ];
    }

    #[DataProvider('protectedRoutes')]
    public function test_routes_require_a_token(string $method, string $uri): void
    {
        $this->json($method, $uri)->assertUnauthorized();
    }

    #[DataProvider('protectedRoutes')]
    public function test_routes_reject_an_unknown_token(string $method, string $uri): void
    {
        $this->withToken(DeviceTokenService::PREFIX.str_repeat('x', 48))->json($method, $uri)->assertUnauthorized();
    }

    public function test_api_returns_json_401_even_without_an_accept_header(): void
    {
        $this->get('/api/v1/devices/me')->assertUnauthorized()->assertJsonPath('message', 'Unauthenticated.');
    }

    public function test_expired_token_is_rejected(): void
    {
        [$device, $token] = $this->deviceWithToken();
        DeviceToken::query()->where('device_id', $device->id)->update(['expires_at' => now()->subSecond()]);

        $this->withToken($token)->getJson('/api/v1/devices/me')->assertUnauthorized();
    }

    public function test_revoked_token_is_rejected(): void
    {
        [$device, $token] = $this->deviceWithToken();
        DeviceToken::query()->where('device_id', $device->id)->update(['revoked_at' => now()]);

        $this->withToken($token)->getJson('/api/v1/devices/me')->assertUnauthorized();
    }

    public function test_show_returns_own_device_without_private_uuid(): void
    {
        [$device, $token] = $this->deviceWithToken();

        $this->withToken($token)->getJson('/api/v1/devices/me')
            ->assertOk()
            ->assertJsonPath('data.device_id', $device->device_id)
            ->assertJsonPath('data.online', false)
            ->assertJsonMissingPath('data.device_uuid')
            ->assertJsonMissingPath('data.id');
    }

    public function test_update_changes_name_and_logs_it(): void
    {
        [$device, $token] = $this->deviceWithToken();

        $this->withToken($token)->patchJson('/api/v1/devices/me', ['device_name' => '  Laptop  '])
            ->assertOk()
            ->assertJsonPath('data.device_name', 'Laptop');

        $this->assertSame('Laptop', $device->fresh()->device_name);
        $this->assertDatabaseHas('connection_logs', ['event_type' => 'device.updated', 'device_id' => $device->id]);
    }

    public function test_update_rejects_invalid_name(): void
    {
        [, $token] = $this->deviceWithToken();

        $this->withToken($token)->patchJson('/api/v1/devices/me', ['device_name' => ''])
            ->assertUnprocessable()
            ->assertJsonValidationErrors(['device_name']);
    }

    public function test_update_cannot_change_the_public_id(): void
    {
        [$device, $token] = $this->deviceWithToken();

        $this->withToken($token)->patchJson('/api/v1/devices/me', ['device_id' => '123456789'])->assertOk();

        $this->assertSame($device->device_id, $device->fresh()->device_id);
    }

    public function test_delete_removes_device_and_invalidates_its_token(): void
    {
        [$device, $token] = $this->deviceWithToken();

        $this->withToken($token)->deleteJson('/api/v1/devices/me')->assertNoContent();

        $this->assertModelMissing($device);
        $this->assertDatabaseHas('connection_logs', ['event_type' => 'device.deleted', 'device_id' => null]);
        $this->app['auth']->forgetGuards();
        $this->withToken($token)->getJson('/api/v1/devices/me')->assertUnauthorized();
    }

    public function test_rotation_issues_new_token_and_revokes_old_one(): void
    {
        [$device, $old] = $this->deviceWithToken();

        $new = $this->withToken($old)->postJson('/api/v1/devices/me/token/rotate')
            ->assertOk()
            ->json('token.value');

        $this->assertNotSame($old, $new);
        $this->app['auth']->forgetGuards();
        $this->withToken($old)->getJson('/api/v1/devices/me')->assertUnauthorized();
        $this->app['auth']->forgetGuards();
        $this->withToken($new)->getJson('/api/v1/devices/me')->assertOk()->assertJsonPath('data.device_id', $device->device_id);
    }
}
