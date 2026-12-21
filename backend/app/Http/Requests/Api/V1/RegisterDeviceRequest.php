<?php

namespace App\Http\Requests\Api\V1;

use App\Enums\Platform;
use Illuminate\Contracts\Validation\ValidationRule;
use Illuminate\Foundation\Http\FormRequest;
use Illuminate\Validation\Rule;

class RegisterDeviceRequest extends FormRequest
{
    /** Printable characters only: no control or format characters (e.g. bidi overrides). */
    public const DEVICE_NAME_RULE = 'regex:/^[^\p{C}]+$/u';

    /** Version strings such as 10.0.26100 or 0.1.0-beta.2. */
    public const VERSION_RULE = 'regex:/^[0-9A-Za-z.+\-]+$/';

    /**
     * Registration is open to anonymous clients; abuse is limited by rate limiting.
     */
    public function authorize(): bool
    {
        return true;
    }

    /**
     * @return array<string, ValidationRule|array<mixed>|string>
     */
    public function rules(): array
    {
        return [
            'device_uuid' => ['required', 'uuid'],
            'device_name' => ['required', 'string', 'min:1', 'max:64', self::DEVICE_NAME_RULE],
            'platform' => ['required', Rule::enum(Platform::class)],
            'platform_version' => ['required', 'string', 'max:32', self::VERSION_RULE],
            'application_version' => ['required', 'string', 'max:32', self::VERSION_RULE],
        ];
    }

    protected function prepareForValidation(): void
    {
        if (is_string($this->input('device_name'))) {
            $this->merge(['device_name' => trim($this->input('device_name'))]);
        }
        if (is_string($this->input('device_uuid'))) {
            $this->merge(['device_uuid' => strtolower($this->input('device_uuid'))]);
        }
    }
}
