<?php

namespace App\Services;

use App\Enums\AccessMode;
use App\Enums\DisconnectReason;
use App\Enums\SessionStatus;
use App\Events\ConnectionEvent;
use App\Exceptions\ConnectionException;
use App\Models\ConnectionSession;
use App\Models\Device;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Str;

/**
 * Connection request lifecycle (Workflow 2 and 3).
 *
 * Every state change runs in a transaction with the session row locked, so racing
 * actions (accept vs. expiry, cancel vs. reject) resolve to exactly one outcome; the
 * loser gets `invalid_state`. Who may perform each action is checked here, against the
 * authenticated device, never against IDs supplied by the client.
 */
class ConnectionService
{
    /** At most this many unanswered requests may wait on one target. */
    private const MAX_PENDING_PER_TARGET = 3;

    public function __construct(
        private PresenceService $presence,
        private AuditLogger $audit,
    ) {}

    /**
     * @param  array{view_screen: bool, mouse: bool, keyboard: bool}  $permissions
     */
    public function request(Device $requester, string $targetDeviceId, array $permissions, AccessMode $mode = AccessMode::Attended): ConnectionSession
    {
        $target = Device::query()->where('device_id', $targetDeviceId)->first();
        if ($target === null) {
            throw ConnectionException::deviceNotFound();
        }
        if ($target->is($requester)) {
            throw ConnectionException::selfConnection();
        }
        if (! $this->presence->isOnline($target)) {
            throw ConnectionException::deviceOffline();
        }
        if ($mode === AccessMode::Unattended) {
            if (! $target->unattended_enabled) {
                throw ConnectionException::unattendedUnavailable();
            }
            if ($this->unattendedLocked($requester, $target)) {
                $this->audit->record('unattended.locked_out', $requester, details: ['target_device_id' => $target->device_id]);
                throw ConnectionException::unattendedLocked();
            }
        }

        $this->expireDue();

        $session = DB::transaction(function () use ($requester, $target, $permissions, $mode): ConnectionSession {
            $pending = ConnectionSession::query()->where('status', SessionStatus::AwaitingApproval);
            if ((clone $pending)->where('requester_device_id', $requester->id)->lockForUpdate()->exists()) {
                throw ConnectionException::requestPending();
            }
            if ((clone $pending)->where('target_device_id', $target->id)->count() >= self::MAX_PENDING_PER_TARGET) {
                throw ConnectionException::targetBusy();
            }

            $session = ConnectionSession::query()->create([
                'session_uuid' => (string) Str::uuid(),
                'requester_device_id' => $requester->id,
                'target_device_id' => $target->id,
                'status' => SessionStatus::AwaitingApproval,
                'access_mode' => $mode,
                'expires_at' => now()->addSeconds(config('chuweydesk.request_ttl')),
            ]);
            // Viewing the screen is always part of a session; control is what is asked for.
            $session->permissions()->create([
                'allow_view_screen' => true,
                'allow_mouse_control' => $permissions['mouse'],
                'allow_keyboard_control' => $permissions['keyboard'],
            ]);

            return $session;
        });

        $this->audit->record('connection.requested', $requester, $session, [
            'target_device_id' => $target->device_id,
            'requested' => $permissions,
            'mode' => $mode->value,
        ]);
        $this->notify(ConnectionEvent::REQUESTED, $session, $target);

        return $session;
    }

    /**
     * The target approves. Granted permissions may only narrow what was requested.
     *
     * @param  array{mouse: bool, keyboard: bool}  $granted
     */
    public function accept(Device $actor, ConnectionSession $session, array $granted): ConnectionSession
    {
        $session = $this->transition($actor, $session, 'target', SessionStatus::Approved, function (ConnectionSession $s) use ($granted): void {
            $p = $s->permissions;
            if (($granted['mouse'] && ! $p->allow_mouse_control) || ($granted['keyboard'] && ! $p->allow_keyboard_control)) {
                throw ConnectionException::permissionNotRequested();
            }
            $p->update(['allow_mouse_control' => $granted['mouse'], 'allow_keyboard_control' => $granted['keyboard']]);
            $s->approved_at = now();
        });

        $this->audit->record('connection.accepted', $actor, $session, ['granted' => $granted]);
        $this->notify(ConnectionEvent::ACCEPTED, $session, $session->requester);

        return $session;
    }

    public function reject(Device $actor, ConnectionSession $session): ConnectionSession
    {
        $session = $this->transition($actor, $session, 'target', SessionStatus::Rejected, function (ConnectionSession $s): void {
            $s->ended_at = now();
        });

        $this->audit->record('connection.rejected', $actor, $session);
        $this->notify(ConnectionEvent::REJECTED, $session, $session->requester);

        return $session;
    }

    public function cancel(Device $actor, ConnectionSession $session): ConnectionSession
    {
        $session = $this->transition($actor, $session, 'requester', SessionStatus::Cancelled, function (ConnectionSession $s): void {
            $s->ended_at = now();
        });

        $this->audit->record('connection.cancelled', $actor, $session);
        $this->notify(ConnectionEvent::CANCELLED, $session, $session->target);

        return $session;
    }

    /**
     * The controlled computer reports the peer connection is up. Idempotent for an
     * already-connected session (e.g. after an ICE restart).
     */
    public function markConnected(Device $actor, ConnectionSession $session): ConnectionSession
    {
        if ($session->status === SessionStatus::Connected && $session->target_device_id === $actor->id) {
            return $session;
        }
        $session = $this->transition($actor, $session, 'target', SessionStatus::Connected, function (ConnectionSession $s): void {
            $s->started_at = now();
        });
        $this->notify(ConnectionEvent::CONNECTED, $session, $session->requester);

        return $session;
    }

    /**
     * Either participant ends an approved or connected session.
     */
    public function disconnect(Device $actor, ConnectionSession $session, DisconnectReason $reason): ConnectionSession
    {
        // A failed password check counts towards the lockout, so only the host that checked
        // it may report one; otherwise a viewer could lock others out on purpose.
        if ($reason === DisconnectReason::AuthFailed
            && ($session->access_mode !== AccessMode::Unattended || $session->target_device_id !== $actor->id)) {
            throw ConnectionException::invalidReason();
        }

        $session = $this->transition($actor, $session, 'either', SessionStatus::Disconnected, function (ConnectionSession $s) use ($reason): void {
            $s->ended_at = now();
            $from = $s->started_at ?? $s->approved_at;
            $s->duration_seconds = $from === null ? 0 : (int) $from->diffInSeconds($s->ended_at);
            $s->disconnect_reason = $reason->value;
        });

        $this->audit->record(
            $reason === DisconnectReason::AuthFailed ? 'unattended.auth_failed' : 'session.disconnected',
            $actor, $session, ['reason' => $reason->value, 'mode' => $session->access_mode?->value ?? 'attended'],
        );
        $other = $session->requester_device_id === $actor->id ? $session->target : $session->requester;
        $this->notify(ConnectionEvent::DISCONNECTED, $session, $other);

        return $session;
    }

    /**
     * Expires unanswered requests past their deadline and tells both sides.
     *
     * @return int Number of requests expired.
     */
    public function expireDue(): int
    {
        $due = ConnectionSession::query()
            ->where('status', SessionStatus::AwaitingApproval)
            ->where('expires_at', '<=', now())
            ->pluck('id');

        $count = 0;
        foreach ($due as $id) {
            $session = DB::transaction(function () use ($id): ?ConnectionSession {
                $s = ConnectionSession::query()->lockForUpdate()->find($id);
                if ($s === null || $s->status !== SessionStatus::AwaitingApproval) {
                    return null;
                }
                $s->forceFill(['status' => SessionStatus::Expired, 'ended_at' => now()])->save();

                return $s;
            });
            if ($session === null) {
                continue;
            }
            $count++;
            $this->audit->record('connection.expired', null, $session);
            $this->notify(ConnectionEvent::EXPIRED, $session, $session->requester);
            $this->notify(ConnectionEvent::EXPIRED, $session, $session->target);
        }

        return $count;
    }

    /**
     * Ends active sessions that should no longer hold an approval: media never connected,
     * a participant is gone, or the time limit is reached. The remaining participant is
     * told, so its screen sharing / control stops.
     *
     * @return array{media_timeout: int, participant_gone: int, time_limit: int}
     */
    public function sweepStale(): array
    {
        $counts = ['media_timeout' => 0, 'participant_gone' => 0, 'time_limit' => 0];
        $maxMinutes = (int) config('chuweydesk.max_session_minutes');

        $active = ConnectionSession::query()
            ->whereIn('status', [SessionStatus::Approved, SessionStatus::Connected])
            ->with(['requester', 'target'])
            ->get();

        foreach ($active as $session) {
            $reason = match (true) {
                $session->requester === null || $session->target === null
                    || ! $this->presence->isOnline($session->requester) || ! $this->presence->isOnline($session->target) => ['participant_gone', DisconnectReason::NetworkLost],
                $session->status === SessionStatus::Approved
                    && $session->approved_at?->lt(now()->subSeconds(config('chuweydesk.connect_timeout'))) => ['media_timeout', DisconnectReason::MediaTimeout],
                $maxMinutes > 0 && $session->status === SessionStatus::Connected
                    && $session->started_at?->lt(now()->subMinutes($maxMinutes)) => ['time_limit', DisconnectReason::TimeLimit],
                default => null,
            };
            if ($reason === null) {
                continue;
            }
            if ($this->endBySystem($session, $reason[1])) {
                $counts[$reason[0]]++;
            }
        }

        return $counts;
    }

    /**
     * Ends an active session on the server's own authority and notifies both sides.
     */
    private function endBySystem(ConnectionSession $session, DisconnectReason $reason): bool
    {
        $ended = DB::transaction(function () use ($session, $reason): ?ConnectionSession {
            $locked = ConnectionSession::query()->lockForUpdate()->find($session->id);
            if ($locked === null || ! $locked->status->isActive()) {
                return null;
            }
            $end = now();
            $from = $locked->started_at ?? $locked->approved_at;
            $locked->forceFill([
                'status' => SessionStatus::Disconnected,
                'ended_at' => $end,
                'duration_seconds' => $from === null ? 0 : (int) $from->diffInSeconds($end),
                'disconnect_reason' => $reason->value,
            ])->save();

            return $locked;
        });
        if ($ended === null) {
            return false;
        }
        $this->audit->record('session.ended_by_server', null, $ended, ['reason' => $reason->value]);
        $this->notify(ConnectionEvent::DISCONNECTED, $ended, $ended->requester);
        $this->notify(ConnectionEvent::DISCONNECTED, $ended, $ended->target);

        return true;
    }

    /**
     * Whether unattended requests from `$requester` to `$target` are currently refused
     * because of recent failed password checks (see config `chuweydesk.unattended`).
     */
    public function unattendedLocked(Device $requester, Device $target): bool
    {
        $failures = fn () => ConnectionSession::query()
            ->where('access_mode', AccessMode::Unattended)
            ->where('disconnect_reason', DisconnectReason::AuthFailed->value)
            ->where('ended_at', '>=', now()->subMinutes((int) config('chuweydesk.unattended.window_minutes')));

        return $failures()->where('requester_device_id', $requester->id)->where('target_device_id', $target->id)->count()
                >= (int) config('chuweydesk.unattended.max_failures_per_pair')
            || $failures()->where('target_device_id', $target->id)->count()
                >= (int) config('chuweydesk.unattended.max_failures_per_target')
            || $failures()->where('requester_device_id', $requester->id)->count()
                >= (int) config('chuweydesk.unattended.max_failures_per_requester');
    }

    /**
     * Finds a session the device takes part in. Non-participants get the same 404 as
     * for a session that doesn't exist, so session IDs can't be probed.
     */
    public function findForParticipant(Device $device, string $sessionUuid): ConnectionSession
    {
        return ConnectionSession::query()
            ->where('session_uuid', $sessionUuid)
            ->where(fn ($q) => $q->where('requester_device_id', $device->id)->orWhere('target_device_id', $device->id))
            ->with(['requester', 'target', 'permissions'])
            ->firstOrFail();
    }

    /**
     * @param  'requester'|'target'|'either'  $role
     * @param  callable(ConnectionSession): void  $apply
     */
    private function transition(Device $actor, ConnectionSession $session, string $role, SessionStatus $next, callable $apply): ConnectionSession
    {
        $allowed = match ($role) {
            'requester' => $session->requester_device_id === $actor->id,
            'target' => $session->target_device_id === $actor->id,
            'either' => in_array($actor->id, [$session->requester_device_id, $session->target_device_id], true),
        };
        if (! $allowed) {
            // Participants who try the other side's action (e.g. requester accepting its own request).
            throw new ConnectionException('not_allowed', 'Only the '.($role === 'target' ? 'requested device' : 'requesting device').' can do this.', 403);
        }

        $expired = false;
        $result = DB::transaction(function () use ($session, $next, $apply, &$expired): ConnectionSession {
            /** @var ConnectionSession $locked */
            $locked = ConnectionSession::query()->lockForUpdate()->findOrFail($session->id);

            if ($locked->status === SessionStatus::AwaitingApproval && $locked->expires_at?->isPast()) {
                $locked->forceFill(['status' => SessionStatus::Expired, 'ended_at' => now()])->save();
                $expired = true;

                return $locked;
            }
            if (! $locked->status->canTransitionTo($next)) {
                throw ConnectionException::invalidState($locked->status->value);
            }

            $apply($locked);
            $locked->status = $next;
            $locked->save();

            return $locked;
        });

        if ($expired) {
            $this->audit->record('connection.expired', null, $result);
            $this->notify(ConnectionEvent::EXPIRED, $result, $result->requester);
            $this->notify(ConnectionEvent::EXPIRED, $result, $result->target);
            throw ConnectionException::expired();
        }

        return $result->load(['requester', 'target', 'permissions']);
    }

    private function notify(string $event, ConnectionSession $session, ?Device $recipient): void
    {
        if ($recipient === null) {
            return;
        }
        $session->loadMissing(['requester', 'target', 'permissions']);
        broadcast(new ConnectionEvent($event, $session, $recipient));
    }
}
