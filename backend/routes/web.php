<?php

use App\Services\ReleaseRepository;
use Illuminate\Support\Facades\Route;

Route::get('/', function (ReleaseRepository $releases) {
    $manifest = $releases->manifest();
    $windows = $manifest['platforms']['windows-x86_64'] ?? null;
    $path = $windows !== null ? $releases->pathFor($windows['file']) : null;

    $release = $manifest !== null && $windows !== null && $path !== null ? [
        'version' => $manifest['version'],
        'notes' => $manifest['notes'] ?? null,
        'pub_date' => $manifest['pub_date'] ?? null,
        'file' => $windows['file'],
        'size_bytes' => filesize($path) ?: null,
        'download_url' => route('downloads.windows', [], false),
    ] : null;

    $serverHost = parse_url((string) config('app.url'), PHP_URL_HOST) ?: request()->getHost();

    return view('welcome', [
        'landingProps' => [
            'appName' => config('app.name', 'ChuweyDesk'),
            'serverHost' => $serverHost,
            'release' => $release,
        ],
    ]);
});

Route::get('/download/windows', function (ReleaseRepository $releases) {
    $manifest = $releases->manifest();
    $file = $manifest['platforms']['windows-x86_64']['file'] ?? null;
    $path = is_string($file) ? $releases->pathFor($file) : null;

    abort_if($path === null, 404, 'No Windows installer has been published yet.');

    return response()->download($path, $file, [
        'Content-Type' => 'application/octet-stream',
        'Cache-Control' => 'public, max-age=300',
    ]);
})->middleware('throttle:updates')->name('downloads.windows');
