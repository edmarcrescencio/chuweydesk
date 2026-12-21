<?php

namespace App\Http\Requests\Api\V1;

use Illuminate\Contracts\Validation\ValidationRule;
use Illuminate\Foundation\Http\FormRequest;

class AcceptConnectionRequest extends FormRequest
{
    /**
     * Whether this device is the session's target is checked by ConnectionService.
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
            'permissions' => ['sometimes', 'array:mouse,keyboard'],
            'permissions.mouse' => ['sometimes', 'boolean'],
            'permissions.keyboard' => ['sometimes', 'boolean'],
        ];
    }

    /**
     * Omitted permissions are not granted: control must be given explicitly.
     *
     * @return array{mouse: bool, keyboard: bool}
     */
    public function grantedPermissions(): array
    {
        return [
            'mouse' => $this->boolean('permissions.mouse'),
            'keyboard' => $this->boolean('permissions.keyboard'),
        ];
    }
}
