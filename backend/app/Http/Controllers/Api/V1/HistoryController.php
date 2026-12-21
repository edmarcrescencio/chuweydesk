<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Http\Resources\ConnectionSessionResource;
use App\Models\ConnectionSession;
use App\Models\Device;
use App\Services\ConnectionService;
use Illuminate\Http\Request;
use Illuminate\Http\Resources\Json\AnonymousResourceCollection;

class HistoryController extends Controller
{
    /**
     * GET /api/v1/history — sessions this device took part in, newest first.
     */
    public function index(Request $request): AnonymousResourceCollection
    {
        /** @var Device $device */
        $device = $request->user('device');

        $sessions = ConnectionSession::query()
            ->where(fn ($q) => $q->where('requester_device_id', $device->id)->orWhere('target_device_id', $device->id))
            ->with(['requester', 'target', 'permissions'])
            ->latest('id')
            ->paginate(min(100, max(1, $request->integer('per_page', 25))));

        return ConnectionSessionResource::collection($sessions);
    }

    /**
     * GET /api/v1/history/{sessionId}
     */
    public function show(Request $request, string $sessionId, ConnectionService $connections): ConnectionSessionResource
    {
        return ConnectionSessionResource::make($connections->findForParticipant($request->user('device'), $sessionId));
    }
}
