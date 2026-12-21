<?php

namespace App\Models;

use App\Enums\Platform;
use Database\Factories\DeviceFactory;
use Illuminate\Auth\Authenticatable;
use Illuminate\Contracts\Auth\Authenticatable as AuthenticatableContract;
use Illuminate\Database\Eloquent\Attributes\Fillable;
use Illuminate\Database\Eloquent\Attributes\Hidden;
use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;
use Illuminate\Database\Eloquent\Relations\HasMany;
use Illuminate\Database\Eloquent\Relations\HasOne;
use Illuminate\Support\Carbon;

/**
 * A registered ChuweyDesk installation. Devices authenticate with device tokens
 * (see DeviceTokenService), so this model is the authenticated principal of the API.
 *
 * @property int $id
 * @property string $device_uuid
 * @property string $device_id
 * @property string $device_name
 * @property Platform $platform
 * @property string $platform_version
 * @property string $application_version
 * @property bool $unattended_enabled
 * @property Carbon|null $last_seen_at
 */
#[Fillable(['device_uuid', 'device_id', 'device_name', 'platform', 'platform_version', 'application_version', 'unattended_enabled', 'last_seen_at'])]
#[Hidden(['device_uuid'])]
class Device extends Model implements AuthenticatableContract
{
    /** @use HasFactory<DeviceFactory> */
    use Authenticatable, HasFactory;

    /**
     * @return array<string, string>
     */
    protected function casts(): array
    {
        return [
            'platform' => Platform::class,
            'last_seen_at' => 'datetime',
            'unattended_enabled' => 'boolean',
        ];
    }

    /**
     * Devices have no password; token auth only.
     */
    public function getAuthPassword(): string
    {
        return '';
    }

    public function getRememberTokenName(): ?string
    {
        return null;
    }

    /**
     * @return BelongsTo<User, $this>
     */
    public function user(): BelongsTo
    {
        return $this->belongsTo(User::class);
    }

    /**
     * @return HasMany<DeviceToken, $this>
     */
    public function tokens(): HasMany
    {
        return $this->hasMany(DeviceToken::class);
    }

    /**
     * @return HasOne<DevicePresence, $this>
     */
    public function presence(): HasOne
    {
        return $this->hasOne(DevicePresence::class);
    }
}
