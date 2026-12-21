<?php

namespace App\Http\Resources;

use App\Models\ConnectionSession;
use App\Models\Device;
use Illuminate\Http\Request;
use Illuminate\Http\Resources\Json\JsonResource;

/**
 * A session from one participant's point of view: `role` says whether the viewer
 * requested it or is being asked, and `remote_device` is the other side.
 *
 * @mixin ConnectionSession
 */
class ConnectionSessionResource extends JsonResource
{
    /**
     * @return array<string, mixed>
     */
    public function toArray(Request $request): array
    {
        /** @var Device $viewer */
        $viewer = $request->user('device');

        return self::forViewer($this->resource, $viewer);
    }

    /**
     * @return array<string, mixed>
     */
    public static function forViewer(ConnectionSession $session, Device $viewer): array
    {
        $isRequester = $session->requester_device_id === $viewer->id;
        $remote = $isRequester ? $session->target : $session->requester;
        $permissions = $session->permissions;

        return [
            'session_id' => $session->session_uuid,
            'status' => $session->status->value,
            'role' => $isRequester ? 'requester' : 'target',
            'access_mode' => $session->access_mode?->value ?? 'attended',
            'remote_device' => $remote === null ? null : [
                'device_id' => $remote->device_id,
                'device_name' => $remote->device_name,
            ],
            'permissions' => [
                'view_screen' => (bool) $permissions?->allow_view_screen,
                'mouse' => (bool) $permissions?->allow_mouse_control,
                'keyboard' => (bool) $permissions?->allow_keyboard_control,
            ],
            'requested_at' => $session->created_at?->toIso8601String(),
            'expires_at' => $session->expires_at?->toIso8601String(),
            'approved_at' => $session->approved_at?->toIso8601String(),
            'started_at' => $session->started_at?->toIso8601String(),
            'ended_at' => $session->ended_at?->toIso8601String(),
            'duration_seconds' => $session->duration_seconds,
            'disconnect_reason' => $session->disconnect_reason,
        ];
    }
}
