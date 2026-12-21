<?php

namespace App\Enums;

/**
 * Server-side status of a connection session. Mirrors the client state machine in
 * apps/desktop/src-tauri/src/session/state.rs; the server only stores the states it
 * decides on itself (client-local states such as resolving_device never reach it).
 */
enum SessionStatus: string
{
    case AwaitingApproval = 'awaiting_approval';
    case Approved = 'approved';
    case Connected = 'connected';
    case Disconnected = 'disconnected';
    case Failed = 'failed';
    case Rejected = 'rejected';
    case Cancelled = 'cancelled';
    case Expired = 'expired';

    public function isTerminal(): bool
    {
        return match ($this) {
            self::Disconnected, self::Failed, self::Rejected, self::Cancelled, self::Expired => true,
            default => false,
        };
    }

    /**
     * A session that holds an approval (screen may be shared once media is connected).
     */
    public function isActive(): bool
    {
        return $this === self::Approved || $this === self::Connected;
    }

    public function canTransitionTo(self $next): bool
    {
        return match ($this) {
            self::AwaitingApproval => in_array($next, [self::Approved, self::Rejected, self::Cancelled, self::Expired, self::Failed], true),
            self::Approved => in_array($next, [self::Connected, self::Disconnected, self::Failed], true),
            self::Connected => in_array($next, [self::Disconnected, self::Failed], true),
            default => false,
        };
    }
}
