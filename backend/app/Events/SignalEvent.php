<?php

namespace App\Events;

use App\Models\ConnectionSession;
use App\Models\Device;
use Illuminate\Broadcasting\InteractsWithSockets;
use Illuminate\Broadcasting\PrivateChannel;
use Illuminate\Contracts\Broadcasting\ShouldBroadcastNow;
use Illuminate\Foundation\Events\Dispatchable;

/**
 * WebRTC signaling relayed from one participant to the other: `session.offer`,
 * `session.answer` or `session.ice_candidate`. The server never stores these (SDP and
 * candidates contain network addresses); it only checks who may send what.
 */
class SignalEvent implements ShouldBroadcastNow
{
    use Dispatchable, InteractsWithSockets;

    public const TYPES = [
        'offer' => 'session.offer',
        'answer' => 'session.answer',
        'candidate' => 'session.ice_candidate',
    ];

    /**
     * @param  array<string, mixed>  $payload  `sdp` for offer/answer, `candidate` for candidates
     */
    public function __construct(
        public ConnectionSession $session,
        public Device $recipient,
        public string $type,
        public array $payload,
    ) {}

    /**
     * @return array<int, PrivateChannel>
     */
    public function broadcastOn(): array
    {
        return [new PrivateChannel('device.'.$this->recipient->device_id)];
    }

    public function broadcastAs(): string
    {
        return self::TYPES[$this->type];
    }

    /**
     * @return array<string, mixed>
     */
    public function broadcastWith(): array
    {
        return ['session_id' => $this->session->session_uuid, 'type' => $this->type, ...$this->payload];
    }
}
