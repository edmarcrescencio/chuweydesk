<?php

namespace App\Http\Requests\Api\V1;

use Illuminate\Contracts\Validation\ValidationRule;
use Illuminate\Foundation\Http\FormRequest;

class UpdateDeviceRequest extends FormRequest
{
    /**
     * The route only ever updates the authenticated device itself.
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
            'device_name' => ['sometimes', 'required', 'string', 'min:1', 'max:64', RegisterDeviceRequest::DEVICE_NAME_RULE],
            'platform_version' => ['sometimes', 'required', 'string', 'max:32', RegisterDeviceRequest::VERSION_RULE],
            'application_version' => ['sometimes', 'required', 'string', 'max:32', RegisterDeviceRequest::VERSION_RULE],
            // Only the flag; the unattended password stays on the device.
            'unattended_enabled' => ['sometimes', 'boolean'],
        ];
    }

    protected function prepareForValidation(): void
    {
        if (is_string($this->input('device_name'))) {
            $this->merge(['device_name' => trim($this->input('device_name'))]);
        }
    }
}
