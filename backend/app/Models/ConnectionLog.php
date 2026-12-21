<?php

namespace App\Models;

use Database\Factories\ConnectionLogFactory;
use Illuminate\Database\Eloquent\Attributes\Fillable;
use Illuminate\Database\Eloquent\Builder;
use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\MassPrunable;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;

/**
 * Append-only audit event. Write through AuditLogger.
 *
 * @property int|null $session_id
 * @property int|null $device_id
 * @property string $event_type
 * @property array<string, mixed>|null $event_details
 * @property string|null $ip_address
 */
#[Fillable(['session_id', 'device_id', 'event_type', 'event_details', 'ip_address'])]
class ConnectionLog extends Model
{
    /** @use HasFactory<ConnectionLogFactory> */
    use HasFactory, MassPrunable;

    public const UPDATED_AT = null;

    /** Audit events are retained for this many days. */
    public const RETENTION_DAYS = 180;

    /**
     * @return array<string, string>
     */
    protected function casts(): array
    {
        return [
            'event_details' => 'array',
        ];
    }

    /**
     * @return BelongsTo<ConnectionSession, $this>
     */
    public function session(): BelongsTo
    {
        return $this->belongsTo(ConnectionSession::class, 'session_id');
    }

    /**
     * @return BelongsTo<Device, $this>
     */
    public function device(): BelongsTo
    {
        return $this->belongsTo(Device::class);
    }

    /**
     * @return Builder<self>
     */
    public function prunable(): Builder
    {
        return static::query()->where('created_at', '<', now()->subDays(self::RETENTION_DAYS));
    }
}
