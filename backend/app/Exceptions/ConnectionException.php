<?php

namespace App\Exceptions;

use Exception;
use Illuminate\Http\JsonResponse;

/**
 * A connection-request rule was violated. Rendered as `{ message, code }` with the
 * given HTTP status so clients can show a specific message.
 */
class ConnectionException extends Exception
{
    public function __construct(
        public readonly string $errorCode,
        string $message,
        public readonly int $status = 409,
    ) {
        parent::__construct($message);
    }

    public static function deviceNotFound(): self
    {
        return new self('device_not_found', 'No device has this ChuweyDesk ID.', 404);
    }

    public static function deviceOffline(): self
    {
        return new self('device_offline', 'The device is offline. Ask its user to open ChuweyDesk.');
    }

    public static function selfConnection(): self
    {
        return new self('self_connection', 'You cannot connect to this device from itself.', 422);
    }

    public static function requestPending(): self
    {
        return new self('request_pending', 'You already have a pending request. Cancel it or wait for an answer.');
    }

    public static function targetBusy(): self
    {
        return new self('target_busy', 'The device has too many pending requests. Try again shortly.', 429);
    }

    public static function invalidState(string $status): self
    {
        return new self('invalid_state', "This session is {$status} and can no longer be changed this way.");
    }

    public static function expired(): self
    {
        return new self('request_expired', 'This request has expired.');
    }

    public static function permissionNotRequested(): self
    {
        return new self('permission_not_requested', 'You cannot grant a permission that was not requested.', 422);
    }

    public static function unattendedUnavailable(): self
    {
        return new self('unattended_unavailable', 'Unattended access is not enabled on this device. Ask its user to accept a normal request instead.');
    }

    public static function unattendedLocked(): self
    {
        return new self('unattended_locked', 'Too many failed unattended access attempts. Try again later.', 429);
    }

    public static function invalidReason(): self
    {
        return new self('invalid_reason', 'This disconnect reason is not allowed here.', 422);
    }

    public function render(): JsonResponse
    {
        return response()->json(['message' => $this->getMessage(), 'code' => $this->errorCode], $this->status);
    }
}
