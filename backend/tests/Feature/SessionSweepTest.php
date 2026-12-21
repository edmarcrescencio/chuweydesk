<?php

namespace Tests\Feature;

use App\Enums\SessionStatus;
use App\Events\ConnectionEvent;
use App\Models\ConnectionPermission;
use App\Models\ConnectionSession;
use App\Models\Device;
use App\Services\PresenceService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Event;
use Illuminate\Support\Str;
use Tests\TestCase;

/**
 * connections:sweep — approvals must not outlive their usefulness.
 */
class SessionSweepTest extends TestCase
{
    use RefreshDatabase;

    private Device $a;

    private Device $b;

    protected function setUp(): void
    {
        parent::setUp();
        Event::fake([ConnectionEvent::class]);
        // Durations are asserted exactly; don't let a slow run add a second.
        $this->freezeSecond();
        config(['chuweydesk.connect_timeout' => 120, 'chuweydesk.max_session_minutes' => 60, 'chuweydesk.presence_ttl' => 90]);
        $this->a = Device::factory()->create();
        $this->b = Device::factory()->create();
    }

    private function online(Device ...$devices): void
    {
        foreach ($devices as $d) {
            app(PresenceService::class)->heartbeat($d);
        }
    }

    /**
     * @param  array<string, mixed>  $attributes
     */
    private function makeSession(array $attributes): ConnectionSession
    {
        $s = ConnectionSession::factory()->create([
            'requester_device_id' => $this->a->id,
            'target_device_id' => $this->b->id,
            ...$attributes,
        ]);
        ConnectionPermission::factory()->create(['session_id' => $s->id]);

        return $s;
    }

    public function test_approved_session_that_never_connects_is_ended(): void
    {
        $this->online($this->a, $this->b);
        $stale = $this->makeSession(['status' => SessionStatus::Approved, 'approved_at' => now()->subSeconds(121)]);
        $fresh = $this->makeSession(['status' => SessionStatus::Approved, 'approved_at' => now()->subSeconds(30), 'session_uuid' => (string) Str::uuid()]);

        $this->artisan('connections:sweep')
            ->expectsOutput('Ended 1 session(s): 1 media timeout, 0 participant gone, 0 time limit.')
            ->assertSuccessful();

        $this->assertSame(SessionStatus::Disconnected, $stale->fresh()->status);
        $this->assertSame('media_timeout', $stale->fresh()->disconnect_reason);
        $this->assertSame(SessionStatus::Approved, $fresh->fresh()->status);
        Event::assertDispatched(ConnectionEvent::class, fn (ConnectionEvent $e) => $e->name === ConnectionEvent::DISCONNECTED && $e->recipient->is($this->b));
        Event::assertDispatched(ConnectionEvent::class, fn (ConnectionEvent $e) => $e->name === ConnectionEvent::DISCONNECTED && $e->recipient->is($this->a));
        $this->assertDatabaseHas('connection_logs', ['event_type' => 'session.ended_by_server', 'session_id' => $stale->id]);
    }

    public function test_session_is_ended_when_a_participant_goes_offline(): void
    {
        $this->online($this->a); // target never heartbeats: offline
        $session = $this->makeSession(['status' => SessionStatus::Connected, 'approved_at' => now(), 'started_at' => now()]);

        $this->artisan('connections:sweep')->assertSuccessful();

        $this->assertSame('network_lost', $session->fresh()->disconnect_reason);
    }

    public function test_session_is_ended_when_a_participant_is_deleted(): void
    {
        $this->online($this->a, $this->b);
        $session = $this->makeSession(['status' => SessionStatus::Connected, 'approved_at' => now(), 'started_at' => now()]);
        $this->b->delete();

        $this->artisan('connections:sweep')->assertSuccessful();

        $this->assertSame(SessionStatus::Disconnected, $session->fresh()->status);
    }

    public function test_connected_session_ends_at_the_time_limit(): void
    {
        $this->online($this->a, $this->b);
        $long = $this->makeSession(['status' => SessionStatus::Connected, 'approved_at' => now()->subMinutes(62), 'started_at' => now()->subMinutes(61)]);

        $this->artisan('connections:sweep')
            ->expectsOutput('Ended 1 session(s): 0 media timeout, 0 participant gone, 1 time limit.')
            ->assertSuccessful();

        $this->assertSame('time_limit', $long->fresh()->disconnect_reason);
        $this->assertSame(3660, $long->fresh()->duration_seconds);
    }

    public function test_healthy_and_finished_sessions_are_left_alone(): void
    {
        $this->online($this->a, $this->b);
        $live = $this->makeSession(['status' => SessionStatus::Connected, 'approved_at' => now()->subMinutes(5), 'started_at' => now()->subMinutes(5)]);
        $done = $this->makeSession(['status' => SessionStatus::Rejected, 'session_uuid' => (string) Str::uuid()]);

        $this->artisan('connections:sweep')->expectsOutput('Ended 0 session(s): 0 media timeout, 0 participant gone, 0 time limit.');

        $this->assertSame(SessionStatus::Connected, $live->fresh()->status);
        $this->assertSame(SessionStatus::Rejected, $done->fresh()->status);
    }

    public function test_time_limit_can_be_disabled(): void
    {
        config(['chuweydesk.max_session_minutes' => 0]);
        $this->online($this->a, $this->b);
        $long = $this->makeSession(['status' => SessionStatus::Connected, 'approved_at' => now()->subDays(2), 'started_at' => now()->subDays(2)]);

        $this->artisan('connections:sweep')->assertSuccessful();

        $this->assertSame(SessionStatus::Connected, $long->fresh()->status);
    }

    public function test_registration_has_a_daily_cap_per_address(): void
    {
        config(['chuweydesk.rate_limits.register' => 100, 'chuweydesk.rate_limits.register_daily' => 2]);
        $payload = fn () => ['device_uuid' => (string) Str::uuid(), 'device_name' => 'PC', 'platform' => 'windows', 'platform_version' => '10.0', 'application_version' => '0.1.0'];

        $this->postJson('/api/v1/devices/register', $payload())->assertCreated();
        $this->postJson('/api/v1/devices/register', $payload())->assertCreated();
        $this->postJson('/api/v1/devices/register', $payload())->assertTooManyRequests();
    }
}
