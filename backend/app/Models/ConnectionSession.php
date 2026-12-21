<?php

namespace App\Models;

use App\Enums\AccessMode;
use App\Enums\SessionStatus;
use Database\Factories\ConnectionSessionFactory;
use Illuminate\Database\Eloquent\Attributes\Fillable;
use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;
use Illuminate\Database\Eloquent\Relations\HasMany;
use Illuminate\Database\Eloquent\Relations\HasOne;

/**
 * One connection attempt between a requester and a target device. Request handling
 * and the session lifecycle are implemented in Phase 3.
 *
 * @property int $id
 * @property string $session_uuid
 * @property int|null $requester_device_id
 * @property int|null $target_device_id
 * @property SessionStatus $status
 * @property AccessMode $access_mode
 */
#[Fillable([
    'session_uuid', 'requester_device_id', 'target_device_id', 'status', 'access_mode', 'expires_at',
    'approved_at', 'started_at', 'ended_at', 'duration_seconds', 'disconnect_reason',
])]
class ConnectionSession extends Model
{
    /** @use HasFactory<ConnectionSessionFactory> */
    use HasFactory;

    /**
     * @return array<string, string>
     */
    protected function casts(): array
    {
        return [
            'status' => SessionStatus::class,
            'access_mode' => AccessMode::class,
            'expires_at' => 'datetime',
            'approved_at' => 'datetime',
            'started_at' => 'datetime',
            'ended_at' => 'datetime',
            'duration_seconds' => 'integer',
        ];
    }

    /**
     * @return BelongsTo<Device, $this>
     */
    public function requester(): BelongsTo
    {
        return $this->belongsTo(Device::class, 'requester_device_id');
    }

    /**
     * @return BelongsTo<Device, $this>
     */
    public function target(): BelongsTo
    {
        return $this->belongsTo(Device::class, 'target_device_id');
    }

    /**
     * @return HasOne<ConnectionPermission, $this>
     */
    public function permissions(): HasOne
    {
        return $this->hasOne(ConnectionPermission::class, 'session_id');
    }

    /**
     * @return HasMany<ConnectionLog, $this>
     */
    public function logs(): HasMany
    {
        return $this->hasMany(ConnectionLog::class, 'session_id');
    }
}
