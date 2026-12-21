<?php

namespace App\Services;

use App\Models\Device;
use App\Models\DeviceToken;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Str;

/**
 * Issues and verifies device bearer tokens.
 *
 * Tokens look like `cdt_` + 48 random characters. Only their SHA-256 hash is stored;
 * the plaintext is returned once, when issued. SHA-256 (not bcrypt) is appropriate
 * because the tokens are long random values, not user-chosen passwords, and it lets
 * the hash be looked up through a unique index.
 */
class DeviceTokenService
{
    public const PREFIX = 'cdt_';

    private const RANDOM_LENGTH = 48;

    /** Avoid a database write on every request: last_used_at is refreshed at most this often. */
    private const TOUCH_INTERVAL_SECONDS = 300;

    /**
     * @return array{token: string, model: DeviceToken}
     */
    public function issue(Device $device, string $name = 'desktop'): array
    {
        $plain = self::PREFIX.Str::random(self::RANDOM_LENGTH);

        $model = $device->tokens()->create([
            'token_hash' => $this->hash($plain),
            'token_name' => $name,
            'expires_at' => now()->addDays(config('chuweydesk.token_ttl_days')),
        ]);

        return ['token' => $plain, 'model' => $model];
    }

    /**
     * Returns the usable token record for a plaintext token, or null.
     */
    public function find(string $plain): ?DeviceToken
    {
        if (! str_starts_with($plain, self::PREFIX) || strlen($plain) !== strlen(self::PREFIX) + self::RANDOM_LENGTH) {
            return null;
        }

        $token = DeviceToken::query()->with('device')->where('token_hash', $this->hash($plain))->first();

        if ($token === null || ! $token->isUsable() || $token->device === null) {
            return null;
        }

        if ($token->last_used_at === null || $token->last_used_at->diffInSeconds(now()) > self::TOUCH_INTERVAL_SECONDS) {
            $token->forceFill(['last_used_at' => now()])->save();
        }

        return $token;
    }

    /**
     * Issues a replacement and revokes the current token in one transaction.
     *
     * @return array{token: string, model: DeviceToken}
     */
    public function rotate(DeviceToken $current): array
    {
        return DB::transaction(function () use ($current): array {
            $issued = $this->issue($current->device, $current->token_name);
            $current->forceFill(['revoked_at' => now()])->save();

            return $issued;
        });
    }

    public function revokeAll(Device $device): void
    {
        $device->tokens()->whereNull('revoked_at')->update(['revoked_at' => now()]);
    }

    private function hash(string $plain): string
    {
        return hash('sha256', $plain);
    }
}
