<?php

use App\Http\Controllers\Api\V1\ConnectionController;
use App\Http\Controllers\Api\V1\DeviceController;
use App\Http\Controllers\Api\V1\DeviceLookupController;
use App\Http\Controllers\Api\V1\DeviceRegistrationController;
use App\Http\Controllers\Api\V1\HeartbeatController;
use App\Http\Controllers\Api\V1\HistoryController;
use App\Http\Controllers\Api\V1\RealtimeConfigController;
use App\Http\Controllers\Api\V1\SignalingController;
use App\Http\Controllers\Api\V1\TokenRotationController;
use App\Http\Controllers\Api\V1\UpdateController;
use Illuminate\Support\Facades\Route;

Route::prefix('v1')->name('api.v1.')->group(function (): void {
    Route::post('devices/register', DeviceRegistrationController::class)
        ->middleware('throttle:device-register')
        ->name('devices.register');

    // Desktop updater (public; artifacts are signature-verified by the app).
    Route::middleware('throttle:updates')->group(function (): void {
        Route::get('updates/download/{file}', [UpdateController::class, 'download'])
            ->where('file', '[A-Za-z0-9._-]+')->name('updates.download');
        Route::get('updates/{target}/{arch}/{currentVersion}', [UpdateController::class, 'check'])
            ->where(['target' => '[a-z]+', 'arch' => '[a-z0-9_]+', 'currentVersion' => '[0-9A-Za-z.+-]+'])
            ->name('updates.check');
    });

    Route::middleware(['auth:device', 'throttle:device-api'])->group(function (): void {
        Route::get('devices/me', [DeviceController::class, 'show'])->name('devices.me.show');
        Route::patch('devices/me', [DeviceController::class, 'update'])->name('devices.me.update');
        Route::delete('devices/me', [DeviceController::class, 'destroy'])->name('devices.me.destroy');
        Route::post('devices/me/heartbeat', HeartbeatController::class)->name('devices.me.heartbeat');
        Route::post('devices/me/token/rotate', TokenRotationController::class)->name('devices.me.token.rotate');

        Route::get('realtime', RealtimeConfigController::class)->name('realtime');

        // Lookups are limited separately to slow down ID enumeration.
        Route::middleware('throttle:device-lookup')->group(function (): void {
            Route::get('devices/{deviceId}', [DeviceLookupController::class, 'show'])
                ->where('deviceId', '[1-9][0-9]{8}')->name('devices.show');
            Route::get('devices/{deviceId}/status', [DeviceLookupController::class, 'status'])
                ->where('deviceId', '[1-9][0-9]{8}')->name('devices.status');
        });

        Route::post('connections', [ConnectionController::class, 'store'])
            ->middleware('throttle:connection-request')->name('connections.store');
        Route::prefix('connections/{sessionId}')->whereUuid('sessionId')->name('connections.')->group(function (): void {
            Route::get('/', [ConnectionController::class, 'show'])->name('show');
            Route::post('accept', [ConnectionController::class, 'accept'])->name('accept');
            Route::post('reject', [ConnectionController::class, 'reject'])->name('reject');
            Route::post('cancel', [ConnectionController::class, 'cancel'])->name('cancel');
            Route::post('disconnect', [ConnectionController::class, 'disconnect'])->name('disconnect');

            // WebRTC signaling (Phase 4). Candidates are bursty, so signaling has its own limit.
            Route::get('ice-servers', [SignalingController::class, 'iceServers'])->name('ice-servers');
            Route::post('signal', [SignalingController::class, 'signal'])
                ->withoutMiddleware('throttle:device-api')->middleware('throttle:signaling')->name('signal');
            Route::post('connected', [SignalingController::class, 'connected'])->name('connected');
        });

        Route::get('history', [HistoryController::class, 'index'])->name('history.index');
        Route::get('history/{sessionId}', [HistoryController::class, 'show'])->whereUuid('sessionId')->name('history.show');
    });
});
