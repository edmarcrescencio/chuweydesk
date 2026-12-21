<?php

namespace App\Models;

use App\Enums\PresenceStatus;
use Database\Factories\DevicePresenceFactory;
use Illuminate\Database\Eloquent\Attributes\Fillable;
use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;
use Illuminate\Support\Carbon;

/**
 * Persistent record of a device's last known presence. Live presence is read from the
 * cache (see PresenceService); this row backs history and the offline sweep.
 *
 * @property int $device_id
 * @property PresenceStatus $connection_status
 * @property Carbon|null $last_heartbeat_at
 */
#[Fillable(['device_id', 'connection_status', 'last_heartbeat_at'])]
class DevicePresence extends Model
{
    /** @use HasFactory<DevicePresenceFactory> */
    use HasFactory;

    protected $table = 'device_presence';

    /**
     * @return array<string, string>
     */
    protected function casts(): array
    {
        return [
            'connection_status' => PresenceStatus::class,
            'last_heartbeat_at' => 'datetime',
        ];
    }

    /**
     * @return BelongsTo<Device, $this>
     */
    public function device(): BelongsTo
    {
        return $this->belongsTo(Device::class);
    }
}
