<?php

namespace App\Http\Requests\Api\V1;

use Illuminate\Contracts\Validation\ValidationRule;
use Illuminate\Foundation\Http\FormRequest;

class SignalRequest extends FormRequest
{
    /** SDP for one video track and a data channel is a few KB; leave headroom. */
    public const MAX_SDP = 20_000;

    /**
     * Participation and direction are checked by the controller.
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
            'type' => ['required', 'in:offer,answer,candidate'],
            'sdp' => ['required_if:type,offer,answer', 'prohibited_if:type,candidate', 'string', 'max:'.self::MAX_SDP, 'starts_with:v=0'],
            'candidate' => ['required_if:type,candidate', 'prohibited_unless:type,candidate', 'array:candidate,sdpMid,sdpMLineIndex,usernameFragment'],
            // An empty candidate string marks end-of-candidates.
            'candidate.candidate' => ['present_with:candidate', 'nullable', 'string', 'max:1024'],
            'candidate.sdpMid' => ['nullable', 'string', 'max:32'],
            'candidate.sdpMLineIndex' => ['nullable', 'integer', 'min:0', 'max:16'],
            'candidate.usernameFragment' => ['nullable', 'string', 'max:256'],
            // The viewer's stream preference, sent with its answer.
            'quality' => ['prohibited_unless:type,answer', 'nullable', 'in:low_bandwidth,balanced,high_quality,custom'],
            'max_fps' => ['prohibited_unless:type,answer', 'nullable', 'integer', 'min:5', 'max:60'],
        ];
    }

    /**
     * @return array<string, mixed>
     */
    public function payload(): array
    {
        return match ($this->input('type')) {
            'candidate' => ['candidate' => $this->validated('candidate')],
            'answer' => array_filter([
                'sdp' => $this->validated('sdp'),
                'quality' => $this->validated('quality'),
                'max_fps' => $this->validated('max_fps'),
            ], fn ($value) => $value !== null),
            default => ['sdp' => $this->validated('sdp')],
        };
    }
}
