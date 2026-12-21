<?php

namespace App\Events;

use App\Http\Resources\ConnectionSessionResource;
use App\Models\ConnectionSession;
use App\Models\Device;
use Illuminate\Broadcasting\InteractsWithSockets;
use Illuminate\Broadcasting\PrivateChannel;
use Illuminate\Contracts\Broadcasting\ShouldBroadcastNow;
use Illuminate\Foundation\Events\Dispatchable;
use Illuminate\Queue\SerializesModels;

/**
 * A change to a connection session, delivered to one participant on their private
 * device channel. The payload is the session as that participant sees it, so each side
 * only learns the other side's public ID and name.
 *
 * Broadcast synchronously (no queue): connection requests are time-critical and
 * short-lived.
 */
class ConnectionEvent implements ShouldBroadcastNow
{
    use Dispatchable, InteractsWithSockets, SerializesModels;

    public const REQUESTED = 'connection.requested';

    public const ACCEPTED = 'connection.accepted';

    public const REJECTED = 'connection.rejected';

    public const CANCELLED = 'connection.cancelled';

    public const EXPIRED = 'connection.expired';

    public const CONNECTED = 'session.connected';

    public const DISCONNECTED = 'session.disconnected';

    public function __construct(
        public string $name,
        public ConnectionSession $session,
        public Device $recipient,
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
        return $this->name;
    }

    /**
     * @return array<string, mixed>
     */
    public function broadcastWith(): array
    {
        return ConnectionSessionResource::forViewer($this->session, $this->recipient);
    }
}
