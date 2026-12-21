<?php

namespace Tests\Feature;

use App\Models\Device;
use App\Services\DeviceTokenService;
use App\Services\PresenceService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class DeviceLookupTest extends TestCase
{
    use RefreshDatabase;

    private string $token;

    protected function setUp(): void
    {
        parent::setUp();
        $this->token = app(DeviceTokenService::class)->issue(Device::factory()->create())['token'];
    }

    public function test_lookup_returns_public_fields_only(): void
    {
        $other = Device::factory()->create(['device_name' => 'Reception']);

        $this->withToken($this->token)->getJson("/api/v1/devices/{$other->device_id}")
            ->assertOk()
            ->assertExactJson(['data' => [
                'device_id' => $other->device_id,
                'device_name' => 'Reception',
                'platform' => 'windows',
                'online' => false,
            ]]);
    }

    public function test_status_reflects_presence(): void
    {
        $other = Device::factory()->create();
        app(PresenceService::class)->heartbeat($other);

        $this->withToken($this->token)->getJson("/api/v1/devices/{$other->device_id}/status")
            ->assertOk()
            ->assertJsonPath('data.online', true);
    }

    public function test_unknown_id_is_a_generic_404(): void
    {
        $this->withToken($this->token)->getJson('/api/v1/devices/999999999')
            ->assertNotFound()
            ->assertExactJson(['message' => 'Not found.', 'code' => 'not_found']);
    }

    public function test_lookup_requires_authentication(): void
    {
        $other = Device::factory()->create();

        $this->getJson("/api/v1/devices/{$other->device_id}")->assertUnauthorized();
    }

    public function test_lookup_is_rate_limited(): void
    {
        config(['chuweydesk.rate_limits.lookup' => 2]);

        $this->withToken($this->token)->getJson('/api/v1/devices/999999991')->assertNotFound();
        $this->withToken($this->token)->getJson('/api/v1/devices/999999992')->assertNotFound();
        $this->withToken($this->token)->getJson('/api/v1/devices/999999993')->assertTooManyRequests();
    }

    public function test_realtime_config_names_the_devices_own_channel(): void
    {
        $device = Device::factory()->create();
        $token = app(DeviceTokenService::class)->issue($device)['token'];

        $this->withToken($token)->getJson('/api/v1/realtime')
            ->assertOk()
            ->assertJsonPath('data.channel', 'private-device.'.$device->device_id)
            ->assertJsonMissingPath('data.secret');
    }
}
