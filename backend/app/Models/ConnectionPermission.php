<?php

namespace App\Models;

use Database\Factories\ConnectionPermissionFactory;
use Illuminate\Database\Eloquent\Attributes\Fillable;
use Illuminate\Database\Eloquent\Factories\HasFactory;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;

/**
 * Permissions granted by the target device's user for one session.
 *
 * @property int $session_id
 * @property bool $allow_view_screen
 * @property bool $allow_mouse_control
 * @property bool $allow_keyboard_control
 */
#[Fillable(['session_id', 'allow_view_screen', 'allow_mouse_control', 'allow_keyboard_control'])]
class ConnectionPermission extends Model
{
    /** @use HasFactory<ConnectionPermissionFactory> */
    use HasFactory;

    /**
     * @return array<string, string>
     */
    protected function casts(): array
    {
        return [
            'allow_view_screen' => 'boolean',
            'allow_mouse_control' => 'boolean',
            'allow_keyboard_control' => 'boolean',
        ];
    }

    /**
     * @return BelongsTo<ConnectionSession, $this>
     */
    public function session(): BelongsTo
    {
        return $this->belongsTo(ConnectionSession::class, 'session_id');
    }
}
