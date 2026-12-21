<?php

namespace App\Http\Controllers\Api\V1;

use App\Actions\RegisterDevice;
use App\Http\Controllers\Controller;
use App\Http\Requests\Api\V1\RegisterDeviceRequest;
use App\Http\Resources\DeviceResource;
use App\Models\Device;
use Illuminate\Http\JsonResponse;
use Illuminate\Support\Facades\Auth;

class DeviceRegistrationController extends Controller
{
    /**
     * POST /api/v1/devices/register
     *
     * 201 with the device and its token for a new device; 200 when an existing device
     * re-registers with its own token; 409 when the UUID belongs to another device.
     */
    public function __invoke(RegisterDeviceRequest $request, RegisterDevice $register): JsonResponse
    {
        /** @var Device|null $authenticated */
        $authenticated = Auth::guard('device')->user();

        $result = $register->handle($request->validated(), $authenticated);

        return match ($result['status']) {
            'created' => DeviceResource::make($result['device'])
                ->additional(['token' => [
                    'value' => $result['token'],
                    'expires_at' => $result['expires_at']->toIso8601String(),
                ]])
                ->response()
                ->setStatusCode(201),
            'updated' => DeviceResource::make($result['device'])->response(),
            'conflict' => response()->json([
                'message' => 'This device is already registered. Authenticate with its token, or register with a new device UUID.',
                'code' => 'device_already_registered',
            ], 409),
        };
    }
}
