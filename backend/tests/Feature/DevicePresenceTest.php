<?php

namespace Tests\Feature;

use App\Enums\PresenceStatus;
use App\Models\Device;
use App\Models\DevicePresence;
use App\Services\DeviceTokenService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Tests\TestCase;

class DevicePresenceTest extends TestCase
{
    use RefreshDatabase;

    private Device $device;

    private string $token;

    protected function setUp(): void
    {
        parent::setUp();
        config(['chuweydesk.presence_ttl' => 90, 'chuweydesk.heartbeat_interval' => 30]);
        $this->device = Device::factory()->create(['last_seen_at' => null]);
        $this->token = app(DeviceTokenService::class)->issue($this->device)['token'];
    }

    public function test_heartbeat_marks_device_online(): void
    {
        $this->withToken($this->token)->postJson('/api/v1/devices/me/heartbeat')
            ->assertOk()
            ->assertJsonPath('online', true)
            ->assertJsonPath('next_heartbeat_in', 30);

        $this->assertSame(PresenceStatus::Online, DevicePresence::query()->sole()->connection_status);
        $this->assertNotNull($this->device->fresh()->last_seen_at);
        $this->withToken($this->token)->getJson('/api/v1/devices/me')->assertJsonPath('data.online', true);
    }

    public function test_device_goes_offline_when_heartbeats_stop(): void
    {
        $this->withToken($this->token)->postJson('/api/v1/devices/me/heartbeat')->assertOk();

        $this->travel(91)->seconds();

        $this->withToken($this->token)->getJson('/api/v1/devices/me')->assertJsonPath('data.online', false);
    }

    public function test_sweep_marks_stale_rows_offline_and_keeps_fresh_ones(): void
    {
        $stale = DevicePresence::factory()->create(['last_heartbeat_at' => now()->subSeconds(120)]);
        $fresh = DevicePresence::factory()->create(['last_heartbeat_at' => now()->subSeconds(10)]);

        $this->artisan('presence:sweep')->expectsOutput('Marked 1 device(s) offline.')->assertSuccessful();

        $this->assertSame(PresenceStatus::Offline, $stale->fresh()->connection_status);
        $this->assertSame(PresenceStatus::Online, $fresh->fresh()->connection_status);
    }

    public function test_deleted_device_is_no_longer_online(): void
    {
        $this->withToken($this->token)->postJson('/api/v1/devices/me/heartbeat')->assertOk();
        $this->withToken($this->token)->deleteJson('/api/v1/devices/me')->assertNoContent();

        $this->assertSame(0, DevicePresence::query()->count());
        $this->assertFalse(cache()->has('presence:device:'.$this->device->id));
    }
}
