<?php

namespace App\Http\Requests\Api\V1;

use App\Enums\AccessMode;
use Illuminate\Contracts\Validation\ValidationRule;
use Illuminate\Foundation\Http\FormRequest;
use Illuminate\Validation\Rule;

class CreateConnectionRequest extends FormRequest
{
    /**
     * Any authenticated device may ask; the target's user decides.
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
            'target_device_id' => ['required', 'string', 'regex:/^[1-9][0-9]{8}$/'],
            'permissions' => ['sometimes', 'array:mouse,keyboard'],
            'permissions.mouse' => ['sometimes', 'boolean'],
            'permissions.keyboard' => ['sometimes', 'boolean'],
            'mode' => ['sometimes', Rule::enum(AccessMode::class)],
        ];
    }

    /**
     * @return array<string, string>
     */
    public function messages(): array
    {
        return ['target_device_id.regex' => 'Enter a 9-digit ChuweyDesk ID.'];
    }

    protected function prepareForValidation(): void
    {
        if (is_string($this->input('target_device_id'))) {
            $this->merge(['target_device_id' => preg_replace('/[\s-]/', '', $this->input('target_device_id'))]);
        }
    }

    public function accessMode(): AccessMode
    {
        return $this->enum('mode', AccessMode::class) ?? AccessMode::Attended;
    }

    /**
     * @return array{view_screen: bool, mouse: bool, keyboard: bool}
     */
    public function requestedPermissions(): array
    {
        return [
            'view_screen' => true,
            'mouse' => $this->boolean('permissions.mouse', true),
            'keyboard' => $this->boolean('permissions.keyboard', true),
        ];
    }
}
