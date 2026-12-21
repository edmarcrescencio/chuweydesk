<?php

namespace Tests\Feature;

use App\Models\ConnectionLog;
use App\Models\Device;
use App\Models\DeviceToken;
use App\Services\DeviceTokenService;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Support\Str;
use PHPUnit\Framework\Attributes\DataProvider;
use Tests\TestCase;

class DeviceRegistrationTest extends TestCase
{
    use RefreshDatabase;

    /**
     * @return array<string, string>
     */
    private function payload(array $overrides = []): array
    {
        return [
            'device_uuid' => (string) Str::uuid(),
            'device_name' => 'Office PC',
            'platform' => 'windows',
            'platform_version' => '10.0.26100',
            'application_version' => '0.1.0',
            ...$overrides,
        ];
    }

    public function test_new_device_receives_id_and_token(): void
    {
        $payload = $this->payload();

        $response = $this->postJson('/api/v1/devices/register', $payload);

        $response->assertCreated()
            ->assertJsonPath('data.device_name', 'Office PC')
            ->assertJsonPath('data.platform', 'windows')
            ->assertJsonMissingPath('data.device_uuid')
            ->assertJsonStructure(['data' => ['device_id'], 'token' => ['value', 'expires_at']]);

        $deviceId = $response->json('data.device_id');
        $this->assertMatchesRegularExpression('/^[1-9]\d{8}$/', $deviceId);

        $token = $response->json('token.value');
        $this->assertStringStartsWith(DeviceTokenService::PREFIX, $token);

        $device = Device::query()->where('device_uuid', $payload['device_uuid'])->sole();
        $this->assertSame($deviceId, $device->device_id);
        // Only the hash is stored.
        $this->assertSame(hash('sha256', $token), DeviceToken::query()->sole()->token_hash);
        $this->assertDatabaseMissing('device_tokens', ['token_hash' => $token]);
        $this->assertDatabaseHas('connection_logs', ['event_type' => 'device.registered', 'device_id' => $device->id]);
    }

    public function test_two_devices_get_different_ids(): void
    {
        $first = $this->postJson('/api/v1/devices/register', $this->payload())->json('data.device_id');
        $second = $this->postJson('/api/v1/devices/register', $this->payload())->json('data.device_id');

        $this->assertNotSame($first, $second);
    }

    public function test_reregistering_with_own_token_keeps_the_same_id_and_updates_metadata(): void
    {
        $payload = $this->payload();
        $created = $this->postJson('/api/v1/devices/register', $payload);

        $response = $this->withToken($created->json('token.value'))
            ->postJson('/api/v1/devices/register', [...$payload, 'application_version' => '0.2.0']);

        $response->assertOk()
            ->assertJsonPath('data.device_id', $created->json('data.device_id'))
            ->assertJsonPath('data.application_version', '0.2.0')
            ->assertJsonMissingPath('token');
        $this->assertSame(1, Device::query()->count());
        $this->assertSame(1, DeviceToken::query()->count());
    }

    public function test_known_uuid_without_its_token_is_a_conflict(): void
    {
        $payload = $this->payload();
        $this->postJson('/api/v1/devices/register', $payload)->assertCreated();

        $this->postJson('/api/v1/devices/register', $payload)
            ->assertConflict()
            ->assertJsonPath('code', 'device_already_registered')
            ->assertJsonMissingPath('token');

        $this->assertSame(1, DeviceToken::query()->count());
    }

    public function test_known_uuid_with_another_devices_token_is_a_conflict(): void
    {
        $victim = $this->payload();
        $this->postJson('/api/v1/devices/register', $victim)->assertCreated();
        $attackerToken = $this->postJson('/api/v1/devices/register', $this->payload())->json('token.value');

        $this->withToken($attackerToken)
            ->postJson('/api/v1/devices/register', [...$victim, 'device_name' => 'Hijacked'])
            ->assertConflict();

        $this->assertDatabaseMissing('devices', ['device_name' => 'Hijacked']);
        $this->assertDatabaseHas('connection_logs', ['event_type' => 'device.registration_conflict']);
    }

    public function test_empty_payload_reports_every_required_field(): void
    {
        $this->postJson('/api/v1/devices/register', [])
            ->assertUnprocessable()
            ->assertJsonValidationErrors(['device_uuid', 'device_name', 'platform', 'platform_version', 'application_version']);
    }

    /**
     * @return array<string, array{string, mixed}>
     */
    public static function invalidFields(): array
    {
        return [
            'uuid not a uuid' => ['device_uuid', 'not-a-uuid'],
            'name too long' => ['device_name', str_repeat('a', 65)],
            'name only spaces' => ['device_name', '   '],
            'name with control character' => ['device_name', "PC\u{0007}"],
            'name with bidi override' => ['device_name', "PC\u{202E}gpj"],
            'unknown platform' => ['platform', 'solaris'],
            'version with spaces' => ['platform_version', '10 0'],
            'version too long' => ['application_version', str_repeat('1', 33)],
        ];
    }

    #[DataProvider('invalidFields')]
    public function test_invalid_field_is_rejected(string $field, mixed $value): void
    {
        $this->postJson('/api/v1/devices/register', $this->payload([$field => $value]))
            ->assertUnprocessable()
            ->assertJsonValidationErrors([$field]);

        $this->assertSame(0, Device::query()->count());
    }

    public function test_registration_is_rate_limited_per_ip(): void
    {
        config(['chuweydesk.rate_limits.register' => 2]);

        $this->postJson('/api/v1/devices/register', $this->payload())->assertCreated();
        $this->postJson('/api/v1/devices/register', $this->payload())->assertCreated();
        $this->postJson('/api/v1/devices/register', $this->payload())->assertTooManyRequests();
    }

    public function test_audit_log_never_contains_the_token(): void
    {
        $token = $this->postJson('/api/v1/devices/register', $this->payload())->json('token.value');

        foreach (ConnectionLog::query()->get() as $log) {
            $this->assertStringNotContainsString($token, json_encode($log->event_details) ?: '');
        }
    }
}
