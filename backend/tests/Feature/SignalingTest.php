<?php

namespace Tests\Feature;

use App\Enums\SessionStatus;
use App\Events\ConnectionEvent;
use App\Events\SignalEvent;
use App\Models\ConnectionPermission;
use App\Models\ConnectionSession;
use App\Models\Device;
use App\Services\DeviceTokenService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Facades\Event;
use Tests\TestCase;

/**
 * WebRTC signaling relay: target offers, requester answers, both trickle candidates.
 */
class SignalingTest extends TestCase
{
    use RefreshDatabase;

    private const SDP = "v=0\r\no=- 1 2 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\n";

    private ConnectionSession $session;

    /** @var array<int, string> */
    private array $tokens = [];

    protected function setUp(): void
    {
        parent::setUp();
        Event::fake([SignalEvent::class, ConnectionEvent::class]);
        config([
            'chuweydesk.turn.stun_urls' => 'stun:turn.example.com:3478',
            'chuweydesk.turn.turn_urls' => 'turn:turn.example.com:3478?transport=udp, turn:turn.example.com:3478?transport=tcp',
            'chuweydesk.turn.secret' => 'test-turn-secret',
            'chuweydesk.turn.ttl' => 600,
        ]);
        $this->session = ConnectionSession::factory()->create([
            'status' => SessionStatus::Approved,
            'approved_at' => now(),
        ]);
        ConnectionPermission::factory()->create(['session_id' => $this->session->id]);
    }

    private function as(Device $device): static
    {
        $this->app['auth']->forgetGuards();
        $this->tokens[$device->id] ??= app(DeviceTokenService::class)->issue($device)['token'];

        return $this->withToken($this->tokens[$device->id]);
    }

    private function url(string $path): string
    {
        return "/api/v1/connections/{$this->session->session_uuid}/{$path}";
    }

    public function test_target_offer_is_relayed_to_requester_only(): void
    {
        $this->as($this->session->target)->postJson($this->url('signal'), ['type' => 'offer', 'sdp' => self::SDP])->assertNoContent();

        Event::assertDispatched(SignalEvent::class, function (SignalEvent $e): bool {
            return $e->broadcastAs() === 'session.offer'
                && $e->recipient->is($this->session->requester)
                && $e->broadcastWith() === ['session_id' => $this->session->session_uuid, 'type' => 'offer', 'sdp' => self::SDP];
        });
        $this->assertDatabaseHas('connection_logs', ['event_type' => 'session.offer', 'event_details' => null]);
    }

    public function test_requester_answer_is_relayed_to_target(): void
    {
        $this->as($this->session->requester)->postJson($this->url('signal'), ['type' => 'answer', 'sdp' => self::SDP])->assertNoContent();

        Event::assertDispatched(SignalEvent::class, fn (SignalEvent $e) => $e->broadcastAs() === 'session.answer' && $e->recipient->is($this->session->target));
    }

    public function test_answer_carries_the_viewers_stream_preference(): void
    {
        $this->as($this->session->requester)
            ->postJson($this->url('signal'), ['type' => 'answer', 'sdp' => self::SDP, 'quality' => 'low_bandwidth', 'max_fps' => 15])
            ->assertNoContent();

        Event::assertDispatched(SignalEvent::class, fn (SignalEvent $e) => $e->broadcastWith() === [
            'session_id' => $this->session->session_uuid, 'type' => 'answer', 'sdp' => self::SDP, 'quality' => 'low_bandwidth', 'max_fps' => 15,
        ]);
    }

    public function test_stream_preference_is_validated_and_only_allowed_on_answers(): void
    {
        $this->as($this->session->requester)
            ->postJson($this->url('signal'), ['type' => 'answer', 'sdp' => self::SDP, 'quality' => 'ultra', 'max_fps' => 500])
            ->assertUnprocessable()->assertJsonValidationErrors(['quality', 'max_fps']);
        $this->as($this->session->target)
            ->postJson($this->url('signal'), ['type' => 'offer', 'sdp' => self::SDP, 'quality' => 'balanced'])
            ->assertUnprocessable()->assertJsonValidationErrors(['quality']);
    }

    public function test_both_sides_can_send_candidates(): void
    {
        $candidate = ['candidate' => 'candidate:1 1 udp 2130706431 10.0.0.2 50000 typ host', 'sdpMid' => '0', 'sdpMLineIndex' => 0];

        $this->as($this->session->requester)->postJson($this->url('signal'), ['type' => 'candidate', 'candidate' => $candidate])->assertNoContent();
        $this->as($this->session->target)->postJson($this->url('signal'), ['type' => 'candidate', 'candidate' => [...$candidate, 'candidate' => '']])->assertNoContent();

        Event::assertDispatchedTimes(SignalEvent::class, 2);
        $this->assertDatabaseMissing('connection_logs', ['event_type' => 'session.candidate']);
    }

    public function test_offer_and_answer_directions_are_enforced(): void
    {
        $this->as($this->session->requester)->postJson($this->url('signal'), ['type' => 'offer', 'sdp' => self::SDP])->assertForbidden();
        $this->as($this->session->target)->postJson($this->url('signal'), ['type' => 'answer', 'sdp' => self::SDP])->assertForbidden();
        Event::assertNotDispatched(SignalEvent::class);
    }

    public function test_signaling_requires_an_approved_session(): void
    {
        foreach ([SessionStatus::AwaitingApproval, SessionStatus::Rejected, SessionStatus::Disconnected] as $status) {
            $this->session->update(['status' => $status]);
            $this->as($this->session->target)->postJson($this->url('signal'), ['type' => 'offer', 'sdp' => self::SDP])
                ->assertConflict()->assertJsonPath('code', 'invalid_state');
        }
        Event::assertNotDispatched(SignalEvent::class);
    }

    public function test_strangers_cannot_signal_or_get_turn_credentials(): void
    {
        $stranger = Device::factory()->create();

        $this->as($stranger)->postJson($this->url('signal'), ['type' => 'candidate', 'candidate' => ['candidate' => '']])->assertNotFound();
        $this->as($stranger)->getJson($this->url('ice-servers'))->assertNotFound();
    }

    public function test_signal_payload_is_validated(): void
    {
        $target = $this->session->target;

        $this->as($target)->postJson($this->url('signal'), ['type' => 'offer', 'sdp' => 'not sdp'])->assertUnprocessable()->assertJsonValidationErrors(['sdp']);
        $this->as($target)->postJson($this->url('signal'), ['type' => 'offer', 'sdp' => self::SDP.str_repeat('a', 20_000)])->assertUnprocessable();
        $this->as($target)->postJson($this->url('signal'), ['type' => 'renegotiate'])->assertUnprocessable()->assertJsonValidationErrors(['type']);
        $this->as($target)->postJson($this->url('signal'), ['type' => 'candidate', 'sdp' => self::SDP, 'candidate' => ['candidate' => '']])
            ->assertUnprocessable()->assertJsonValidationErrors(['sdp']);
    }

    public function test_ice_servers_include_short_lived_turn_credentials(): void
    {
        $this->freezeTime();
        $data = $this->as($this->session->requester)->getJson($this->url('ice-servers'))->assertOk()->json('data');

        $this->assertSame(['stun:turn.example.com:3478'], $data['ice_servers'][0]['urls']);
        $turn = $data['ice_servers'][1];
        $this->assertCount(2, $turn['urls']);
        $expected = now()->addSeconds(600)->getTimestamp().':'.$this->session->session_uuid;
        $this->assertSame($expected, $turn['username']);
        // coturn REST API: base64(HMAC-SHA1(secret, username)).
        $this->assertSame(base64_encode(hash_hmac('sha1', $expected, 'test-turn-secret', true)), $turn['credential']);
        $this->assertStringNotContainsString('test-turn-secret', json_encode($data));
    }

    public function test_turn_is_omitted_without_a_secret(): void
    {
        config(['chuweydesk.turn.secret' => null]);

        $this->as($this->session->requester)->getJson($this->url('ice-servers'))
            ->assertOk()->assertJsonCount(1, 'data.ice_servers');
    }

    public function test_target_marks_session_connected_and_duration_counts_from_then(): void
    {
        $this->travel(5)->seconds();
        $this->as($this->session->requester)->postJson($this->url('connected'))->assertForbidden();
        $this->as($this->session->target)->postJson($this->url('connected'))
            ->assertOk()->assertJsonPath('data.status', 'connected');
        $this->as($this->session->target)->postJson($this->url('connected'))->assertOk();

        Event::assertDispatched(ConnectionEvent::class, fn (ConnectionEvent $e) => $e->name === ConnectionEvent::CONNECTED && $e->recipient->is($this->session->requester));
        $this->travel(30)->seconds();

        $this->as($this->session->requester)->postJson($this->url('disconnect'))
            ->assertOk()->assertJsonPath('data.duration_seconds', 30);
    }
}
