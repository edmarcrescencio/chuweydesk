<?php

namespace App\Actions;

use App\Models\Device;
use App\Services\AuditLogger;
use App\Services\DeviceIdGenerator;
use App\Services\DeviceTokenService;
use Illuminate\Database\UniqueConstraintViolationException;
use Illuminate\Support\Carbon;
use Illuminate\Support\Facades\DB;

/**
 * Registers a new device, or refreshes the metadata of an existing one.
 *
 * A device is identified by the random `device_uuid` its client generated. Knowing a
 * UUID is not enough to take over a registration: updating an existing device requires
 * that device's own token. A client that has lost its token must start over with a new
 * UUID (and therefore gets a new ChuweyDesk ID).
 */
class RegisterDevice
{
    /** Retries if two registrations race for the same random ID. */
    private const MAX_ATTEMPTS = 3;

    public function __construct(
        private DeviceIdGenerator $ids,
        private DeviceTokenService $tokens,
        private AuditLogger $audit,
    ) {}

    /**
     * @param  array{device_uuid: string, device_name: string, platform: string, platform_version: string, application_version: string}  $data
     * @return array{status: 'created', device: Device, token: string, expires_at: Carbon}|array{status: 'updated', device: Device}|array{status: 'conflict'}
     */
    public function handle(array $data, ?Device $authenticated): array
    {
        $existing = Device::query()->where('device_uuid', $data['device_uuid'])->first();

        if ($existing !== null) {
            if ($authenticated === null || ! $authenticated->is($existing)) {
                $this->audit->record('device.registration_conflict', $existing);

                return ['status' => 'conflict'];
            }

            $existing->update(collect($data)->except('device_uuid')->all());
            $this->audit->record('device.reregistered', $existing, details: ['application_version' => $existing->application_version]);

            return ['status' => 'updated', 'device' => $existing];
        }

        for ($attempt = 1; ; $attempt++) {
            try {
                return DB::transaction(function () use ($data): array {
                    $device = Device::query()->create([...$data, 'device_id' => $this->ids->generate()]);
                    $issued = $this->tokens->issue($device);
                    $this->audit->record('device.registered', $device, details: [
                        'platform' => $device->platform->value,
                        'application_version' => $device->application_version,
                    ]);

                    return [
                        'status' => 'created',
                        'device' => $device,
                        'token' => $issued['token'],
                        'expires_at' => $issued['model']->expires_at,
                    ];
                });
            } catch (UniqueConstraintViolationException $e) {
                // A concurrent request registered the same UUID first: treat it as a conflict.
                if (Device::query()->where('device_uuid', $data['device_uuid'])->exists()) {
                    return ['status' => 'conflict'];
                }
                // Otherwise the random ID collided; retry with a new one.
                if ($attempt >= self::MAX_ATTEMPTS) {
                    throw $e;
                }
            }
        }
    }
}
