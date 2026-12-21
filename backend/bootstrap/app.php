<?php

use Illuminate\Foundation\Application;
use Illuminate\Foundation\Configuration\Exceptions;
use Illuminate\Foundation\Configuration\Middleware;
use Illuminate\Http\Request;
use Symfony\Component\HttpKernel\Exception\NotFoundHttpException;

return Application::configure(basePath: dirname(__DIR__))
    ->withRouting(
        web: __DIR__.'/../routes/web.php',
        api: __DIR__.'/../routes/api.php',
        commands: __DIR__.'/../routes/console.php',
        health: '/up',
    )
    // Channel authorization for devices: POST /api/v1/broadcasting/auth with a device token.
    ->withBroadcasting(
        __DIR__.'/../routes/channels.php',
        ['prefix' => 'api/v1', 'middleware' => ['api', 'auth:device', 'throttle:device-api']],
    )
    ->withMiddleware(function (Middleware $middleware): void {
        // Behind the host reverse proxy (HTTPS on 443 -> 127.0.0.1:2021): trust forwarded
        // headers so rate limits see the real client IP and route() generates https:// URLs.
        $middleware->trustProxies(at: '*');
        // API clients get a JSON 401, never a redirect to a login page.
        $middleware->redirectGuestsTo(fn (Request $request) => $request->is('api/*') ? null : '/');
        // SDP must reach the peer byte-for-byte; trimming would strip its final CRLF.
        $middleware->trimStrings(except: ['sdp']);
    })
    ->withExceptions(function (Exceptions $exceptions): void {
        $exceptions->shouldRenderJsonWhen(
            fn (Request $request) => $request->is('api/*') || $request->expectsJson(),
        );

        // Don't reveal model class names (e.g. "No query results for model [App\Models\Device]").
        $exceptions->render(fn (NotFoundHttpException $e, Request $request) => $request->is('api/*')
            ? response()->json(['message' => 'Not found.', 'code' => 'not_found'], 404)
            : null);
    })->create();
