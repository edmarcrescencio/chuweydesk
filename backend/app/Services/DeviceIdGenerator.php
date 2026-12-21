<?php

namespace App\Services;

use App\Models\Device;
use RuntimeException;

/**
 * Generates public ChuweyDesk IDs: 9 random digits, never starting with 0.
 *
 * IDs are random rather than sequential so they reveal nothing about how many devices
 * exist or when one registered. The unique index on devices.device_id is the final
 * guard against a race between two registrations picking the same ID.
 */
class DeviceIdGenerator
{
    private const MIN = 100_000_000;

    private const MAX = 999_999_999;

    private const MAX_ATTEMPTS = 20;

    public function generate(): string
    {
        for ($attempt = 0; $attempt < self::MAX_ATTEMPTS; $attempt++) {
            $candidate = (string) random_int(self::MIN, self::MAX);

            if (! Device::query()->where('device_id', $candidate)->exists()) {
                return $candidate;
            }
        }

        throw new RuntimeException('Could not generate a unique device ID.');
    }
}
