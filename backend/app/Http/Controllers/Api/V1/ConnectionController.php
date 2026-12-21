<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Http\Requests\Api\V1\AcceptConnectionRequest;
use App\Http\Requests\Api\V1\CreateConnectionRequest;
use App\Http\Requests\Api\V1\DisconnectRequest;
use App\Http\Resources\ConnectionSessionResource;
use App\Models\Device;
use App\Services\ConnectionService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

class ConnectionController extends Controller
{
    public function __construct(private ConnectionService $connections) {}

    public function store(CreateConnectionRequest $request): JsonResponse
    {
        $session = $this->connections->request(
            $this->device($request),
            $request->validated('target_device_id'),
            $request->requestedPermissions(),
            $request->accessMode(),
        );

        return ConnectionSessionResource::make($session->load(['requester', 'target', 'permissions']))
            ->response()
            ->setStatusCode(201);
    }

    public function show(Request $request, string $sessionId): ConnectionSessionResource
    {
        $this->connections->expireDue();

        return ConnectionSessionResource::make($this->connections->findForParticipant($this->device($request), $sessionId));
    }

    public function accept(AcceptConnectionRequest $request, string $sessionId): ConnectionSessionResource
    {
        $device = $this->device($request);
        $session = $this->connections->findForParticipant($device, $sessionId);

        return ConnectionSessionResource::make($this->connections->accept($device, $session, $request->grantedPermissions()));
    }

    public function reject(Request $request, string $sessionId): ConnectionSessionResource
    {
        $device = $this->device($request);

        return ConnectionSessionResource::make($this->connections->reject($device, $this->connections->findForParticipant($device, $sessionId)));
    }

    public function cancel(Request $request, string $sessionId): ConnectionSessionResource
    {
        $device = $this->device($request);

        return ConnectionSessionResource::make($this->connections->cancel($device, $this->connections->findForParticipant($device, $sessionId)));
    }

    public function disconnect(DisconnectRequest $request, string $sessionId): ConnectionSessionResource
    {
        $device = $this->device($request);
        $session = $this->connections->findForParticipant($device, $sessionId);

        return ConnectionSessionResource::make($this->connections->disconnect($device, $session, $request->reason()));
    }

    private function device(Request $request): Device
    {
        /** @var Device */
        return $request->user('device');
    }
}
