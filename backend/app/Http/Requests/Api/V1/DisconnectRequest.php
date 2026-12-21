<?php

namespace App\Http\Requests\Api\V1;

use App\Enums\DisconnectReason;
use Illuminate\Contracts\Validation\ValidationRule;
use Illuminate\Foundation\Http\FormRequest;
use Illuminate\Validation\Rule;

class DisconnectRequest extends FormRequest
{
    /**
     * Whether this device takes part in the session is checked by ConnectionService.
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
            'reason' => ['sometimes', Rule::enum(DisconnectReason::class)],
        ];
    }

    public function reason(): DisconnectReason
    {
        return $this->enum('reason', DisconnectReason::class) ?? DisconnectReason::UserEnded;
    }
}
