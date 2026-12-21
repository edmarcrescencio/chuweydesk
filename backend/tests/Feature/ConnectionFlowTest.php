<?php

namespace Tests\Feature;

use App\Enums\SessionStatus;
use App\Events\ConnectionEvent;
use App\Models\ConnectionSession;
use App\Models\Device;
use App\Services\DeviceTokenService;
use App\Services\PresenceService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Event;
use Tests\TestCase;

/**
 * Workflow 2 (connect) and 3 (incoming request): requester A asks target B.
 */
class ConnectionFlowTest extends TestCase
{
    use RefreshDatabase;

    private Device $a;

    private Device $b;

    /** @var array<int, string> */
    private array $tokens = [];

    protected function setUp(): void
    {
        parent::setUp();
        config(['chuweydesk.request_ttl' => 60]);
        Event::fake([ConnectionEvent::class]);

        $this->a = Device::factory()->create(['device_name' => 'Controller']);
        $this->b = Device::factory()->create(['device_name' => 'Host']);
        app(PresenceService::class)->heartbeat($this->b);
    }

    private function as(Device $device): static
    {
        $this->app['auth']->forgetGuards();
        $this->tokens[$device->id] ??= app(DeviceTokenService::class)->issue($device)['token'];

        return $this->withToken($this->tokens[$device->id]);
    }

    private function requestFromAToB(array $permissions = ['mouse' => true, 'keyboard' => true]): string
    {
        return $this->as($this->a)
            ->postJson('/api/v1/connections', ['target_device_id' => $this->b->device_id, 'permissions' => $permissions])
            ->assertCreated()
            ->json('data.session_id');
    }

    private function assertBroadcast(string $name, Device $recipient): void
    {
        Event::assertDispatched(ConnectionEvent::class, fn (ConnectionEvent $e) => $e->name === $name && $e->recipient->is($recipient));
    }

    // --- Requesting ------------------------------------------------------------------

    public function test_request_notifies_target_with_requester_identity(): void
    {
        $response = $this->as($this->a)->postJson('/api/v1/connections', ['target_device_id' => $this->b->device_id]);

        $response->assertCreated()
            ->assertJsonPath('data.status', 'awaiting_approval')
            ->assertJsonPath('data.role', 'requester')
            ->assertJsonPath('data.remote_device.device_id', $this->b->device_id)
            ->assertJsonPath('data.permissions', ['view_screen' => true, 'mouse' => true, 'keyboard' => true]);

        Event::assertDispatched(ConnectionEvent::class, function (ConnectionEvent $e): bool {
            $payload = $e->broadcastWith();

            return $e->name === ConnectionEvent::REQUESTED
                && $e->broadcastOn()[0]->name === 'private-device.'.$this->b->device_id
                && $payload['role'] === 'target'
                && $payload['remote_device'] === ['device_id' => $this->a->device_id, 'device_name' => 'Controller'];
        });
        $this->assertDatabaseHas('connection_logs', ['event_type' => 'connection.requested', 'device_id' => $this->a->id]);
    }

    public function test_requester_can_ask_for_view_only(): void
    {
        $this->as($this->a)
            ->postJson('/api/v1/connections', ['target_device_id' => $this->b->device_id, 'permissions' => ['mouse' => false, 'keyboard' => false]])
            ->assertCreated()
            ->assertJsonPath('data.permissions', ['view_screen' => true, 'mouse' => false, 'keyboard' => false]);
    }

    public function test_unknown_target_is_404(): void
    {
        $this->as($this->a)->postJson('/api/v1/connections', ['target_device_id' => '999999999'])
            ->assertNotFound()->assertJsonPath('code', 'device_not_found');
    }

    public function test_offline_target_is_rejected(): void
    {
        $offline = Device::factory()->create();

        $this->as($this->a)->postJson('/api/v1/connections', ['target_device_id' => $offline->device_id])
            ->assertConflict()->assertJsonPath('code', 'device_offline');
        Event::assertNotDispatched(ConnectionEvent::class);
    }

    public function test_cannot_connect_to_itself(): void
    {
        app(PresenceService::class)->heartbeat($this->a);

        $this->as($this->a)->postJson('/api/v1/connections', ['target_device_id' => $this->a->device_id])
            ->assertUnprocessable()->assertJsonPath('code', 'self_connection');
    }

    public function test_malformed_id_fails_validation(): void
    {
        $this->as($this->a)->postJson('/api/v1/connections', ['target_device_id' => '12ab'])
            ->assertUnprocessable()
            ->assertJsonValidationErrors(['target_device_id' => 'Enter a 9-digit ChuweyDesk ID.']);
    }

    public function test_only_one_pending_request_per_requester(): void
    {
        $this->requestFromAToB();

        $this->as($this->a)->postJson('/api/v1/connections', ['target_device_id' => $this->b->device_id])
            ->assertConflict()->assertJsonPath('code', 'request_pending');
    }

    public function test_target_accepts_at_most_three_pending_requests(): void
    {
        foreach (range(1, 3) as $_) {
            $this->as(Device::factory()->create())
                ->postJson('/api/v1/connections', ['target_device_id' => $this->b->device_id])->assertCreated();
        }

        $this->as($this->a)->postJson('/api/v1/connections', ['target_device_id' => $this->b->device_id])
            ->assertTooManyRequests()->assertJsonPath('code', 'target_busy');
    }

    // --- Answering ---------------------------------------------------------------------

    public function test_target_accepts_with_narrowed_permissions(): void
    {
        $id = $this->requestFromAToB();

        $this->as($this->b)->postJson("/api/v1/connections/{$id}/accept", ['permissions' => ['mouse' => true, 'keyboard' => false]])
            ->assertOk()
            ->assertJsonPath('data.status', 'approved')
            ->assertJsonPath('data.role', 'target')
            ->assertJsonPath('data.permissions', ['view_screen' => true, 'mouse' => true, 'keyboard' => false]);

        $this->assertBroadcast(ConnectionEvent::ACCEPTED, $this->a);
        $this->assertNotNull(ConnectionSession::query()->sole()->approved_at);
    }

    public function test_accept_without_permissions_grants_view_only(): void
    {
        $id = $this->requestFromAToB();

        $this->as($this->b)->postJson("/api/v1/connections/{$id}/accept")
            ->assertOk()
            ->assertJsonPath('data.permissions', ['view_screen' => true, 'mouse' => false, 'keyboard' => false]);
    }

    public function test_target_cannot_grant_more_than_was_requested(): void
    {
        $id = $this->requestFromAToB(['mouse' => false, 'keyboard' => false]);

        $this->as($this->b)->postJson("/api/v1/connections/{$id}/accept", ['permissions' => ['mouse' => true]])
            ->assertUnprocessable()->assertJsonPath('code', 'permission_not_requested');
        $this->assertSame(SessionStatus::AwaitingApproval, ConnectionSession::query()->sole()->status);
    }

    public function test_requester_cannot_accept_its_own_request(): void
    {
        $id = $this->requestFromAToB();

        $this->as($this->a)->postJson("/api/v1/connections/{$id}/accept")->assertForbidden();
        $this->assertSame(SessionStatus::AwaitingApproval, ConnectionSession::query()->sole()->status);
    }

    public function test_third_device_cannot_see_or_answer_the_request(): void
    {
        $id = $this->requestFromAToB();
        $stranger = Device::factory()->create();

        $this->as($stranger)->getJson("/api/v1/connections/{$id}")->assertNotFound();
        $this->as($stranger)->postJson("/api/v1/connections/{$id}/accept")->assertNotFound();
        $this->as($stranger)->postJson("/api/v1/connections/{$id}/disconnect")->assertNotFound();
    }

    public function test_target_rejects_and_requester_is_told(): void
    {
        $id = $this->requestFromAToB();

        $this->as($this->b)->postJson("/api/v1/connections/{$id}/reject")
            ->assertOk()->assertJsonPath('data.status', 'rejected');

        $this->assertBroadcast(ConnectionEvent::REJECTED, $this->a);
        $this->as($this->a)->getJson("/api/v1/connections/{$id}")->assertJsonPath('data.status', 'rejected');
    }

    public function test_rejected_request_cannot_be_accepted_later(): void
    {
        $id = $this->requestFromAToB();
        $this->as($this->b)->postJson("/api/v1/connections/{$id}/reject")->assertOk();

        $this->as($this->b)->postJson("/api/v1/connections/{$id}/accept")
            ->assertConflict()->assertJsonPath('code', 'invalid_state');
    }

    public function test_requester_cancels_and_target_is_told(): void
    {
        $id = $this->requestFromAToB();

        $this->as($this->b)->postJson("/api/v1/connections/{$id}/cancel")->assertForbidden();
        $this->as($this->a)->postJson("/api/v1/connections/{$id}/cancel")
            ->assertOk()->assertJsonPath('data.status', 'cancelled');

        $this->assertBroadcast(ConnectionEvent::CANCELLED, $this->b);
    }

    // --- Expiry ------------------------------------------------------------------------

    public function test_accept_after_expiry_fails_and_both_sides_are_told(): void
    {
        $id = $this->requestFromAToB();
        $this->travel(61)->seconds();

        $this->as($this->b)->postJson("/api/v1/connections/{$id}/accept")
            ->assertConflict()->assertJsonPath('code', 'request_expired');

        $this->assertSame(SessionStatus::Expired, ConnectionSession::query()->sole()->status);
        $this->assertBroadcast(ConnectionEvent::EXPIRED, $this->a);
        $this->assertBroadcast(ConnectionEvent::EXPIRED, $this->b);
    }

    public function test_expire_command_expires_only_overdue_requests(): void
    {
        $this->requestFromAToB();
        $fresh = ConnectionSession::factory()->create(['expires_at' => now()->addSeconds(30)]);
        $this->travel(61)->seconds();
        $fresh->update(['expires_at' => now()->addSeconds(30)]);

        $this->artisan('connections:expire')->expectsOutput('Expired 1 request(s).')->assertSuccessful();

        $this->assertSame(SessionStatus::AwaitingApproval, $fresh->fresh()->status);
    }

    public function test_expired_request_no_longer_blocks_a_new_one(): void
    {
        $this->requestFromAToB();
        $this->travel(61)->seconds();
        app(PresenceService::class)->heartbeat($this->b);

        $this->requestFromAToB();
    }

    // --- Disconnect & history ------------------------------------------------------------

    public function test_either_side_can_disconnect_an_approved_session(): void
    {
        $id = $this->requestFromAToB();
        $this->as($this->b)->postJson("/api/v1/connections/{$id}/accept")->assertOk();
        $this->travel(42)->seconds();

        $this->as($this->b)->postJson("/api/v1/connections/{$id}/disconnect", ['reason' => 'user_ended'])
            ->assertOk()
            ->assertJsonPath('data.status', 'disconnected')
            ->assertJsonPath('data.duration_seconds', 42)
            ->assertJsonPath('data.disconnect_reason', 'user_ended');

        $this->assertBroadcast(ConnectionEvent::DISCONNECTED, $this->a);
    }

    public function test_pending_request_cannot_be_disconnected(): void
    {
        $id = $this->requestFromAToB();

        $this->as($this->a)->postJson("/api/v1/connections/{$id}/disconnect")
            ->assertConflict()->assertJsonPath('code', 'invalid_state');
    }

    public function test_disconnect_reason_is_validated(): void
    {
        $id = $this->requestFromAToB();

        $this->as($this->a)->postJson("/api/v1/connections/{$id}/disconnect", ['reason' => 'because'])
            ->assertUnprocessable()->assertJsonValidationErrors(['reason']);
    }

    public function test_history_lists_sessions_for_participants_only(): void
    {
        $id = $this->requestFromAToB();
        $this->as($this->b)->postJson("/api/v1/connections/{$id}/reject")->assertOk();

        $this->as($this->a)->getJson('/api/v1/history')
            ->assertOk()
            ->assertJsonPath('data.0.session_id', $id)
            ->assertJsonPath('data.0.role', 'requester')
            ->assertJsonPath('data.0.status', 'rejected');
        $this->as($this->b)->getJson('/api/v1/history')->assertJsonPath('data.0.role', 'target');
        $this->as(Device::factory()->create())->getJson('/api/v1/history')->assertJsonCount(0, 'data');
        $this->as($this->a)->getJson("/api/v1/history/{$id}")->assertOk();
    }
}
