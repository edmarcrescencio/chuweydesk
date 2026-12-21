<?php

namespace App\Providers;

use App\Services\DeviceTokenService;
use Illuminate\Cache\RateLimiting\Limit;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Auth;
use Illuminate\Support\Facades\RateLimiter;
use Illuminate\Support\ServiceProvider;

class AppServiceProvider extends ServiceProvider
{
    public function register(): void
    {
        //
    }

    public function boot(): void
    {
        $this->configureDeviceAuthentication();
        $this->configureRateLimiting();
    }

    /**
     * The `device` guard authenticates `Authorization: Bearer cdt_…` device tokens.
     * The matched token is kept on the request so token rotation can revoke it.
     */
    private function configureDeviceAuthentication(): void
    {
        Auth::viaRequest('device-token', function (Request $request) {
            $plain = $request->bearerToken();
            if ($plain === null) {
                return null;
            }

            $token = $this->app->make(DeviceTokenService::class)->find($plain);
            if ($token === null) {
                return null;
            }

            $request->attributes->set('device_token', $token);

            return $token->device;
        });
    }

    private function configureRateLimiting(): void
    {
        RateLimiter::for('device-register', fn (Request $request) => [
            Limit::perMinute(config('chuweydesk.rate_limits.register'))->by('register|'.$request->ip()),
            // A daily cap stops one address from minting large numbers of device IDs.
            Limit::perDay(config('chuweydesk.rate_limits.register_daily'))->by('register-day|'.$request->ip()),
        ]);

        // Keyed by device when authenticated, so devices behind one NAT don't share a budget.
        RateLimiter::for('device-api', fn (Request $request) => Limit::perMinute(config('chuweydesk.rate_limits.device_api'))
            ->by('device|'.($request->user('device')?->getAuthIdentifier() ?? $request->ip())));

        RateLimiter::for('device-lookup', fn (Request $request) => Limit::perMinute(config('chuweydesk.rate_limits.lookup'))
            ->by('lookup|'.$request->user('device')?->getAuthIdentifier()));

        RateLimiter::for('updates', fn (Request $request) => Limit::perMinute(30)->by('updates|'.$request->ip()));

        RateLimiter::for('signaling', fn (Request $request) => Limit::perMinute(config('chuweydesk.rate_limits.signaling'))
            ->by('signal|'.$request->user('device')?->getAuthIdentifier()));

        RateLimiter::for('connection-request', fn (Request $request) => Limit::perMinute(config('chuweydesk.rate_limits.connection_request'))
            ->by('connect|'.$request->user('device')?->getAuthIdentifier()));
    }
}
