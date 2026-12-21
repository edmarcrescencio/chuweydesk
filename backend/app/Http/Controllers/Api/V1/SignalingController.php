<?php

namespace App\Http\Controllers\Api\V1;

use App\Events\SignalEvent;
use App\Exceptions\ConnectionException;
use App\Http\Controllers\Controller;
use App\Http\Requests\Api\V1\SignalRequest;
use App\Http\Resources\ConnectionSessionResource;
use App\Models\ConnectionSession;
use App\Models\Device;
use App\Services\AuditLogger;
use App\Services\ConnectionService;
use App\Services\IceServerService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Http\Response;

/**
 * WebRTC signaling for approved sessions (Workflow 2, steps 10–12).
 *
 * Direction is fixed: the controlled computer (target) sends the offer, the controller
 * (requester) answers, and both send ICE candidates. Signaling is only accepted while
 * the session holds an approval.
 */
class SignalingController extends Controller
{
    public function __construct(private ConnectionService $connections) {}

    public function iceServers(Request $request, string $sessionId, IceServerService $ice): JsonResponse
    {
        $session = $this->activeSession($request, $sessionId);

        return response()->json(['data' => $ice->forSession($session)]);
    }

    public function signal(SignalRequest $request, string $sessionId, AuditLogger $audit): Response
    {
        $device = $this->device($request);
        $session = $this->activeSession($request, $sessionId);
        $type = $request->validated('type');
        $isTarget = $session->target_device_id === $device->id;

        if (($type === 'offer' && ! $isTarget) || ($type === 'answer' && $isTarget)) {
            throw new ConnectionException('not_allowed', 'The controlled computer sends the offer; the controller answers.', 403);
        }

        $recipient = $isTarget ? $session->requester : $session->target;
        if ($recipient === null) {
            throw ConnectionException::invalidState('ended');
        }
        if ($type !== 'candidate') {
            // Record that negotiation happened, never the SDP itself.
            $audit->record("session.{$type}", $device, $session);
        }
        broadcast(new SignalEvent($session, $recipient, $type, $request->payload()));

        return response()->noContent();
    }

    /**
     * The controlled computer reports that media is flowing (approved → connected).
     */
    public function connected(Request $request, string $sessionId, AuditLogger $audit): ConnectionSessionResource
    {
        $device = $this->device($request);
        $session = $this->connections->markConnected($device, $this->connections->findForParticipant($device, $sessionId));
        $audit->record('session.connected', $device, $session);

        return ConnectionSessionResource::make($session);
    }

    private function activeSession(Request $request, string $sessionId): ConnectionSession
    {
        $session = $this->connections->findForParticipant($this->device($request), $sessionId);
        if (! $session->status->isActive()) {
            throw ConnectionException::invalidState($session->status->value);
        }

        return $session;
    }

    private function device(Request $request): Device
    {
        /** @var Device */
        return $request->user('device');
    }
}
