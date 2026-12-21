<?php

namespace Tests\Feature;

use App\Enums\AccessMode;
use App\Enums\DisconnectReason;
use App\Enums\SessionStatus;
use App\Events\ConnectionEvent;
use App\Models\ConnectionLog;
use App\Models\ConnectionSession;
use App\Models\Device;
use App\Services\DeviceTokenService;
use App\Services\PresenceService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Event;
use Illuminate\Testing\TestResponse;
use Tests\TestCase;

/**
 * Unattended access: the server only routes requests to devices that opted in, keeps
 * the password out of its hands, and enforces the failure lockout.
 */
class UnattendedAccessTest extends TestCase
{
    use RefreshDatabase;

    private Device $viewer;

    private Device $host;

    /** @var array<int, string> */
    private array $tokens = [];

    protected function setUp(): void
    {
        parent::setUp();
        config([
            'chuweydesk.request_ttl' => 60,
            'chuweydesk.rate_limits.connection_request' => 1000,
            'chuweydesk.unattended.window_minutes' => 15,
            'chuweydesk.unattended.max_failures_per_pair' => 3,
            'chuweydesk.unattended.max_failures_per_target' => 10,
            'chuweydesk.unattended.max_failures_per_requester' => 10,
        ]);
        Event::fake([ConnectionEvent::class]);

        $this->viewer = Device::factory()->create(['device_name' => 'Viewer']);
        $this->host = Device::factory()->create(['device_name' => 'Host']);
        app(PresenceService::class)->heartbeat($this->host);
    }

    private function as(Device $device): static
    {
        $this->app['auth']->forgetGuards();
        $this->tokens[$device->id] ??= app(DeviceTokenService::class)->issue($device)['token'];

        return $this->withToken($this->tokens[$device->id]);
    }

    private function enableUnattended(Device $device): void
    {
        $this->as($device)->patchJson('/api/v1/devices/me', ['unattended_enabled' => true])
            ->assertOk()->assertJsonPath('data.unattended_enabled', true);
    }

    private function requestUnattended(?Device $from = null): TestResponse
    {
        return $this->as($from ?? $this->viewer)->postJson('/api/v1/connections', [
            'target_device_id' => $this->host->device_id,
            'mode' => 'unattended',
            'permissions' => ['mouse' => true, 'keyboard' => true],
        ]);
    }

    /** Records a failed unattended attempt as the host would report it. */
    private function failedAttempt(Device $requester, ?Device $target = null): void
    {
        ConnectionSession::factory()->create([
            'requester_device_id' => $requester->id,
            'target_device_id' => ($target ?? $this->host)->id,
            'status' => SessionStatus::Disconnected,
            'access_mode' => AccessMode::Unattended,
            'disconnect_reason' => DisconnectReason::AuthFailed->value,
            'ended_at' => now(),
        ]);
    }

    public function test_devices_have_unattended_access_off_by_default(): void
    {
        $this->as($this->host)->getJson('/api/v1/devices/me')->assertOk()->assertJsonPath('data.unattended_enabled', false);
    }

    public function test_unattended_request_is_refused_when_the_host_has_not_enabled_it(): void
    {
        $this->requestUnattended()->assertStatus(409)->assertJsonPath('code', 'unattended_unavailable');
        $this->assertDatabaseCount('connection_sessions', 0);
    }

    public function test_unattended_request_reaches_the_host_with_its_mode(): void
    {
        $this->enableUnattended($this->host);

        $this->requestUnattended()->assertCreated()
            ->assertJsonPath('data.access_mode', 'unattended')
            ->assertJsonPath('data.status', 'awaiting_approval');

        Event::assertDispatched(ConnectionEvent::class, fn (ConnectionEvent $e) => $e->name === ConnectionEvent::REQUESTED
            && $e->recipient->is($this->host)
            && $e->broadcastWith()['access_mode'] === 'unattended');
        $this->assertTrue(ConnectionLog::query()->where('event_type', 'connection.requested')
            ->get()->contains(fn ($l) => ($l->event_details['mode'] ?? null) === 'unattended'));
    }

    public function test_the_request_never_carries_a_password(): void
    {
        $this->enableUnattended($this->host);

        $this->as($this->viewer)->postJson('/api/v1/connections', [
            'target_device_id' => $this->host->device_id, 'mode' => 'unattended', 'password' => 'should-not-be-stored',
        ])->assertCreated();

        $this->assertStringNotContainsString('should-not-be-stored', json_encode(ConnectionLog::query()->get()->toArray()));
        $this->assertStringNotContainsString('should-not-be-stored', json_encode(ConnectionSession::query()->get()->toArray()));
    }

    public function test_attended_requests_still_need_approval_and_default_to_attended(): void
    {
        $this->enableUnattended($this->host);

        $this->as($this->viewer)->postJson('/api/v1/connections', ['target_device_id' => $this->host->device_id])
            ->assertCreated()->assertJsonPath('data.access_mode', 'attended');
    }

    public function test_the_host_accepts_an_unattended_request_through_the_normal_accept_route(): void
    {
        $this->enableUnattended($this->host);
        $id = $this->requestUnattended()->json('data.session_id');

        // The viewer cannot approve its own unattended request.
        $this->as($this->viewer)->postJson("/api/v1/connections/{$id}/accept", ['permissions' => ['mouse' => true, 'keyboard' => true]])
            ->assertForbidden();

        // The host may narrow what was requested, never widen it.
        $this->as($this->host)->postJson("/api/v1/connections/{$id}/accept", ['permissions' => ['mouse' => true, 'keyboard' => false]])
            ->assertOk()->assertJsonPath('data.status', 'approved')->assertJsonPath('data.permissions.keyboard', false);
    }

    public function test_only_the_host_of_an_unattended_session_can_report_a_failed_password(): void
    {
        $this->enableUnattended($this->host);
        $id = $this->requestUnattended()->json('data.session_id');
        $this->as($this->host)->postJson("/api/v1/connections/{$id}/accept", ['permissions' => ['mouse' => true, 'keyboard' => true]])->assertOk();

        // The viewer cannot fake failures to lock other people out.
        $this->as($this->viewer)->postJson("/api/v1/connections/{$id}/disconnect", ['reason' => 'auth_failed'])
            ->assertStatus(422)->assertJsonPath('code', 'invalid_reason');

        $this->as($this->host)->postJson("/api/v1/connections/{$id}/disconnect", ['reason' => 'auth_failed'])
            ->assertOk()->assertJsonPath('data.disconnect_reason', 'auth_failed');
        $this->assertDatabaseHas('connection_logs', ['event_type' => 'unattended.auth_failed']);
    }

    public function test_auth_failed_is_not_accepted_for_attended_sessions(): void
    {
        $id = $this->as($this->viewer)->postJson('/api/v1/connections', ['target_device_id' => $this->host->device_id])->json('data.session_id');
        $this->as($this->host)->postJson("/api/v1/connections/{$id}/accept", ['permissions' => ['mouse' => false, 'keyboard' => false]])->assertOk();

        $this->as($this->host)->postJson("/api/v1/connections/{$id}/disconnect", ['reason' => 'auth_failed'])
            ->assertStatus(422)->assertJsonPath('code', 'invalid_reason');
    }

    public function test_repeated_failures_between_two_devices_lock_that_pair_out(): void
    {
        $this->enableUnattended($this->host);
        foreach (range(1, 3) as $_) {
            $this->failedAttempt($this->viewer);
        }

        $this->requestUnattended()->assertStatus(429)->assertJsonPath('code', 'unattended_locked');
        $this->assertDatabaseHas('connection_logs', ['event_type' => 'unattended.locked_out']);

        // Another viewer is unaffected, and so are attended requests from the locked one.
        $other = Device::factory()->create();
        $this->requestUnattended($other)->assertCreated();
        $this->as($this->viewer)->postJson('/api/v1/connections', ['target_device_id' => $this->host->device_id])->assertCreated();
    }

    public function test_many_failures_against_one_host_lock_it_for_everyone(): void
    {
        $this->enableUnattended($this->host);
        foreach (range(1, 10) as $_) {
            $this->failedAttempt(Device::factory()->create());
        }

        $this->requestUnattended()->assertStatus(429)->assertJsonPath('code', 'unattended_locked');
    }

    public function test_a_requester_failing_against_many_hosts_is_locked_out(): void
    {
        $this->enableUnattended($this->host);
        foreach (range(1, 10) as $_) {
            $this->failedAttempt($this->viewer, Device::factory()->create());
        }

        $this->requestUnattended()->assertStatus(429)->assertJsonPath('code', 'unattended_locked');
    }

    public function test_the_lockout_ends_after_the_window(): void
    {
        $this->enableUnattended($this->host);
        foreach (range(1, 3) as $_) {
            $this->failedAttempt($this->viewer);
        }
        $this->requestUnattended()->assertStatus(429);

        $this->travel(16)->minutes();
        app(PresenceService::class)->heartbeat($this->host);

        $this->requestUnattended()->assertCreated();
    }

    public function test_turning_unattended_off_refuses_new_requests_and_is_audited(): void
    {
        $this->enableUnattended($this->host);
        $this->as($this->host)->patchJson('/api/v1/devices/me', ['unattended_enabled' => false])
            ->assertOk()->assertJsonPath('data.unattended_enabled', false);

        $this->requestUnattended()->assertStatus(409)->assertJsonPath('code', 'unattended_unavailable');
        $this->assertTrue(ConnectionLog::query()->where('event_type', 'device.updated')->get()
            ->contains(fn ($l) => in_array('unattended_enabled', $l->event_details['fields'] ?? [], true)));
    }
}
